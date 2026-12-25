//! Firmware, aksi massal, dan factory reset. Aksi massal hanya membuat tugas di antrean;
//! pemanggilan modemnya dibatasi oleh `wake`. Firmware hanya boleh dikirim ke model yang cocok.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path as FsPath, PathBuf};
use std::pin::Pin;

use axum::body::{Body, HttpBody};
use axum::extract::{Path, Query, Request, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::Row;
use sqlx::any::AnyRow;
use tokio::io::AsyncWriteExt;

use crate::app::Shared;
use crate::auth::Principal;
use crate::automation::{Automation, Res};
use crate::automation_api::context;
use crate::bulk_set::{Change, Device, Input, Review};
use crate::config::Config;
use crate::cwmp::model::{AcsRequest, Download};
use crate::tasks::NewTask;

pub const MAX_FIRMWARE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_TARGETS: usize = 2000;
const TASK_TTL: u64 = 24 * 3600;
pub const FACTORY_CONFIRM: &str = "FACTORY RESET";

/// Folder firmware: `ACS_DATA_DIR`, atau folder file SQLite, atau folder data instalasi.
pub fn firmware_dir(cfg: &Config) -> PathBuf {
    let base = std::env::var_os("ACS_DATA_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            let file = cfg
                .database_url
                .strip_prefix("sqlite://")?
                .split('?')
                .next()?;
            FsPath::new(file).parent().map(FsPath::to_path_buf)
        })
        .unwrap_or_else(|| {
            let installed = PathBuf::from("/var/lib/native-acs");
            if installed.is_dir() {
                installed
            } else {
                PathBuf::from("data")
            }
        });
    base.join("firmware")
}

fn int(r: &AnyRow, c: &str) -> i64 {
    r.try_get::<i64, _>(c)
        .or_else(|_| r.try_get::<i32, _>(c).map(i64::from))
        .unwrap_or(0)
}
fn text(r: &AnyRow, c: &str) -> String {
    r.try_get::<Option<String>, _>(c)
        .ok()
        .flatten()
        .unwrap_or_default()
}

#[derive(Debug, Default, Deserialize)]
pub struct Filter {
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub manufacturer: Option<String>,
    #[serde(default)]
    pub online_only: bool,
    #[serde(default)]
    pub devices: Vec<String>,
    /// Wajib `true` bila tidak ada saringan lain, agar "semua modem" tidak terjadi tanpa sengaja.
    #[serde(default)]
    pub all: bool,
}

struct Target {
    id: i64,
    key: String,
    model: String,
    manufacturer: String,
    tr181: bool,
}

/// Penyempit target yang ditentukan aksinya, bukan pengguna.
enum Only<'a> {
    Any,
    Model(&'a str),
    Huawei,
}

struct Firmware {
    name: String,
    model: String,
    filename: String,
    size: i64,
    token: String,
}

async fn firmware(a: &Automation, id: i64) -> Res<Option<Firmware>> {
    let row = sqlx::query(
        a.sql("SELECT name, model, filename, size, token FROM acs_firmware WHERE id = $1"),
    )
    .bind(id)
    .fetch_optional(&a.pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(row.map(|r| Firmware {
        name: text(&r, "name"),
        model: text(&r, "model"),
        filename: text(&r, "filename"),
        size: int(&r, "size"),
        token: text(&r, "token"),
    }))
}

/// Modem yang cocok dengan saringan dan bisa menerima aksinya.
async fn targets(a: &Automation, f: &Filter, only: Only<'_>) -> Res<Vec<Target>> {
    let mut wanted: Vec<String> = Vec::new();
    let mut binds: Vec<String> = Vec::new();
    let mut cond = |sql: &str, value: &str| {
        binds.push(value.to_lowercase());
        wanted.push(sql.replace('?', &format!("${}", binds.len())));
    };
    let filled = |v: &Option<String>| {
        v.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    let (tag, model, maker) = (filled(&f.tag), filled(&f.model), filled(&f.manufacturer));
    if tag.is_none()
        && model.is_none()
        && maker.is_none()
        && f.devices.is_empty()
        && !f.online_only
        && !f.all
    {
        return Err("pilih saringan, atau centang \"semua modem\"".into());
    }
    if let Some(t) = &tag {
        cond(
            "EXISTS (SELECT 1 FROM acs_device_tags t WHERE t.device_id = acs_devices.id AND LOWER(t.tag) = ?)",
            t,
        );
    }
    if let Some(m) = &model {
        cond("LOWER(product_class) = ?", m);
    }
    if let Some(m) = &maker {
        let part = m
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");
        cond(
            "LOWER(manufacturer) LIKE ? ESCAPE '\\'",
            &format!("%{part}%"),
        );
    }
    match only {
        Only::Any => {}
        Only::Model(m) => cond("LOWER(product_class) = ?", m),
        Only::Huawei => cond("LOWER(manufacturer) LIKE ?", "%huawei%"),
    }
    if f.online_only {
        wanted.push(crate::devices::online_expr(a.d));
    }
    let where_sql = if wanted.is_empty() {
        "1 = 1".to_string()
    } else {
        wanted.join(" AND ")
    };
    let sql = format!(
        "SELECT id, device_key, product_class, manufacturer, data_model FROM acs_devices WHERE {where_sql} ORDER BY device_key"
    );
    let mut q = sqlx::query(a.sql(&sql));
    for b in &binds {
        q = q.bind(b.clone());
    }
    let found = q.fetch_all(&a.pool).await.map_err(|e| e.to_string())?;
    Ok(found
        .iter()
        .map(|r| Target {
            id: int(r, "id"),
            key: text(r, "device_key"),
            model: text(r, "product_class"),
            manufacturer: text(r, "manufacturer"),
            tr181: text(r, "data_model") == "tr181",
        })
        .filter(|t| f.devices.is_empty() || f.devices.contains(&t.key))
        .collect())
}

#[derive(Deserialize)]
struct BulkBody {
    action: String,
    #[serde(default)]
    firmware_id: Option<i64>,
    #[serde(default)]
    filter: Filter,
    /// Jumlah modem yang dikonfirmasi pengguna; kosong = hanya pratinjau.
    #[serde(default)]
    expect: Option<usize>,
    /// Isian aksi yang menulis parameter.
    #[serde(default)]
    set: Input,
    /// Kata konfirmasi yang diminta pratinjau.
    #[serde(default)]
    confirm: String,
}

fn bad(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}
fn fail(e: String) -> Response {
    tracing::error!(error = %e, "aksi massal: query gagal");
    StatusCode::SERVICE_UNAVAILABLE.into_response()
}

macro_rules! tryr {
    ($e:expr, $map:expr) => {
        match $e {
            Ok(v) => v,
            Err(e) => return $map(e),
        }
    };
}

#[allow(clippy::result_large_err)]
fn ctx(s: &Shared) -> Result<Automation, Response> {
    context(s).ok_or_else(|| {
        bad(
            StatusCode::SERVICE_UNAVAILABLE,
            "hanya tersedia di mode mandiri (ACS_AUTO_SCHEMA=1)",
        )
    })
}

async fn bulk_create(
    State(s): State<Shared>,
    Extension(who): Extension<Principal>,
    Json(b): Json<BulkBody>,
) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let invalid = |m: String| bad(StatusCode::BAD_REQUEST, &m);
    let change = match Change::parse(&b.action, b.set) {
        Some(Err(m)) => return invalid(m),
        Some(Ok(c)) => Some(c),
        None => None,
    };
    if change.as_ref().is_some_and(Change::has_password) && a.cipher.is_none() {
        return bad(
            StatusCode::SERVICE_UNAVAILABLE,
            "kunci enkripsi (CREDENTIAL_ENCRYPTION_KEY) belum diatur di server",
        );
    }
    let fw = match (b.action.as_str(), b.firmware_id) {
        ("refresh" | "reboot", _) => None,
        _ if change.is_some() => None,
        ("firmware", Some(id)) => match tryr!(firmware(&a, id).await, fail) {
            Some(f) => Some(f),
            None => return bad(StatusCode::NOT_FOUND, "firmware tidak ditemukan"),
        },
        ("firmware", None) => return invalid("pilih firmware".into()),
        _ => return invalid("aksi tidak dikenal".into()),
    };
    let only = match (&fw, &change) {
        (Some(f), _) => Only::Model(&f.model),
        (None, Some(c)) if c.huawei_only() => Only::Huawei,
        _ => Only::Any,
    };
    let found = tryr!(targets(&a, &b.filter, only).await, invalid);
    let devices: Vec<Device> = found
        .iter()
        .map(|t| Device {
            id: t.id,
            manufacturer: t.manufacturer.clone(),
            tr181: t.tr181,
        })
        .collect();
    let mut plans = std::collections::BTreeMap::new();
    let mut review = Review::default();
    if let Some(c) = &change {
        let known = tryr!(c.known(&a, &devices).await, fail);
        review = tryr!(c.review(&a, &devices, &known).await, fail);
        plans = devices
            .iter()
            .filter_map(|d| Some((d.id, c.plan(d, known.get(&d.id)?))))
            .collect();
    }
    let Some(expect) = b.expect else {
        let sample: Vec<Value> = found
            .iter()
            .take(100)
            .map(|t| json!({ "device_key": t.key, "model": t.model }))
            .collect();
        return Json(
            json!({ "count": found.len(), "max": MAX_TARGETS, "devices": sample,
            "warnings": review.warnings, "confirm": review.confirm }),
        )
        .into_response();
    };
    if found.is_empty() {
        return invalid("tidak ada modem yang cocok".into());
    }
    if found.len() > MAX_TARGETS {
        return invalid(format!(
            "maksimal {MAX_TARGETS} modem sekali jalan; persempit saringan"
        ));
    }
    if found.len() != expect {
        return bad(
            StatusCode::CONFLICT,
            "jumlah modem berubah; pratinjau ulang",
        );
    }
    if let Some(word) = review.confirm.filter(|w| *w != b.confirm.trim()) {
        return invalid(format!("ketik {word} untuk melanjutkan"));
    }
    let base = tryr!(a.setting("acs_url").await, fail).unwrap_or_default();
    if fw.is_some() && base.is_empty() {
        return invalid("isi \"URL ACS untuk modem\" di Pengaturan dulu; modem mengunduh firmware dari alamat itu".into());
    }
    let label = match (&fw, &change) {
        (Some(f), _) => format!("Firmware {}", f.name),
        (None, Some(c)) => c.label(),
        _ if b.action == "reboot" => "Reboot".into(),
        _ => "Ambil parameter".into(),
    };
    let job = tryr!(
        sqlx::query(a.sql("INSERT INTO acs_bulk_jobs (action, label, total, cancelled, created_at, created_by) VALUES ($1, $2, $3, 0, {now}, $4) RETURNING id"))
            .bind(b.action.clone())
            .bind(label.chars().take(200).collect::<String>())
            .bind(found.len() as i32)
            .bind(who.username.clone())
            .fetch_one(&a.pool)
            .await
            .map(|r| int(&r, "id"))
            .map_err(|e| e.to_string()),
        fail
    );
    let mut queued = 0usize;
    for t in &found {
        let command_key = format!("b{job}-{}", t.id);
        let mut skip = "";
        let request = match (&fw, plans.remove(&t.id)) {
            (Some(f), _) => AcsRequest::Download(Download {
                command_key: command_key.clone(),
                file_type: "1 Firmware Upgrade Image".into(),
                url: format!(
                    "{}/fw/{}/{}",
                    base.trim_end_matches('/'),
                    f.token,
                    f.filename
                ),
                username: String::new(),
                password: String::new(),
                file_size: f.size.max(0) as u64,
                target_file_name: f.filename.clone(),
                delay_seconds: 0,
            }),
            (None, Some(plan)) => AcsRequest::SetParameterValues {
                params: plan.unwrap_or_else(|why| {
                    skip = why;
                    Vec::new()
                }),
                parameter_key: command_key.clone(),
            },
            _ if b.action == "reboot" => AcsRequest::Reboot {
                command_key: command_key.clone(),
            },
            _ => {
                let root = if t.tr181 {
                    "Device"
                } else {
                    "InternetGatewayDevice"
                };
                AcsRequest::GetParameterValues {
                    names: vec![format!("{root}.")],
                }
            }
        };
        // Jangan menumpuk reboot/firmware pada modem yang masih punya tugas serupa.
        let pending = match b.action.as_str() {
            "reboot" | "firmware" => tryr!(a.has_active_rpc(t.id, request.name()).await, fail),
            _ => false,
        };
        let (task_id, note) = if !skip.is_empty() {
            (None, skip.to_string())
        } else if pending {
            (
                None,
                "masih ada tugas serupa yang belum selesai".to_string(),
            )
        } else {
            let new = NewTask {
                device_key: t.key.clone(),
                request,
                priority: 0,
                expires_in_secs: Some(TASK_TTL),
                max_attempts: None,
                idempotency_key: Some(command_key.clone()),
                created_by: Some(who.username.clone()),
            };
            match a.tasks.create(new).await {
                Ok((v, _)) => {
                    queued += 1;
                    (v["id"].as_i64(), String::new())
                }
                Err(e) => (None, e.to_string()),
            }
        };
        tryr!(
            sqlx::query(a.sql("INSERT INTO acs_bulk_items (job_id, device_id, task_id, command_key, note) VALUES ($1, $2, $3, $4, $5)"))
                .bind(job)
                .bind(t.id)
                .bind(task_id)
                .bind(command_key)
                .bind(note.chars().take(300).collect::<String>())
                .execute(&a.pool)
                .await
                .map_err(|e| e.to_string()),
            fail
        );
    }
    tracing::info!(job, action = %b.action, total = found.len(), queued, by = %who.username, "aksi massal dibuat");
    Json(json!({ "id": job, "total": found.len(), "queued": queued })).into_response()
}

/// Status gabungan satu item: tugas + (untuk firmware) laporan TransferComplete modem.
fn item_status(task: &str, action: &str, transfer: &str) -> &'static str {
    match (task, action) {
        ("", _) => "skipped",
        ("completed", "firmware") if transfer == "ok" => "completed",
        ("completed" | "queued" | "running", "firmware")
            if !transfer.is_empty() && transfer != "ok" =>
        {
            "failed"
        }
        ("completed", "firmware") => "downloading",
        ("completed", _) => "completed",
        ("queued", _) => "queued",
        ("running", _) => "running",
        ("cancelled", _) => "cancelled",
        _ => "failed",
    }
}

async fn items_of(a: &Automation, job: i64, action: &str) -> Res<Vec<Value>> {
    let rows = sqlx::query(a.sql(
        "SELECT d.device_key, i.note, t.status AS task, t.fault_string AS fault, \
         (SELECT e.detail FROM acs_device_events e WHERE e.device_id = i.device_id AND e.command_key = i.command_key \
          AND e.code = 'TransferComplete' ORDER BY e.id DESC LIMIT 1) AS transfer \
         FROM acs_bulk_items i JOIN acs_devices d ON d.id = i.device_id LEFT JOIN acs_tasks t ON t.id = i.task_id \
         WHERE i.job_id = $1 ORDER BY d.device_key",
    ))
    .bind(job)
    .fetch_all(&a.pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(rows
        .iter()
        .map(|r| {
            let transfer = text(r, "transfer");
            let status = item_status(&text(r, "task"), action, &transfer);
            let note = [
                text(r, "note"),
                text(r, "fault"),
                if transfer == "ok" {
                    String::new()
                } else {
                    transfer
                },
            ]
            .into_iter()
            .find(|s| !s.is_empty())
            .unwrap_or_else(|| match (status, action) {
                ("completed", "uplink") => "tersimpan, berlaku setelah reboot".into(),
                ("completed", "acs_url") => "modem melapor ke ACS baru setelah ini".into(),
                _ => String::new(),
            });
            json!({ "device_key": text(r, "device_key"), "status": status, "note": note })
        })
        .collect())
}

async fn bulk_list(State(s): State<Shared>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let sql = format!(
        "SELECT id, action, label, total, cancelled, created_by, {} AS created FROM acs_bulk_jobs ORDER BY id DESC LIMIT 20",
        a.d.ts("created_at")
    );
    let rows = tryr!(
        sqlx::query(a.sql(&sql))
            .fetch_all(&a.pool)
            .await
            .map_err(|e| e.to_string()),
        fail
    );
    let mut jobs = Vec::new();
    for r in &rows {
        let items = tryr!(items_of(&a, int(r, "id"), &text(r, "action")).await, fail);
        let mut counts = std::collections::BTreeMap::<String, usize>::new();
        for i in &items {
            *counts
                .entry(i["status"].as_str().unwrap_or("").to_string())
                .or_default() += 1;
        }
        jobs.push(json!({ "id": int(r, "id"), "action": text(r, "action"), "label": text(r, "label"), "total": int(r, "total"),
            "cancelled": int(r, "cancelled") == 1, "created_by": text(r, "created_by"), "created_at": text(r, "created"), "counts": counts }));
    }
    Json(json!({ "jobs": jobs })).into_response()
}

async fn bulk_get(State(s): State<Shared>, Path(id): Path<i64>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let row = tryr!(
        sqlx::query(a.sql("SELECT action FROM acs_bulk_jobs WHERE id = $1"))
            .bind(id)
            .fetch_optional(&a.pool)
            .await
            .map_err(|e| e.to_string()),
        fail
    );
    let Some(row) = row else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let items = tryr!(items_of(&a, id, &text(&row, "action")).await, fail);
    Json(json!({ "items": items })).into_response()
}

/// Batalkan tugas yang belum dikirim ke modem. Yang sudah berjalan tidak bisa ditarik.
async fn bulk_cancel(
    State(s): State<Shared>,
    Extension(who): Extension<Principal>,
    Path(id): Path<i64>,
) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let rows = tryr!(
        sqlx::query(
            a.sql("SELECT task_id FROM acs_bulk_items WHERE job_id = $1 AND task_id IS NOT NULL")
        )
        .bind(id)
        .fetch_all(&a.pool)
        .await
        .map_err(|e| e.to_string()),
        fail
    );
    let mut cancelled = 0;
    for r in &rows {
        if a.tasks
            .cancel(int(r, "task_id"), Some(&who.username))
            .await
            .is_ok()
        {
            cancelled += 1;
        }
    }
    tryr!(
        sqlx::query(a.sql("UPDATE acs_bulk_jobs SET cancelled = 1 WHERE id = $1"))
            .bind(id)
            .execute(&a.pool)
            .await
            .map_err(|e| e.to_string()),
        fail
    );
    Json(json!({ "cancelled": cancelled })).into_response()
}

#[derive(Deserialize)]
struct ResetBody {
    #[serde(default)]
    confirm: String,
}

async fn factory_reset(
    State(s): State<Shared>,
    Extension(who): Extension<Principal>,
    Path(key): Path<String>,
    Json(b): Json<ResetBody>,
) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    if b.confirm != FACTORY_CONFIRM {
        return bad(
            StatusCode::BAD_REQUEST,
            "ketik FACTORY RESET untuk konfirmasi",
        );
    }
    if tryr!(a.device_maker(&key).await, fail).is_none() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let new = NewTask {
        device_key: key.clone(),
        request: AcsRequest::FactoryReset,
        priority: 0,
        expires_in_secs: Some(3600),
        max_attempts: Some(1),
        idempotency_key: None,
        created_by: Some(who.username.clone()),
    };
    match a.tasks.create(new).await {
        Ok((v, _)) => {
            tracing::warn!(device = %key, by = %who.username, "factory reset diminta");
            Json(v).into_response()
        }
        Err(e) => bad(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

// ---------------------------------------------------------------- firmware

async fn firmware_list(State(s): State<Shared>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let sql = format!(
        "SELECT id, name, model, version, filename, size, sha256, created_by, {} AS created FROM acs_firmware ORDER BY id DESC",
        a.d.ts("created_at")
    );
    let rows = tryr!(
        sqlx::query(a.sql(&sql))
            .fetch_all(&a.pool)
            .await
            .map_err(|e| e.to_string()),
        fail
    );
    let list: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({ "id": int(r, "id"), "name": text(r, "name"), "model": text(r, "model"), "version": text(r, "version"),
                "filename": text(r, "filename"), "size": int(r, "size"), "sha256": text(r, "sha256"),
                "created_by": text(r, "created_by"), "created_at": text(r, "created") })
        })
        .collect();
    Json(json!({ "firmware": list })).into_response()
}

async fn firmware_delete(State(s): State<Shared>, Path(id): Path<i64>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let Some(f) = tryr!(firmware(&a, id).await, fail) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    tryr!(
        sqlx::query(a.sql("DELETE FROM acs_firmware WHERE id = $1"))
            .bind(id)
            .execute(&a.pool)
            .await
            .map_err(|e| e.to_string()),
        fail
    );
    if let Err(e) = tokio::fs::remove_file(firmware_dir(&s.cfg).join(&f.token)).await {
        tracing::warn!(error = %e, "berkas firmware tidak terhapus");
    }
    StatusCode::NO_CONTENT.into_response()
}

#[derive(Deserialize)]
struct UploadQuery {
    name: String,
    model: String,
    #[serde(default)]
    version: String,
    filename: String,
}

fn safe_filename(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// Simpan badan permintaan ke `path`, mengembalikan (ukuran, sha256).
async fn save(body: Body, path: &FsPath) -> Result<(u64, String), (StatusCode, String)> {
    let io = |e: std::io::Error| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("gagal menyimpan: {e}"),
        )
    };
    let mut file = tokio::fs::File::create(path).await.map_err(io)?;
    let mut body = body;
    let mut hash = Sha256::new();
    let mut size = 0u64;
    while let Some(frame) = std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx)).await {
        let frame =
            frame.map_err(|_| (StatusCode::BAD_REQUEST, "unggahan terputus".to_string()))?;
        let Some(chunk) = frame.data_ref() else {
            continue;
        };
        size += chunk.len() as u64;
        if size > MAX_FIRMWARE_BYTES {
            return Err((
                StatusCode::PAYLOAD_TOO_LARGE,
                "berkas melebihi 256 MB".into(),
            ));
        }
        hash.update(chunk);
        file.write_all(chunk).await.map_err(io)?;
    }
    file.flush().await.map_err(io)?;
    if size == 0 {
        return Err((StatusCode::BAD_REQUEST, "berkas kosong".into()));
    }
    Ok((size, format!("{:x}", hash.finalize())))
}

async fn firmware_upload(
    State(s): State<Shared>,
    Extension(who): Extension<Principal>,
    Query(q): Query<UploadQuery>,
    req: Request,
) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let (name, model, version) = (q.name.trim(), q.model.trim(), q.version.trim());
    if name.is_empty()
        || name.len() > 120
        || model.is_empty()
        || model.len() > 64
        || version.len() > 64
    {
        return bad(
            StatusCode::BAD_REQUEST,
            "nama dan model (product class) wajib diisi",
        );
    }
    if !safe_filename(&q.filename) {
        return bad(
            StatusCode::BAD_REQUEST,
            "nama berkas hanya huruf, angka, titik, garis bawah, dan strip",
        );
    }
    let dir = firmware_dir(&s.cfg);
    tryr!(
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(|e| format!("folder firmware: {e}")),
        fail
    );
    let token = crate::auth::random_secret();
    let path = dir.join(&token);
    let (size, sha) = match save(req.into_body(), &path).await {
        Ok(v) => v,
        Err((status, message)) => {
            let _ = tokio::fs::remove_file(&path).await;
            return bad(status, &message);
        }
    };
    let inserted = sqlx::query(a.sql(
        "INSERT INTO acs_firmware (name, model, version, filename, size, sha256, token, created_at, created_by) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, {now}, $8) RETURNING id",
    ))
    .bind(name.to_string())
    .bind(model.to_string())
    .bind(version.to_string())
    .bind(q.filename.clone())
    .bind(size as i64)
    .bind(sha.clone())
    .bind(token)
    .bind(who.username.clone())
    .fetch_one(&a.pool)
    .await;
    match inserted {
        Ok(r) => Json(json!({ "id": int(&r, "id"), "size": size, "sha256": sha })).into_response(),
        Err(e) => {
            let _ = tokio::fs::remove_file(&path).await;
            fail(e.to_string())
        }
    }
}

/// Unduhan firmware oleh modem (dipasang di port CWMP). Token acak pada URL adalah kuncinya.
pub fn download_routes(dir: PathBuf) -> Router {
    Router::new()
        .route("/fw/{token}/{name}", get(download))
        .with_state(dir)
}

async fn download(
    State(dir): State<PathBuf>,
    Path((token, _)): Path<(String, String)>,
) -> Response {
    if token.is_empty()
        || !token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Ok(file) = tokio::fs::File::open(dir.join(token)).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(meta) = file.metadata().await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    (
        [
            (header::CONTENT_TYPE, "application/octet-stream".to_string()),
            (header::CONTENT_LENGTH, meta.len().to_string()),
        ],
        Body::from_stream(tokio_util::io::ReaderStream::new(file)),
    )
        .into_response()
}

/// Jenis PON per modem. Hanya parameter yang dipakai `pon_mode` yang diambil.
async fn pon_types(a: &Automation) -> Res<HashMap<i64, String>> {
    let rows = sqlx::query(a.sql(
        "SELECT device_id, path, value FROM acs_parameters WHERE \
         (path LIKE 'InternetGatewayDevice.WANDevice.%' AND (path LIKE '%Gpon%' OR path LIKE '%GPONInterface%' \
          OR path LIKE '%Epon%' OR path LIKE '%EPONInterface%' OR path LIKE '%.WANAccessType' OR path LIKE '%.PONType')) \
         OR path IN ('InternetGatewayDevice.DeviceInfo.X_HW_UpPortMode', 'InternetGatewayDevice.DeviceInfo.XponInterface.RXPower')",
    ))
    .fetch_all(&a.pool)
    .await
    .map_err(|e| e.to_string())?;
    let mut params: HashMap<i64, BTreeMap<String, String>> = HashMap::new();
    for r in &rows {
        params
            .entry(int(r, "device_id"))
            .or_default()
            .insert(text(r, "path"), text(r, "value"));
    }
    Ok(params
        .into_iter()
        .filter_map(|(id, p)| {
            let mode = crate::vparams::pon_mode(&p)?;
            matches!(mode.as_str(), "GPON" | "EPON" | "XPON").then_some((id, mode))
        })
        .collect())
}

/// Semua modem untuk dipilih di halaman Operasi massal. Saringannya dikerjakan di browser.
async fn bulk_devices(State(s): State<Shared>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let pon = tryr!(pon_types(&a).await, fail);
    let tags = tryr!(
        sqlx::query(a.sql("SELECT device_id, tag FROM acs_device_tags ORDER BY tag"))
            .fetch_all(&a.pool)
            .await
            .map_err(|e| e.to_string()),
        fail
    );
    let mut tagged: HashMap<i64, Vec<String>> = HashMap::new();
    for r in &tags {
        tagged
            .entry(int(r, "device_id"))
            .or_default()
            .push(text(r, "tag"));
    }
    let sql = format!(
        "SELECT id, device_key, serial_number, manufacturer, product_class, model_name, \
         (SELECT st.value FROM acs_device_state st WHERE st.device_id = acs_devices.id AND st.domain = 'wan.pppoe_username' AND st.valid) AS pppoe, \
         CASE WHEN {} THEN 1 ELSE 0 END AS online FROM acs_devices ORDER BY device_key",
        crate::devices::online_expr(a.d)
    );
    let rows = tryr!(
        sqlx::query(a.sql(&sql))
            .fetch_all(&a.pool)
            .await
            .map_err(|e| e.to_string()),
        fail
    );
    let devices: Vec<Value> = rows
        .iter()
        .map(|r| {
            let id = int(r, "id");
            let class = text(r, "product_class");
            let name = text(r, "model_name");
            let model = if name.trim().is_empty() { &class } else { &name };
            json!({
                "device_key": text(r, "device_key"), "serial": text(r, "serial_number"),
                "manufacturer": text(r, "manufacturer").trim(), "model": model.trim(), "product_class": class,
                "pppoe": text(r, "pppoe"), "online": int(r, "online") == 1,
                "pon": pon.get(&id), "tags": tagged.get(&id).map(Vec::as_slice).unwrap_or_default(),
            })
        })
        .collect();
    Json(json!({ "devices": devices, "max": MAX_TARGETS })).into_response()
}

/// Rute JSON biasa (ikut batas badan & waktu API).
pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/bulk", get(bulk_list).post(bulk_create))
        .route("/bulk/devices", get(bulk_devices))
        .route("/bulk/{id}", get(bulk_get))
        .route("/bulk/{id}/cancel", post(bulk_cancel))
        .route("/firmware", get(firmware_list))
        .route("/firmware/{id}", delete(firmware_delete))
        .route("/devices/{key}/factory-reset", post(factory_reset))
}

/// Unggahan firmware: dipasang terpisah karena berkasnya jauh melebihi batas badan API.
pub fn upload_routes() -> Router<Shared> {
    Router::new().route("/api/v1/firmware/upload", post(firmware_upload))
}
