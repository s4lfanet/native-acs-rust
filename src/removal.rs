//! Hapus modem dari ACS. Yang dihapus hanya data di server: konfigurasi modem tidak disentuh, jadi
//! modem yang URL ACS-nya masih mengarah ke sini terdaftar lagi pada Inform berikutnya.
//!
//! `id` modem yang dihapus diingat menurut `device_key`. NMS menautkan ONU ke `id` itu; SQLite memakai
//! ulang `id` terbesar yang dihapus, sehingga tanpa ingatan ini tautan pelanggan bisa menunjuk modem lain.

use std::collections::HashMap;
use std::sync::{LazyLock, RwLock};

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::json;
use sqlx::{AnyPool, Row};

use crate::app::Shared;
use crate::auth::Principal;
use crate::automation::{Automation, Res};
use crate::persist::Dialect;

/// Kata yang harus dikirim saat menghapus lebih dari satu modem.
pub const CONFIRM: &str = "HAPUS";
/// Modem per transaksi: satu modem bisa punya ribuan parameter, dan SQLite hanya punya satu penulis.
const CHUNK: usize = 20;

/// `id` event terbesar yang masih ada.
pub const LAST_EVENT: &str = "(SELECT COALESCE(MAX(e.id), 0) FROM acs_device_events e)";

static REMEMBERED: LazyLock<RwLock<HashMap<String, i64>>> = LazyLock::new(Default::default);

/// `id` lama milik modem ini, dan `id` terbesar yang pernah dihapus.
pub fn remembered(key: &str) -> (Option<i64>, i64) {
    let m = REMEMBERED.read().unwrap_or_else(|e| e.into_inner());
    (m.get(key).copied(), m.values().copied().max().unwrap_or(0))
}

/// Ekspresi SQL `id` untuk baris baru `acs_devices`: `id` lama bila ada dan belum terpakai, selain itu
/// `id` berikutnya. `key`, `old`, `floor` = nomor parameter `device_key` dan hasil [`remembered`].
pub fn id_sql(d: Dialect, key: u8, old: u8, floor: u8) -> String {
    let next = match d {
        Dialect::Sqlite => {
            format!("(SELECT MAX(COALESCE(MAX(x.id), 0), ${floor}) + 1 FROM acs_devices x)")
        }
        // Urutan PostgreSQL tidak pernah mundur; parameter tetap dirujuk agar tipenya dikenal.
        Dialect::Postgres => format!(
            "nextval(pg_get_serial_sequence('acs_devices', 'id')) + 0 * CAST(${floor} AS BIGINT)"
        ),
    };
    format!(
        "COALESCE((SELECT CAST(${old} AS BIGINT) WHERE NOT EXISTS (SELECT 1 FROM acs_devices x \
         WHERE x.device_key = ${key} OR x.id = CAST(${old} AS BIGINT))), {next})"
    )
}

/// Muat ingatan saat layanan mulai (mode mandiri).
pub async fn load(pool: &AnyPool) -> Result<(), sqlx::Error> {
    let rows = sqlx::query("SELECT device_key, device_id FROM acs_removed_devices")
        .fetch_all(pool)
        .await?;
    let mut m = REMEMBERED.write().unwrap_or_else(|e| e.into_inner());
    for r in rows {
        let id = r
            .try_get::<i64, _>("device_id")
            .or_else(|_| r.try_get::<i32, _>("device_id").map(i64::from))?;
        m.insert(r.try_get("device_key")?, id);
    }
    Ok(())
}

impl Automation {
    /// Hapus modem beserta parameter, riwayat, tag, dan tugasnya. Mengembalikan jumlah yang terhapus.
    pub async fn remove_devices(&self, ids: &[i64]) -> Res<usize> {
        let err = |e: sqlx::Error| e.to_string();
        let mut removed = 0;
        for chunk in ids.chunks(CHUNK) {
            // Angka dari DB sendiri, aman ditanam ke SQL.
            let list = chunk
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(",");
            let mut tx = self.pool.begin().await.map_err(err)?;
            for sql in [
                format!(
                    "INSERT INTO acs_removed_devices (device_key, device_id, removed_at) \
                     SELECT device_key, id, {{now}} FROM acs_devices WHERE id IN ({list}) \
                     ON CONFLICT (device_key) DO UPDATE SET device_id = excluded.device_id, removed_at = excluded.removed_at"
                ),
                // Tugas dirujuk lewat device_key, jadi tidak ikut terhapus otomatis.
                format!(
                    "DELETE FROM acs_task_attempts WHERE task_id IN (SELECT id FROM acs_tasks WHERE device_key IN \
                     (SELECT device_key FROM acs_devices WHERE id IN ({list})))"
                ),
                format!(
                    "DELETE FROM acs_tasks WHERE device_key IN (SELECT device_key FROM acs_devices WHERE id IN ({list}))"
                ),
            ] {
                sqlx::query(self.sql(&sql))
                    .execute(&mut *tx)
                    .await
                    .map_err(err)?;
            }
            // Tabel lain ikut lewat ON DELETE CASCADE.
            let n = sqlx::query(self.sql(&format!("DELETE FROM acs_devices WHERE id IN ({list})")))
                .execute(&mut *tx)
                .await
                .map_err(err)?
                .rows_affected();
            // Event ikut terhapus, dan SQLite memakai ulang `id` terbesarnya. Tanpa memundurkan penanda,
            // preset menganggap event berikutnya sudah diproses.
            sqlx::query(self.sql(&format!(
                "UPDATE acs_presets SET last_event_id = {LAST_EVENT} WHERE last_event_id > {LAST_EVENT}"
            )))
            .execute(&mut *tx)
            .await
            .map_err(err)?;
            tx.commit().await.map_err(err)?;
            removed += n as usize;
            load(&self.pool).await.map_err(err)?;
        }
        Ok(removed)
    }
}

fn refuse(code: StatusCode, message: &str) -> Response {
    (code, Json(json!({ "error": message }))).into_response()
}

async fn finish(a: &Automation, ids: &[i64], who: &Principal) -> Response {
    match a.remove_devices(ids).await {
        Ok(n) => {
            tracing::warn!(by = %who.username, devices = n, "modem dihapus dari ACS");
            Json(json!({ "removed": n })).into_response()
        }
        Err(e) => {
            tracing::error!(error = %e, "hapus modem gagal");
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
    }
}

const UNAVAILABLE: &str = "hapus modem hanya tersedia pada instalasi ACS mandiri";

/// `DELETE /devices/{key}`
pub async fn remove_one(
    State(s): State<Shared>,
    Extension(who): Extension<Principal>,
    Path(key): Path<String>,
) -> Response {
    let Some(a) = crate::automation_api::context(&s) else {
        return refuse(StatusCode::CONFLICT, UNAVAILABLE);
    };
    match a.device_id(&key).await {
        Ok(Some(id)) => finish(&a, &[id], &who).await,
        Ok(None) => refuse(StatusCode::NOT_FOUND, "modem tidak ditemukan"),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Many {
    devices: Option<Vec<String>>,
    filter: Option<crate::device_filter::DeviceFilter>,
    /// Jumlah modem yang dilihat pengguna; bila sudah berubah, tidak ada yang dihapus.
    expect: usize,
    #[serde(default)]
    confirm: String,
}

/// `POST /devices/delete`
async fn remove_many(
    State(s): State<Shared>,
    Extension(who): Extension<Principal>,
    Json(b): Json<Many>,
) -> Response {
    let Some(a) = crate::automation_api::context(&s) else {
        return refuse(StatusCode::CONFLICT, UNAVAILABLE);
    };
    let found = match (&b.devices, &b.filter) {
        (Some(keys), None) => a.ids_of(keys).await,
        (None, Some(f)) => a.ids_matching(&f.sql(a.d, true)).await,
        _ => return refuse(StatusCode::BAD_REQUEST, "pilih modem atau saringan"),
    };
    let Ok(ids) = found else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    if ids.len() != b.expect {
        let m = format!(
            "jumlah modem berubah menjadi {}; periksa lagi lalu ulangi",
            ids.len()
        );
        return refuse(StatusCode::CONFLICT, &m);
    }
    if b.confirm != CONFIRM {
        return refuse(StatusCode::BAD_REQUEST, "ketik HAPUS untuk melanjutkan");
    }
    finish(&a, &ids, &who).await
}

pub fn routes() -> Router<Shared> {
    Router::new().route("/devices/delete", post(remove_many))
}
