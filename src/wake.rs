//! Memanggil modem begitu ada tugas untuknya, supaya perubahan dari web tidak menunggu
//! Inform berkala (bisa 5 menit atau lebih).
//!
//! Satu pekerja per modem: tunggu sebentar agar tugas yang dibuat berurutan ikut satu sesi, kirim
//! Connection Request, lalu periksa apakah tugasnya terambil. Bila belum, coba lagi dengan jeda
//! makin panjang. Setelah itu tugas tetap jalan pada Inform berikutnya.
//!
//! Bila modem menolak semua kredensial yang dikenal, ACS mengantrekan kredensial Connection
//! Request miliknya sendiri (GenieACS juga begitu). Nilainya diturunkan dari kunci enkripsi server,
//! jadi tidak perlu disimpan dan tetap berlaku setelah restart.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::sync::{Notify, Semaphore, mpsc};

use crate::connreq::ConnReq;
use crate::cwmp::model::{AcsRequest, ParamValue};
use crate::tasks::{NewTask, TaskQueue};

/// Jeda sebelum tiap percobaan. Yang pertama memberi waktu tugas lain ikut antre.
const DELAYS_MS: &[u64] = &[300, 3_200, 6_000, 15_000, 30_000];
/// Modem yang tidak terjangkau tidak perlu dicoba sampai habis.
const UNREACHABLE_TRIES: usize = 2;
const PARALLEL: usize = 24;
const STATUS_MAX: usize = 10_000;
/// Setelah start, kredensial milik modem baru dikenal lagi saat ia Inform; jangan buru-buru diganti.
const LEARN_GRACE: Duration = Duration::from_secs(900);
pub const CR_USERNAME: &str = "acs";
const BY: &str = "acs-connreq";

#[derive(Clone, Debug, Serialize)]
pub struct WakeStatus {
    /// Status Connection Request terakhir (`sent`, `unreachable`, ...).
    pub status: &'static str,
    pub detail: String,
    pub at: u64,
}

pub struct Waker {
    tasks: Arc<TaskQueue>,
    connreq: Arc<ConnReq>,
    active: Mutex<HashMap<String, Arc<Notify>>>,
    slots: Semaphore,
    started: Instant,
}

/// Tugas ini perlu memanggil modem? Tugas latar (baca berkala, aturan, preset) tidak: ia dibuat
/// untuk banyak modem sekaligus dan boleh menunggu. NBI memanggil sendiri bila pemanggil memintanya.
pub fn wants_wake(created_by: Option<&str>) -> bool {
    !matches!(created_by, Some("nbi" | "diagnostik"))
        && created_by.is_none_or(|b| !b.starts_with("acs-") || b == "acs-workflow")
}

pub fn spawn(tasks: Arc<TaskQueue>, connreq: Arc<ConnReq>) {
    if connreq.cfg.is_none() {
        return;
    }
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    if !tasks.on_wake(tx) {
        return;
    }
    let w = Arc::new(Waker {
        tasks,
        connreq,
        active: Mutex::new(HashMap::new()),
        slots: Semaphore::new(PARALLEL),
        started: Instant::now(),
    });
    tokio::spawn(async move {
        while let Some(key) = rx.recv().await {
            let fresh = {
                let mut m = w.active.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(n) = m.get(&key) {
                    n.notify_one();
                    None
                } else {
                    let n = Arc::new(Notify::new());
                    m.insert(key.clone(), n.clone());
                    Some(n)
                }
            };
            if let Some(n) = fresh {
                let w = w.clone();
                tokio::spawn(async move { w.run(key, n).await });
            }
        }
    });
}

impl Waker {
    async fn run(&self, key: String, again: Arc<Notify>) {
        loop {
            self.wake(&key, &again).await;
            let mut m = self.active.lock().unwrap_or_else(|e| e.into_inner());
            // Permintaan yang datang tepat saat putaran selesai meninggalkan izin di `Notify`.
            if futures_ready(&again) {
                continue;
            }
            m.remove(&key);
            return;
        }
    }

    async fn wake(&self, key: &str, again: &Notify) {
        let (mut step, mut lost) = (0, 0);
        while let Some(ms) = DELAYS_MS.get(step) {
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_millis(*ms)) => {}
                _ = again.notified() => { step = 0; continue; }
            }
            step += 1;
            match self.tasks.waiting(key).await {
                Ok((0, _)) => return,
                // Sesi sedang berjalan dan akan mengambil sisanya.
                Ok((_, running)) if running > 0 => continue,
                Ok(_) => {}
                Err(e) => {
                    tracing::warn!(device = key, error = %e, "antrean tidak bisa dibaca untuk memanggil modem");
                    return;
                }
            }
            let Ok(Some((id, url, ip, root))) = self.tasks.device_contact(key).await else {
                return;
            };
            let out = {
                let _slot = self.slots.acquire().await.ok();
                self.connreq.send(id, url.as_deref(), ip.as_deref()).await
            };
            if out.status == "throttled" {
                continue;
            }
            tracing::info!(device = key, status = out.status, detail = %out.detail, "modem dipanggil");
            self.tasks.note_wake(key, out.status, &out.detail);
            match out.status {
                "sent" => {}
                "unreachable" | "http_error" => {
                    lost += 1;
                    if lost >= UNREACHABLE_TRIES {
                        return;
                    }
                }
                "auth_failed" | "cred_unknown" => {
                    self.take_over(key, id, root).await;
                    return;
                }
                _ => return,
            }
        }
    }

    /// Antrekan kredensial Connection Request milik ACS; terpasang pada sesi berikutnya.
    async fn take_over(&self, key: &str, id: i64, root: Option<&'static str>) {
        let (Some(root), Some(password)) = (root, self.connreq.managed_password(id)) else {
            return;
        };
        let known = crate::connreq::has_learned(id) || self.started.elapsed() > LEARN_GRACE;
        if !known || self.connreq.has_global() || self.tasks.rule_sets_cr().await {
            return;
        }
        let period = crate::jobs::unix_now() / (6 * 3600);
        let set = |leaf: &str, value: String| ParamValue {
            name: format!("{root}ManagementServer.{leaf}"),
            value,
            xsd_type: "string".into(),
        };
        let new = NewTask {
            device_key: key.to_string(),
            request: AcsRequest::SetParameterValues {
                params: vec![
                    set("ConnectionRequestUsername", CR_USERNAME.into()),
                    set("ConnectionRequestPassword", password),
                ],
                parameter_key: BY.into(),
            },
            priority: 60,
            expires_in_secs: Some(24 * 3600),
            max_attempts: Some(1),
            idempotency_key: Some(format!("crset{id}-{period}")),
            created_by: Some(BY.into()),
        };
        match self.tasks.create(new).await {
            Ok((task, new)) => {
                if new {
                    tracing::info!(device = key, "akun Connection Request modem akan disamakan");
                }
                if task["status"] == "queued" {
                    self.tasks.note_wake(
                        key,
                        "cred_pending",
                        "akun Connection Request modem disamakan saat Inform berikutnya; setelah itu perubahan langsung diterapkan",
                    );
                }
            }
            Err(e) => {
                tracing::warn!(device = key, error = %e, "akun Connection Request tidak diantrekan")
            }
        }
    }
}

/// Ada izin `Notify` yang belum dipakai? Tidak menunggu.
fn futures_ready(n: &Notify) -> bool {
    use std::future::Future;
    let mut f = std::pin::pin!(n.notified());
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    f.as_mut().poll(&mut cx).is_ready()
}

/// Status terakhir per modem, dibatasi jumlahnya.
#[derive(Default)]
pub struct WakeLog(Mutex<HashMap<String, WakeStatus>>);

impl WakeLog {
    pub fn set(&self, key: &str, status: &'static str, detail: &str) {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if m.len() >= STATUS_MAX && !m.contains_key(key) {
            m.clear();
        }
        m.insert(
            key.to_string(),
            WakeStatus {
                status,
                detail: detail.to_string(),
                at: crate::jobs::unix_now(),
            },
        );
    }
    pub fn get(&self, key: &str) -> Option<WakeStatus> {
        let m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        m.get(key).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_interactive_tasks_call_the_modem() {
        for (by, want) in [
            (None, true),
            (Some("admin"), true),
            (Some("web"), true),
            (Some("acs-workflow"), true),
            (Some("acs-auto"), false),
            (Some("acs-prov"), false),
            (Some("acs-connreq"), false),
            (Some("nbi"), false),
        ] {
            assert_eq!(wants_wake(by), want, "{by:?}");
        }
    }

    #[test]
    fn late_request_is_not_lost() {
        let n = Notify::new();
        assert!(!futures_ready(&n));
        n.notify_one();
        assert!(futures_ready(&n));
        assert!(!futures_ready(&n));
    }
}
