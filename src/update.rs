//! Pembaruan mandiri dari GitHub Releases lewat skrip `native-acs-update` (diset `ACS_UPDATE_SCRIPT`).
//!
//! Skrip yang mengunduh, memverifikasi SHA-256, lalu mengganti biner secara atomik. Setelah
//! sukses layanan keluar dengan tenang dan systemd (`Restart=always`) menjalankan biner baru —
//! tidak butuh hak root dari layanan. Hanya jalur skrip dari konfigurasi yang dijalankan; tidak
//! ada input pengguna yang masuk ke perintah.

use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::process::Command;
use tokio::sync::Notify;

/// Dibangunkan saat pembaruan sukses agar server berhenti dan di-restart supervisor.
pub static RESTART: LazyLock<Notify> = LazyLock::new(Notify::new);

#[derive(Clone, Default)]
struct Progress {
    state: &'static str, // idle | running | done | failed
    message: String,
}

static PROGRESS: LazyLock<Mutex<Progress>> = LazyLock::new(|| {
    Mutex::new(Progress {
        state: "idle",
        message: String::new(),
    })
});

pub fn progress() -> Value {
    let p = PROGRESS.lock().map(|g| g.clone()).unwrap_or_default();
    json!({ "state": p.state, "message": p.message })
}

fn set(state: &'static str, message: impl Into<String>) {
    if let Ok(mut g) = PROGRESS.lock() {
        *g = Progress {
            state,
            message: message.into(),
        };
    }
}

fn clip(s: &str) -> String {
    s.chars().take(500).collect()
}

/// `native-acs-update --check` → JSON `{current, latest, update_available}`.
pub async fn check(script: &str) -> Result<Value, String> {
    let out = tokio::time::timeout(
        Duration::from_secs(30),
        Command::new(script).arg("--check").output(),
    )
    .await
    .map_err(|_| "pengecekan versi melewati batas waktu".to_string())?
    .map_err(|e| format!("skrip pembaruan tidak bisa dijalankan: {e}"))?;
    if !out.status.success() {
        return Err(clip(&String::from_utf8_lossy(&out.stderr)));
    }
    serde_json::from_slice(&out.stdout).map_err(|_| "keluaran skrip pembaruan tidak valid".into())
}

/// Mulai pembaruan di latar belakang. Mengembalikan Err bila sudah ada yang berjalan.
pub fn start(script: String) -> Result<(), &'static str> {
    {
        let mut g = PROGRESS.lock().map_err(|_| "status pembaruan rusak")?;
        if g.state == "running" {
            return Err("pembaruan sedang berjalan");
        }
        *g = Progress {
            state: "running",
            message: "mengunduh dan memverifikasi".into(),
        };
    }
    tokio::spawn(async move {
        let res = tokio::time::timeout(
            Duration::from_secs(600),
            Command::new(&script).arg("--apply").output(),
        )
        .await;
        match res {
            Ok(Ok(o)) if o.status.success() => {
                tracing::info!("pembaruan berhasil — layanan dimulai ulang oleh supervisor");
                set("done", "berhasil, layanan dimulai ulang");
                tokio::time::sleep(Duration::from_secs(2)).await;
                RESTART.notify_waiters();
            }
            Ok(Ok(o)) => {
                let m = clip(&String::from_utf8_lossy(&o.stderr));
                tracing::error!(error = %m, "pembaruan gagal");
                set("failed", m);
            }
            Ok(Err(e)) => set("failed", format!("skrip tidak bisa dijalankan: {e}")),
            Err(_) => set("failed", "pembaruan melewati batas waktu"),
        }
    });
    Ok(())
}
