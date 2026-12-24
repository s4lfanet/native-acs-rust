//! Impor perangkat dari GenieACS (keluaran `GET /devices` NBI-nya). Hanya menambah: perangkat yang
//! sudah dikenal ACS ini tidak ditimpa (hanya diberi tag). Nilai rahasia tidak disimpan.
//! Preset/provision GenieACS (JavaScript) tidak bisa diimpor.

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Extension, Json, Router};
use serde_json::{Value, json};
use sqlx::Row;

use crate::app::Shared;
use crate::auth::Principal;
use crate::automation::{Automation, Res};
use crate::automation_api::context;
use crate::cwmp::model::{DeviceId, ParamValue};
use crate::persist::{Dialect, upsert_params};

const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_DEVICES: usize = 20_000;
const MAX_PARAMS: usize = 5_000;

fn flatten(prefix: &str, node: &Value, out: &mut Vec<ParamValue>) {
    let Some(map) = node.as_object() else { return };
    if let Some(value) = map.get("_value") {
        let value = match value {
            Value::String(s) => s.clone(),
            Value::Bool(_) | Value::Number(_) => value.to_string(),
            _ => return,
        };
        let xsd_type = map
            .get("_type")
            .and_then(Value::as_str)
            .unwrap_or("xsd:string");
        if out.len() < MAX_PARAMS && prefix.len() <= 256 {
            out.push(ParamValue {
                name: prefix.to_string(),
                value,
                xsd_type: xsd_type.to_string(),
            });
        }
        return;
    }
    for (name, child) in map.iter().filter(|(k, _)| !k.starts_with('_')) {
        flatten(&format!("{prefix}.{name}"), child, out);
    }
}

/// `2024-01-02T03:04:05.678Z` → `2024-01-02 03:04:05`.
fn sql_time(v: Option<&Value>) -> Option<String> {
    let t = v?.as_str()?.get(..19)?;
    let shape = t.bytes().enumerate().all(|(i, b)| match i {
        4 | 7 => b == b'-',
        10 => b == b'T',
        13 | 16 => b == b':',
        _ => b.is_ascii_digit(),
    });
    shape.then(|| t.replace('T', " "))
}

struct Device {
    id: DeviceId,
    params: Vec<ParamValue>,
    tags: Vec<String>,
    last_inform: Option<String>,
}

fn parse(v: &Value) -> Option<Device> {
    let part = |name: &str| {
        v["_deviceId"][name]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let id = DeviceId {
        manufacturer: part("_Manufacturer"),
        oui: part("_OUI"),
        product_class: part("_ProductClass"),
        serial_number: part("_SerialNumber"),
    };
    let fits = id.oui.len() <= 16
        && id.product_class.len() <= 64
        && id.serial_number.len() <= 64
        && id.manufacturer.len() <= 128;
    if id.oui.is_empty() || id.serial_number.is_empty() || !fits {
        return None;
    }
    let mut params = Vec::new();
    for root in ["InternetGatewayDevice", "Device"] {
        flatten(root, &v[root], &mut params);
    }
    let tags = v["_tags"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t.as_str().map(str::to_string))
        .collect();
    Some(Device {
        id,
        params,
        tags,
        last_inform: sql_time(v.get("_lastInform")),
    })
}

fn leaf<'a>(params: &'a [ParamValue], suffix: &str) -> Option<&'a str> {
    params
        .iter()
        .find(|p| p.name.ends_with(suffix) && !p.value.is_empty())
        .map(|p| p.value.as_str())
}

/// Simpan satu perangkat → (id, baru?).
async fn store(a: &Automation, dev: &Device) -> Res<(i64, bool)> {
    let err = |e: sqlx::Error| e.to_string();
    let key = dev.id.key();
    if let Some((id, _)) = a.device_maker(&key).await? {
        return Ok((id, false));
    }
    let time = match a.d {
        Dialect::Sqlite => "$10",
        Dialect::Postgres => "CAST($10 AS TIMESTAMP)",
    };
    let sql = format!(
        "INSERT INTO acs_devices (id, device_key, oui, product_class, serial_number, manufacturer, model_name, software_version, \
         hardware_version, data_model, last_inform_at, inform_count, first_seen_at) \
         VALUES ({new_id}, $1, $2, $3, $4, $5, $6, $7, $8, $9, {time}, 0, {{now}}) RETURNING id",
        new_id = crate::removal::id_sql(a.d, 1, 11, 12)
    );
    let (old_id, floor) = crate::removal::remembered(&key);
    let cut = |s: Option<&str>| s.map(|s| s.chars().take(128).collect::<String>());
    let data_model = dev.params.first().map(|p| {
        if p.name.starts_with("Device.") {
            "tr181"
        } else {
            "tr098"
        }
    });
    let mut tx = a.pool.begin().await.map_err(err)?;
    let row = sqlx::query(a.sql(&sql))
        .bind(key)
        .bind(dev.id.oui.clone())
        .bind(dev.id.product_class.clone())
        .bind(dev.id.serial_number.clone())
        .bind(dev.id.manufacturer.clone())
        .bind(cut(leaf(&dev.params, "DeviceInfo.ModelName")))
        .bind(cut(leaf(&dev.params, "DeviceInfo.SoftwareVersion")))
        .bind(cut(leaf(&dev.params, "DeviceInfo.HardwareVersion")))
        .bind(data_model.map(str::to_string))
        .bind(dev.last_inform.clone())
        .bind(old_id)
        .bind(floor)
        .fetch_one(&mut *tx)
        .await
        .map_err(err)?;
    let id = row
        .try_get::<i64, _>("id")
        .or_else(|_| row.try_get::<i32, _>("id").map(i64::from))
        .map_err(err)?;
    upsert_params(&mut tx, a.d, id, &dev.params)
        .await
        .map_err(err)?;
    tx.commit().await.map_err(err)?;
    Ok((id, true))
}

fn bad(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}

async fn genieacs(
    State(s): State<Shared>,
    Extension(who): Extension<Principal>,
    body: Bytes,
) -> Response {
    let Some(a) = context(&s) else {
        return bad(
            StatusCode::SERVICE_UNAVAILABLE,
            "hanya tersedia di mode mandiri",
        );
    };
    let Ok(Value::Array(list)) = serde_json::from_slice(&body) else {
        return bad(
            StatusCode::BAD_REQUEST,
            "berkas harus berupa larik JSON dari GET /devices GenieACS",
        );
    };
    if list.len() > MAX_DEVICES {
        return bad(
            StatusCode::PAYLOAD_TOO_LARGE,
            "maksimal 20000 perangkat per berkas",
        );
    }
    let (mut imported, mut existing, mut skipped, mut bad_tags) = (0, 0, 0, 0);
    for item in &list {
        let Some(dev) = parse(item) else {
            skipped += 1;
            continue;
        };
        match store(&a, &dev).await {
            Ok((id, new)) => {
                if new {
                    imported += 1
                } else {
                    existing += 1
                }
                if !dev.tags.is_empty() {
                    let mut tags = match a.tags(id).await {
                        Ok(t) => t,
                        Err(_) => continue,
                    };
                    tags.extend(dev.tags);
                    if a.set_tags(id, &tags).await.is_err() {
                        bad_tags += 1;
                    }
                }
            }
            Err(e) => {
                tracing::warn!(error = %e, "impor: satu perangkat gagal");
                skipped += 1;
            }
        }
    }
    tracing::info!(imported, existing, skipped, by = %who.username, "impor GenieACS");
    Json(json!({ "imported": imported, "existing": existing, "skipped": skipped, "tag_failures": bad_tags })).into_response()
}

/// Dipasang bersama unggahan: batas badannya lebih besar dari API biasa.
pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/api/v1/import/genieacs", post(genieacs))
        .layer(DefaultBodyLimit::max(MAX_BYTES))
}
