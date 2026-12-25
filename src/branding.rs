//! Nama dan logo perusahaan yang tampil di menu samping. Disimpan di `acs_settings`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, put};
use axum::{Extension, Json, Router};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::json;

use crate::app::Shared;
use crate::auth::Principal;
use crate::automation::Automation;
use crate::automation_api::context;

const NAME: &str = "company_name";
const LOGO: &str = "company_logo";
const MAX_NAME: usize = 40;
const MAX_LOGO_BYTES: usize = 256 * 1024;

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/branding", get(read))
        // Di bawah /settings: hanya admin yang boleh mengubah.
        .route("/settings/branding", put(save))
}

#[derive(Deserialize)]
struct Body {
    company: Option<String>,
    /// `data:image/...;base64,...`; kosong = hapus logo, tidak dikirim = tetap.
    logo: Option<String>,
}

/// Hanya gambar raster yang isinya cocok dengan jenisnya (SVG ditolak: bisa memuat skrip).
fn valid_logo(data: &str) -> bool {
    let Some((head, body)) = data.split_once(";base64,") else {
        return false;
    };
    if body.len() > MAX_LOGO_BYTES.div_ceil(3) * 4 {
        return false;
    }
    let Ok(bytes) = STANDARD.decode(body) else {
        return false;
    };
    bytes.len() <= MAX_LOGO_BYTES
        && match head {
            "data:image/png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
            "data:image/jpeg" => bytes.starts_with(&[0xff, 0xd8, 0xff]),
            "data:image/webp" => bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"),
            _ => false,
        }
}

fn failed(e: String) -> Response {
    tracing::error!(error = %e, "identitas perusahaan: query gagal");
    StatusCode::SERVICE_UNAVAILABLE.into_response()
}

async fn current(a: &Automation) -> Response {
    let (name, logo) = match (a.setting(NAME).await, a.setting(LOGO).await) {
        (Ok(n), Ok(l)) => (n.unwrap_or_default(), l.unwrap_or_default()),
        (Err(e), _) | (_, Err(e)) => return failed(e),
    };
    Json(json!({ "company": name, "logo": logo })).into_response()
}

async fn read(State(s): State<Shared>) -> Response {
    match context(&s) {
        Some(a) => current(&a).await,
        // Mode terpadu tidak punya tabel pengaturan: pakai tampilan bawaan.
        None => Json(json!({ "company": "", "logo": "" })).into_response(),
    }
}

async fn save(
    State(s): State<Shared>,
    Extension(who): Extension<Principal>,
    Json(b): Json<Body>,
) -> Response {
    let Some(a) = context(&s) else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let invalid = |m: &str| (StatusCode::BAD_REQUEST, Json(json!({ "error": m }))).into_response();
    let name = b.company.as_deref().map(str::trim);
    if name.is_some_and(|n| n.chars().count() > MAX_NAME || n.chars().any(char::is_control)) {
        return invalid("nama perusahaan maksimal 40 karakter");
    }
    if b.logo
        .as_deref()
        .is_some_and(|l| !l.is_empty() && !valid_logo(l))
    {
        return invalid("logo harus PNG, JPG, atau WebP, maksimal 256 KB");
    }
    for (key, value) in [(NAME, name), (LOGO, b.logo.as_deref())] {
        if let Some(v) = value
            && let Err(e) = a.set_setting(key, v).await
        {
            return failed(e);
        }
    }
    tracing::info!(by = %who.username, "identitas perusahaan diubah");
    current(&a).await
}
