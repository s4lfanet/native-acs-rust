//! Cloudflare Tunnel: ACS mengunduh `cloudflared` sendiri dan menjalankannya sebagai proses anak.
//! Tidak butuh root. Token disimpan terenkripsi, diberikan lewat env (bukan argumen, agar tidak
//! terlihat di `ps`), dan tidak pernah dikirim balik ke web atau ditulis ke log.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::Notify;

use crate::app::Shared;
use crate::persist::Dialect;

const K_TOKEN: &str = "tunnel_token_enc";
const K_ENABLED: &str = "tunnel_enabled";
const LOG_LINES: usize = 40;
const RELEASE_PAGE: &str = "https://github.com/cloudflare/cloudflared/releases/latest";
const RELEASE_API: &str = "https://api.github.com/repos/cloudflare/cloudflared/releases/latest";

static CHANGED: LazyLock<Notify> = LazyLock::new(Notify::new);

#[derive(Default)]
struct Run {
    /// off | installing | connecting | connected | error
    state: &'static str,
    message: String,
    connections: u32,
    log: VecDeque<String>,
}

static RUN: LazyLock<Mutex<Run>> = LazyLock::new(Default::default);

fn run() -> std::sync::MutexGuard<'static, Run> {
    RUN.lock().unwrap_or_else(|e| e.into_inner())
}

fn set(state: &'static str, message: impl Into<String>) {
    let mut r = run();
    r.state = state;
    r.message = message.into();
    if state != "connected" {
        r.connections = 0;
    }
}

fn record(line: &str, token: &str) {
    let line: String = line.replace(token, "[token]").chars().take(300).collect();
    let mut r = run();
    if line.contains("Registered tunnel connection") {
        r.connections += 1;
        r.state = "connected";
        r.message.clear();
    } else if line.contains("Unregistered tunnel connection") {
        r.connections = r.connections.saturating_sub(1);
        if r.connections == 0 {
            r.state = "connecting";
        }
    } else if line.contains(" ERR ") {
        r.message = line.clone();
    }
    r.log.push_back(line);
    while r.log.len() > LOG_LINES {
        r.log.pop_front();
    }
}

/// Terima token mentah atau seluruh perintah yang disalin dari dashboard Cloudflare.
fn extract_token(input: &str) -> Option<String> {
    let t = input.split_whitespace().last()?.trim_matches(['"', '\'']);
    (t.len() >= 80
        && t.starts_with("eyJ")
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || "+/=_-".contains(c)))
    .then(|| t.to_string())
}

/// `ACS_CLOUDFLARED` bila diisi; selain itu di folder biner ACS (bisa ditulis layanan).
fn binary() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("ACS_CLOUDFLARED") {
        return Some(p.into());
    }
    Some(std::env::current_exe().ok()?.parent()?.join("cloudflared"))
}

async fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new("curl")
        .args(["-fsSL", "--proto", "=https", "--max-time", "300"])
        .args(args)
        .output()
        .await
        .map_err(|e| format!("curl tidak bisa dijalankan: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "unduhan gagal: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(out.stdout)
}

/// Alamat dan SHA-256 rilis terbaru dari API GitHub.
async fn from_api(asset: &str) -> Result<(String, String), String> {
    let release: Value = serde_json::from_slice(&curl(&[RELEASE_API]).await?)
        .map_err(|_| "jawaban GitHub tidak terbaca".to_string())?;
    let found = release["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["name"] == asset))
        .ok_or("berkas cloudflared tidak ada di rilis terbaru")?;
    let url = found["browser_download_url"]
        .as_str()
        .ok_or("alamat unduhan tidak ada")?;
    let want = found["digest"]
        .as_str()
        .and_then(|d| d.strip_prefix("sha256:"))
        .ok_or("GitHub tidak memberi SHA-256")?;
    Ok((url.to_string(), want.to_string()))
}

/// Baris "nama-berkas: <64 heksadesimal>" di catatan rilis.
fn checksum_in(page: &str, asset: &str) -> Option<String> {
    let rest = page.split(&format!("{asset}: ")).nth(1)?;
    let hex: String = rest.chars().take_while(char::is_ascii_hexdigit).collect();
    (hex.len() == 64).then(|| hex.to_ascii_lowercase())
}

/// Unduh rilis resmi dan cocokkan SHA-256-nya sebelum dijalankan.
async fn install(target: &Path) -> Result<(), String> {
    let asset = match std::env::consts::ARCH {
        "x86_64" => "cloudflared-linux-amd64",
        "aarch64" => "cloudflared-linux-arm64",
        "arm" => "cloudflared-linux-armhf",
        a => return Err(format!("arsitektur {a} belum didukung")),
    };
    // API GitHub membatasi permintaan per IP (403 pada IP bersama). Bila ditolak, ambil
    // SHA-256 dari halaman rilis dan unduh lewat tautan rilis biasa.
    let (url, want) = match from_api(asset).await {
        Ok(found) => found,
        Err(api) => {
            let page = curl(&[RELEASE_PAGE])
                .await
                .map_err(|e| format!("{api}; halaman rilis: {e}"))?;
            let want = checksum_in(&String::from_utf8_lossy(&page), asset)
                .ok_or_else(|| format!("{api}; SHA-256 tidak ada di halaman rilis"))?;
            (format!("{RELEASE_PAGE}/download/{asset}"), want)
        }
    };
    let tmp = target.with_extension("download");
    let tmp_str = tmp.to_str().ok_or("jalur tidak valid")?;
    curl(&["-o", tmp_str, &url]).await?;
    let bytes = tokio::fs::read(&tmp).await.map_err(|e| e.to_string())?;
    let got: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if got != want {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err("SHA-256 tidak cocok; unduhan dibuang".into());
    }
    use std::os::unix::fs::PermissionsExt;
    tokio::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))
        .await
        .map_err(|e| e.to_string())?;
    tokio::fs::rename(&tmp, target)
        .await
        .map_err(|e| e.to_string())
}

/// Token bila tunnel diaktifkan dan siap dijalankan.
async fn wanted(s: &Shared) -> Option<String> {
    let a = automation(s)?;
    if a.setting(K_ENABLED).await.ok().flatten().as_deref() != Some("1") {
        return None;
    }
    let enc = a.setting(K_TOKEN).await.ok().flatten()?;
    s.cfg.field_cipher.as_ref()?.decrypt(&enc)
}

/// `None` di mode terpadu: tabel setelan milik NMS.
fn automation(s: &Shared) -> Option<crate::automation::Automation> {
    crate::automation_api::context(s)
}

async fn run_once(token: &str) -> Result<(), String> {
    let bin = binary().ok_or("folder biner tidak diketahui")?;
    if !bin.exists() {
        set("installing", "mengunduh cloudflared");
        install(&bin).await?;
    }
    set("connecting", "");
    let mut child = Command::new(&bin)
        .args(["tunnel", "--no-autoupdate", "run"])
        // Jangan wariskan env ACS (URL database, kunci) ke proses lain.
        .env_clear()
        .envs(
            ["PATH", "HOME", "HTTPS_PROXY"]
                .iter()
                .filter_map(|k| Some((*k, std::env::var_os(k)?))),
        )
        .env("TUNNEL_TOKEN", token)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("cloudflared tidak bisa dijalankan: {e}"))?;
    let err = child.stderr.take().ok_or("log cloudflared tidak terbaca")?;
    let mut lines = BufReader::new(err).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        record(&line, token);
    }
    let status = child.wait().await.map_err(|e| e.to_string())?;
    let last = run().log.back().cloned().unwrap_or_default();
    Err(format!("cloudflared berhenti ({status}). {last}"))
}

/// Jalankan pengawas: mengikuti setelan, mengulang dengan jeda bila proses mati.
pub fn supervise(s: Shared) {
    tokio::spawn(async move {
        let mut wait = 5;
        loop {
            let Some(token) = wanted(&s).await else {
                set("off", "");
                CHANGED.notified().await;
                continue;
            };
            tokio::select! {
                // Setelan berubah: proses lama dimatikan (kill_on_drop).
                _ = CHANGED.notified() => { wait = 5; continue; }
                res = run_once(&token) => if let Err(e) = res { set("error", e); }
            }
            tokio::select! {
                _ = CHANGED.notified() => wait = 5,
                _ = tokio::time::sleep(Duration::from_secs(wait)) => wait = (wait * 2).min(120),
            }
        }
    });
}

async fn view(s: &Shared, a: &crate::automation::Automation) -> Value {
    let read = async |k| a.setting(k).await.ok().flatten().unwrap_or_default();
    let token_set = !read(K_TOKEN).await.is_empty();
    let enabled = read(K_ENABLED).await == "1";
    let r = run();
    json!({
        "enabled": enabled,
        "token_set": token_set,
        "installed": binary().is_some_and(|b| b.exists()),
        "state": if r.state.is_empty() { "off" } else { r.state },
        "message": r.message,
        "connections": r.connections,
        "log": r.log,
        "port": s.cfg.internal_bind.port(),
        "key_ready": s.cfg.field_cipher.is_some(),
    })
}

fn unavailable() -> Response {
    refuse(
        StatusCode::CONFLICT,
        "Cloudflare Tunnel tersedia pada instalasi ACS mandiri",
    )
}

async fn status(State(s): State<Shared>) -> Response {
    match automation(&s) {
        Some(a) => Json(view(&s, &a).await).into_response(),
        None => unavailable(),
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    token: Option<String>,
    enabled: Option<bool>,
    #[serde(default)]
    remove_token: bool,
}

fn refuse(code: StatusCode, m: &str) -> Response {
    (code, Json(json!({ "error": m }))).into_response()
}

async fn update(State(s): State<Shared>, Json(c): Json<Change>) -> Response {
    let Some(a) = automation(&s) else {
        return unavailable();
    };
    let mut writes: Vec<(&str, String)> = Vec::new();
    if c.remove_token {
        writes.push((K_TOKEN, String::new()));
        writes.push((K_ENABLED, "0".into()));
    } else {
        if let Some(raw) = c.token.as_deref().filter(|t| !t.trim().is_empty()) {
            let Some(token) = extract_token(raw) else {
                return refuse(
                    StatusCode::BAD_REQUEST,
                    "token tidak dikenali: salin token tunnel dari Cloudflare",
                );
            };
            let Some(cipher) = s.cfg.field_cipher.as_ref() else {
                return refuse(StatusCode::CONFLICT, "kunci enkripsi server belum diatur");
            };
            writes.push((K_TOKEN, cipher.encrypt(&token)));
        }
        if let Some(on) = c.enabled {
            // Tunnel membuka web ke internet: tolak selama ada akun dengan sandi bawaan.
            if on
                && crate::auth::any_default_password(
                    &s.pool,
                    Dialect::from_url(&s.cfg.database_url),
                )
                .await
            {
                return refuse(
                    StatusCode::CONFLICT,
                    "ganti dulu password bawaan sebelum membuka web ke internet",
                );
            }
            writes.push((K_ENABLED, if on { "1" } else { "0" }.into()));
        }
    }
    for (k, v) in writes {
        if let Err(e) = a.set_setting(k, &v).await {
            tracing::error!(error = %e, "setelan tunnel gagal disimpan");
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
    }
    tracing::warn!("setelan Cloudflare Tunnel diubah dari web");
    let on = a.setting(K_ENABLED).await.ok().flatten().as_deref() == Some("1");
    set(if on { "connecting" } else { "off" }, "");
    CHANGED.notify_one();
    Json(view(&s, &a).await).into_response()
}

pub fn routes() -> Router<Shared> {
    Router::new().route("/tunnel", get(status).post(update))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_token_or_pasted_command() {
        let t = format!("eyJ{}", "a".repeat(100));
        assert_eq!(extract_token(&t), Some(t.clone()));
        assert_eq!(
            extract_token(&format!("sudo cloudflared service install {t}")),
            Some(t)
        );
        assert_eq!(extract_token("bukan-token"), None);
        assert_eq!(extract_token("eyJ; rm -rf /"), None);
    }

    #[test]
    fn checksum_matches_exact_asset() {
        let (a, b) = ("a".repeat(64), "b".repeat(64));
        let page =
            format!("cloudflared-linux-amd64.deb: {a}<br>\ncloudflared-linux-amd64: {b}<br>");
        assert_eq!(checksum_in(&page, "cloudflared-linux-amd64"), Some(b));
        assert_eq!(checksum_in(&page, "cloudflared-linux-arm64"), None);
    }

    #[test]
    fn log_hides_token_and_counts_connections() {
        let token = ["rahasia", "uji"].join("-");
        record(&format!("INF token {token}"), &token);
        record("INF Registered tunnel connection connIndex=0", &token);
        let r = run();
        assert!(r.log.iter().all(|l| !l.contains(&token)));
        assert_eq!((r.state, r.connections), ("connected", 1));
    }
}
