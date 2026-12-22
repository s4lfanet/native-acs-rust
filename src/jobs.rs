//! Catatan pekerjaan latar berkala (setara "cronjob") untuk halaman Sistem. Hanya di memori:
//! kosong lagi setelah layanan dimulai ulang.

use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;

#[derive(Debug, Clone, Default, Serialize)]
pub struct Job {
    pub name: &'static str,
    pub label: &'static str,
    pub every_secs: u64,
    pub runs: u64,
    pub failures: u64,
    /// Detik Unix saat terakhir selesai.
    pub last_run: u64,
    pub last_ms: u64,
    pub ok: bool,
    pub message: String,
}

static JOBS: LazyLock<Mutex<BTreeMap<&'static str, Job>>> = LazyLock::new(Default::default);
static STARTED: LazyLock<Instant> = LazyLock::new(Instant::now);

/// Dipanggil saat layanan mulai agar umur layanan dihitung dari sana.
pub fn start() {
    LazyLock::force(&STARTED);
}

pub fn service_uptime_secs() -> u64 {
    STARTED.elapsed().as_secs()
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// `outcome`: `Ok(ringkasan)` atau `Err(pesan)`.
pub fn record(
    name: &'static str,
    label: &'static str,
    every_secs: u64,
    started: Instant,
    outcome: Result<String, String>,
) {
    let Ok(mut jobs) = JOBS.lock() else { return };
    let job = jobs.entry(name).or_default();
    job.name = name;
    job.label = label;
    job.every_secs = every_secs;
    job.runs += 1;
    job.last_ms = started.elapsed().as_millis() as u64;
    job.last_run = unix_now();
    job.ok = outcome.is_ok();
    job.failures += u64::from(!job.ok);
    job.message = outcome.unwrap_or_else(|e| e.chars().take(300).collect());
}

pub fn snapshot() -> Vec<Job> {
    JOBS.lock()
        .map(|j| j.values().cloned().collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_runs_and_failures() {
        let t = Instant::now();
        record("uji", "Uji", 60, t, Ok("baik".into()));
        record("uji", "Uji", 60, t, Err("rusak".into()));
        let job = snapshot().into_iter().find(|j| j.name == "uji").unwrap();
        assert_eq!((job.runs, job.failures, job.ok), (2, 1, false));
        assert_eq!(job.message, "rusak");
    }
}
