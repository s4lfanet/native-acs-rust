//! Pembacaan data perangkat untuk API/UI (daftar, detail, parameter, event).
//! Nilai parameter rahasia (`secret = true`) tidak pernah dikembalikan.

use serde_json::{Value, json};
use sqlx::{AnyPool, Row};

use crate::persist::Dialect;

/// Jendela bawaan bila modem belum melaporkan interval Inform-nya.
const ONLINE_DEFAULT_SECS: u32 = 7200;
const STALE_DEFAULT_SECS: u32 = 86_400;

fn s(row: &sqlx::any::AnyRow, c: &str) -> Option<String> {
    row.try_get::<Option<String>, _>(c).ok().flatten()
}
fn i(row: &sqlx::any::AnyRow, c: &str) -> i64 {
    row.try_get::<i64, _>(c)
        .or_else(|_| row.try_get::<i32, _>(c).map(i64::from))
        .unwrap_or(0)
}

/// Interval Periodic Inform yang dilaporkan modem (detik); 0 bila belum diketahui.
fn interval_expr(d: Dialect) -> String {
    let valid = match d {
        Dialect::Sqlite => "p.value GLOB '[1-9]*' AND length(p.value) <= 7",
        Dialect::Postgres => "p.value ~ '^[1-9][0-9]{0,6}$'",
    };
    format!(
        "COALESCE((SELECT CAST(p.value AS INTEGER) FROM acs_parameters p WHERE p.device_id = acs_devices.id \
         AND p.path IN ('InternetGatewayDevice.ManagementServer.PeriodicInformInterval', \
         'Device.ManagementServer.PeriodicInformInterval') AND {valid} LIMIT 1), 0)"
    )
}

/// Batas "Aktif": dua kali interval + 1 menit, antara 3 menit dan 2 hari.
fn online_window(d: Dialect) -> String {
    let i = interval_expr(d);
    format!(
        "(CASE WHEN {i} <= 0 THEN {ONLINE_DEFAULT_SECS} WHEN {i} * 2 + 60 < 180 THEN 180 \
         WHEN {i} * 2 + 60 > 172800 THEN 172800 ELSE {i} * 2 + 60 END)"
    )
}

/// Batas "Terlambat": tiga kali batas aktif, minimal 10 menit; paling lama 1 hari
/// atau batas aktif + satu interval bila itu lebih panjang.
fn stale_window(d: Dialect) -> String {
    let (i, w) = (interval_expr(d), online_window(d));
    format!(
        "(CASE WHEN {i} <= 0 THEN {STALE_DEFAULT_SECS} WHEN {w} * 3 < 600 THEN 600 \
         WHEN {w} * 3 <= 86400 THEN {w} * 3 WHEN {w} + {i} > 86400 THEN {w} + {i} ELSE 86400 END)"
    )
}

fn within_expr(d: Dialect, secs: &str) -> String {
    match d {
        Dialect::Sqlite => format!(
            "(last_inform_at IS NOT NULL AND substr(CAST(last_inform_at AS TEXT),1,19) >= strftime('%Y-%m-%d %H:%M:%S','now','-' || {secs} || ' seconds'))"
        ),
        Dialect::Postgres => format!(
            "(last_inform_at IS NOT NULL AND last_inform_at >= ((NOW() AT TIME ZONE 'UTC') - {secs} * INTERVAL '1 second'))"
        ),
    }
}

pub(crate) fn online_expr(d: Dialect) -> String {
    within_expr(d, &online_window(d))
}

fn recent_expr(d: Dialect) -> String {
    within_expr(d, &stale_window(d))
}

/// Kondisi SQL untuk status kehadiran: `active` | `stale` | `offline`.
pub(crate) fn presence_expr(d: Dialect, presence: &str) -> Option<String> {
    let on = online_expr(d);
    let st = recent_expr(d);
    match presence {
        "active" => Some(on),
        "stale" => Some(format!("({st} AND NOT {on})")),
        "offline" => Some(format!("NOT {st}")),
        _ => None,
    }
}

/// IP modem menurut URL Connection Request-nya. Di balik NAT inilah alamat aslinya,
/// sedangkan `last_ip` adalah alamat router. `None` bila URL memakai nama host.
fn url_ip(url: &str) -> Option<String> {
    let host = crate::connreq::parse_url(url).ok()?.host;
    let ip: std::net::IpAddr = host.parse().ok()?;
    (!ip.is_unspecified() && !ip.is_loopback()).then(|| ip.to_string())
}

fn dev_json(d: Dialect, r: &sqlx::any::AnyRow) -> Value {
    let _ = d;
    json!({
        "id": i(r, "id"),
        "device_key": s(r, "device_key"),
        "oui": s(r, "oui"),
        "product_class": s(r, "product_class"),
        "serial_number": s(r, "serial_number"),
        "manufacturer": s(r, "manufacturer"),
        "model_name": s(r, "model_name"),
        "software_version": s(r, "software_version"),
        "hardware_version": s(r, "hardware_version"),
        "data_model": s(r, "data_model"),
        "last_ip": s(r, "last_ip"),
        "tr069_ip": s(r, "conn_req_url").and_then(|u| url_ip(&u)),
        "mac_address": s(r, "mac_address"),
        "inform_count": i(r, "inform_count"),
        "first_seen_at": s(r, "first_seen"),
        "last_inform_at": s(r, "last_inform"),
        "last_boot_at": s(r, "last_boot"),
        "online": i(r, "online") == 1,
        "presence": s(r, "presence"),
        "inform_interval": Some(i(r, "interval_secs")).filter(|n| *n > 0),
        "probe": crate::probe::result(i(r, "id")),
    })
}

fn cols(d: Dialect) -> String {
    format!(
        "id, device_key, oui, product_class, serial_number, manufacturer, model_name, software_version, hardware_version, \
         data_model, last_ip, conn_req_url, mac_address, inform_count, {} AS first_seen, {} AS last_inform, {} AS last_boot, \
         CASE WHEN {} THEN 1 ELSE 0 END AS online, \
         CASE WHEN {} THEN 'active' WHEN {} THEN 'stale' ELSE 'offline' END AS presence, {} AS interval_secs",
        d.ts("first_seen_at"),
        d.ts("last_inform_at"),
        d.ts("last_boot_at"),
        online_expr(d),
        online_expr(d),
        recent_expr(d),
        interval_expr(d)
    )
}

/// Daftar perangkat yang cocok dengan saringan.
pub async fn list(
    pool: &AnyPool,
    d: Dialect,
    filter: &crate::device_filter::Sql,
    sort: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Value, String> {
    let w = &filter.where_;
    // `sort` hanya memilih dari daftar tetap ini.
    let order = match sort {
        Some("inform") => "(last_inform_at IS NULL), last_inform_at DESC, id".to_string(),
        // Redaman terburuk dulu; modem tanpa data redaman di akhir.
        Some("rx") => {
            let rx = "(SELECT CAST(st.value AS DOUBLE PRECISION) FROM acs_device_state st \
                      WHERE st.device_id = acs_devices.id AND st.domain = 'optical.rx_power' AND st.valid AND st.value <> '')";
            format!("({rx} IS NULL), {rx}, id")
        }
        _ => "id".to_string(),
    };
    let list_sql = d.sql(&format!(
        "SELECT {} FROM acs_devices WHERE {w} ORDER BY {order} LIMIT {limit} OFFSET {offset}",
        cols(d)
    ));
    let count_sql = d.sql(&format!("SELECT COUNT(*) AS n FROM acs_devices WHERE {w}"));
    let mut lq = sqlx::query(sqlx::AssertSqlSafe(list_sql));
    let mut cq = sqlx::query(sqlx::AssertSqlSafe(count_sql));
    for b in &filter.binds {
        lq = lq.bind(b.clone());
        cq = cq.bind(b.clone());
    }
    let rows = lq.fetch_all(pool).await.map_err(|e| e.to_string())?;
    let total = cq
        .fetch_one(pool)
        .await
        .map(|r| i(&r, "n"))
        .map_err(|e| e.to_string())?;
    let mut devices: Vec<Value> = rows.iter().map(|r| dev_json(d, r)).collect();
    let ids: Vec<i64> = rows.iter().map(|r| i(r, "id")).collect();
    enrich(pool, &ids, &mut devices).await?;
    Ok(json!({ "total": total, "limit": limit, "offset": offset, "devices": devices }))
}

/// Lengkapi baris daftar: `summary` (nilai ternormalisasi yang valid), `tags`, `pending_tasks`.
async fn enrich(pool: &AnyPool, ids: &[i64], devices: &mut [Value]) -> Result<(), String> {
    if ids.is_empty() {
        return Ok(());
    }
    // Angka dari DB sendiri, aman ditanam ke SQL.
    let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    let query = |sql: String| async move {
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .fetch_all(pool)
            .await
            .map_err(|e| e.to_string())
    };
    let state = query(format!(
        "SELECT device_id, domain, value FROM acs_device_state WHERE valid AND device_id IN ({list})"
    ))
    .await?;
    // Tabel tag hanya ada di mode mandiri.
    let tags = query(format!(
        "SELECT device_id, tag FROM acs_device_tags WHERE device_id IN ({list}) ORDER BY tag"
    ))
    .await
    .unwrap_or_default();
    let pending = query(format!(
        "SELECT v.id AS device_id, COUNT(*) AS n FROM acs_tasks t JOIN acs_devices v ON v.device_key = t.device_key \
         WHERE t.status IN ('queued','running') AND v.id IN ({list}) GROUP BY v.id"
    ))
    .await?;
    for (id, dev) in ids.iter().zip(devices.iter_mut()) {
        let summary: serde_json::Map<String, Value> = state
            .iter()
            .filter(|r| i(r, "device_id") == *id)
            .filter_map(|r| {
                let value = s(r, "value").filter(|v| !v.is_empty())?;
                Some((s(r, "domain")?, Value::String(value)))
            })
            .collect();
        dev["summary"] = Value::Object(summary);
        dev["tags"] = tags
            .iter()
            .filter(|r| i(r, "device_id") == *id)
            .map(|r| json!(s(r, "tag")))
            .collect();
        dev["pending_tasks"] = json!(
            pending
                .iter()
                .find(|r| i(r, "device_id") == *id)
                .map_or(0, |r| i(r, "n"))
        );
    }
    Ok(())
}

/// Detail satu perangkat + parameter (tanpa yang rahasia). `prefix` membatasi path parameter.
pub async fn detail(
    pool: &AnyPool,
    d: Dialect,
    key: &str,
    prefix: Option<&str>,
) -> Result<Option<Value>, String> {
    let sql = d.sql(&format!(
        "SELECT {} FROM acs_devices WHERE device_key = $1",
        cols(d)
    ));
    let Some(row) = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(key.to_string())
        .fetch_optional(pool)
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(None);
    };
    let mut out = dev_json(d, &row);
    let id = i(&row, "id");
    let esc = prefix
        .unwrap_or("")
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    let psql = d.sql(&format!(
        "SELECT path, value, xsd_type, CASE WHEN writable IS NULL THEN NULL WHEN writable THEN 1 ELSE 0 END AS writable, {} AS updated FROM acs_parameters \
         WHERE device_id = $1 AND secret = {} AND path LIKE $2 ESCAPE '\\' ORDER BY path LIMIT 5000",
        d.ts("updated_at"),
        if d == Dialect::Sqlite { "0" } else { "FALSE" }
    ));
    let rows = sqlx::query(sqlx::AssertSqlSafe(psql))
        .bind(id)
        .bind(format!("{esc}%"))
        .fetch_all(pool)
        .await
        .map_err(|e| e.to_string())?;
    out["parameters"] = Value::Array(
        rows.iter()
            .map(|r| {
                json!({
                    "path": s(r, "path"), "value": s(r, "value"), "type": s(r, "xsd_type"),
                    "writable": r.try_get::<Option<i64>, _>("writable").ok().flatten()
                        .or_else(|| r.try_get::<Option<i32>, _>("writable").ok().flatten().map(i64::from))
                        .map(|v| v != 0),
                    "updated_at": s(r, "updated"),
                })
            })
            .collect(),
    );
    // Nama parameter rahasia saja (tanpa nilai): UI perlu tahu path kata sandi WiFi yang dimiliki modem.
    let ssql = d.sql(&format!(
        "SELECT path FROM acs_parameters WHERE device_id = $1 AND secret = {} ORDER BY path LIMIT 500",
        if d == Dialect::Sqlite { "1" } else { "TRUE" }
    ));
    let names = sqlx::query(sqlx::AssertSqlSafe(ssql))
        .bind(id)
        .fetch_all(pool)
        .await
        .map_err(|e| e.to_string())?;
    out["secret_paths"] = names.iter().map(|r| json!(s(r, "path"))).collect();
    Ok(Some(out))
}

/// Event Inform terbaru sebuah perangkat.
pub async fn events(
    pool: &AnyPool,
    d: Dialect,
    key: &str,
    limit: i64,
) -> Result<Option<Value>, String> {
    let sql = d.sql(&format!(
        "SELECT e.code, e.command_key, e.detail, {} AS at FROM acs_device_events e \
         JOIN acs_devices v ON v.id = e.device_id WHERE v.device_key = $1 ORDER BY e.id DESC LIMIT $2",
        d.ts("e.at")
    ));
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(key.to_string())
        .bind(limit)
        .fetch_all(pool)
        .await
        .map_err(|e| e.to_string())?;
    Ok(Some(json!({
        "events": rows.iter().map(|r| json!({
            "code": s(r, "code"), "command_key": s(r, "command_key"), "detail": s(r, "detail"), "at": s(r, "at"),
        })).collect::<Vec<_>>()
    })))
}

/// Ringkasan angka untuk beranda UI.
pub async fn overview(pool: &AnyPool, d: Dialect) -> Result<Value, String> {
    let sql = format!(
        "SELECT COUNT(*) AS total, COALESCE(SUM(CASE WHEN {on} THEN 1 ELSE 0 END),0) AS online, \
         COALESCE(SUM(CASE WHEN {st} AND NOT {on} THEN 1 ELSE 0 END),0) AS stale FROM acs_devices",
        on = online_expr(d),
        st = recent_expr(d)
    );
    let r = sqlx::query(sqlx::AssertSqlSafe(sql))
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;
    let t = sqlx::query("SELECT status, COUNT(*) AS n FROM acs_tasks GROUP BY status")
        .fetch_all(pool)
        .await
        .map_err(|e| e.to_string())?;
    let mut tasks = serde_json::Map::new();
    for row in t {
        tasks.insert(s(&row, "status").unwrap_or_default(), json!(i(&row, "n")));
    }
    Ok(json!({
        "devices": {
            "total": i(&r, "total"), "online": i(&r, "online"), "stale": i(&r, "stale"),
            "offline": i(&r, "total") - i(&r, "online") - i(&r, "stale"),
        },
        "tasks": tasks,
        "waiting_devices": waiting_devices(pool).await?,
        "optical": optical(pool).await?,
        "vendors": vendors(pool).await?,
    }))
}

async fn waiting_devices(pool: &AnyPool) -> Result<i64, String> {
    sqlx::query("SELECT COUNT(DISTINCT device_key) AS n FROM acs_tasks WHERE status IN ('queued', 'running')")
        .fetch_one(pool)
        .await
        .map(|r| i(&r, "n"))
        .map_err(|e| e.to_string())
}

/// Jumlah modem per rentang redaman terima terakhir. Batasnya sama dengan warna redaman di web.
async fn optical(pool: &AnyPool) -> Result<Value, String> {
    let r = sqlx::query(
        "SELECT COALESCE(SUM(CASE WHEN rx > -20 THEN 1 ELSE 0 END),0) AS strong, \
         COALESCE(SUM(CASE WHEN rx <= -20 AND rx >= -25 THEN 1 ELSE 0 END),0) AS good, \
         COALESCE(SUM(CASE WHEN rx < -25 AND rx >= -27 THEN 1 ELSE 0 END),0) AS weak, \
         COALESCE(SUM(CASE WHEN rx < -27 THEN 1 ELSE 0 END),0) AS critical \
         FROM (SELECT CAST(value AS DOUBLE PRECISION) AS rx FROM acs_device_state \
               WHERE domain = 'optical.rx_power' AND valid AND value <> '') levels",
    )
    .fetch_one(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(json!({
        "strong": i(&r, "strong"), "good": i(&r, "good"), "weak": i(&r, "weak"), "critical": i(&r, "critical"),
    }))
}

/// Jumlah modem per produsen, terbanyak dulu; beda huruf besar-kecil dianggap sama.
async fn vendors(pool: &AnyPool) -> Result<Value, String> {
    let rows = sqlx::query(
        "SELECT MIN(TRIM(COALESCE(manufacturer, ''))) AS name, COUNT(*) AS n FROM acs_devices \
         GROUP BY LOWER(TRIM(COALESCE(manufacturer, ''))) ORDER BY n DESC, name",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(rows
        .iter()
        .map(|r| json!({ "name": s(r, "name").unwrap_or_default(), "count": i(r, "n") }))
        .collect())
}

/// Nilai ternormalisasi per domain (`acs_device_state`) sebuah perangkat.
pub async fn state(pool: &AnyPool, d: Dialect, key: &str) -> Result<Option<Value>, String> {
    let sql = d.sql(&format!(
        "SELECT st.domain, st.raw_path, st.raw_value, st.value, st.unit, st.encoding, \
         CASE WHEN st.valid THEN 1 ELSE 0 END AS valid, st.note, st.profile_key, st.profile_version, {} AS updated \
         FROM acs_device_state st JOIN acs_devices v ON v.id = st.device_id WHERE v.device_key = $1 ORDER BY st.domain",
        d.ts("st.updated_at")
    ));
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(key.to_string())
        .fetch_all(pool)
        .await
        .map_err(|e| e.to_string())?;
    let exists = sqlx::query(sqlx::AssertSqlSafe(
        d.sql("SELECT 1 AS x FROM acs_devices WHERE device_key = $1"),
    ))
    .bind(key.to_string())
    .fetch_optional(pool)
    .await
    .map_err(|e| e.to_string())?;
    if exists.is_none() {
        return Ok(None);
    }
    Ok(Some(json!({
        "state": rows.iter().map(|r| json!({
            "domain": s(r, "domain"), "raw_path": s(r, "raw_path"), "raw_value": s(r, "raw_value"),
            "value": s(r, "value"), "unit": s(r, "unit"), "encoding": s(r, "encoding"),
            "valid": i(r, "valid") == 1, "note": s(r, "note"),
            "profile_key": s(r, "profile_key"), "profile_version": r.try_get::<Option<i64>, _>("profile_version").ok().flatten()
                .or_else(|| r.try_get::<Option<i32>, _>("profile_version").ok().flatten().map(i64::from)),
            "updated_at": s(r, "updated"),
        })).collect::<Vec<_>>()
    })))
}

/// Nilai beberapa path untuk banyak perangkat sekaligus (untuk klien seperti NMS). Tanpa nilai rahasia.
/// `keys` kosong = semua perangkat. Hasil dibatasi `limit` baris.
pub async fn param_search(
    pool: &AnyPool,
    d: Dialect,
    paths: &[String],
    keys: &[String],
    limit: i64,
) -> Result<Value, String> {
    if paths.is_empty() {
        return Ok(json!({ "values": [] }));
    }
    let mut n = 0;
    let mut ph = |count: usize| {
        (0..count)
            .map(|_| {
                n += 1;
                format!("${n}")
            })
            .collect::<Vec<_>>()
            .join(",")
    };
    let pp = ph(paths.len());
    let kk = if keys.is_empty() {
        String::new()
    } else {
        format!(" AND v.device_key IN ({})", ph(keys.len()))
    };
    let secret = if d == Dialect::Sqlite { "0" } else { "FALSE" };
    let sql = d.sql(&format!(
        "SELECT v.device_key, p.path, p.value, {} AS updated FROM acs_parameters p JOIN acs_devices v ON v.id = p.device_id \
         WHERE p.secret = {secret} AND p.path IN ({pp}){kk} ORDER BY v.id, p.path LIMIT {}",
        d.ts("p.updated_at"),
        limit.clamp(1, 20000)
    ));
    let mut q = sqlx::query(sqlx::AssertSqlSafe(sql));
    for p in paths.iter().chain(keys.iter()) {
        q = q.bind(p.clone());
    }
    let rows = q.fetch_all(pool).await.map_err(|e| e.to_string())?;
    Ok(json!({
        "values": rows.iter().map(|r| json!({
            "device_key": s(r, "device_key"), "path": s(r, "path"), "value": s(r, "value"), "updated_at": s(r, "updated"),
        })).collect::<Vec<_>>()
    }))
}

/// Riwayat gangguan: tugas yang berakhir gagal/tidak diketahui (kode fault CWMP bila ada), terbaru dulu.
pub async fn faults(
    pool: &AnyPool,
    d: Dialect,
    device_key: Option<&str>,
    code: Option<i64>,
    limit: i64,
    offset: i64,
) -> Result<Value, String> {
    let mut w = vec!["status IN ('failed','unknown')".to_string()];
    let mut n = 0;
    if device_key.is_some() {
        n += 1;
        w.push(format!("device_key = ${n}"));
    }
    if code.is_some() {
        n += 1;
        w.push(format!("fault_code = ${n}"));
    }
    let w = w.join(" AND ");
    let list_sql = d.sql(&format!(
        "SELECT id, device_key, rpc, status, fault_code, fault_string, attempts, {} AS finished FROM acs_tasks \
         WHERE {w} ORDER BY id DESC LIMIT ${} OFFSET ${}",
        d.ts("finished_at"),
        n + 1,
        n + 2
    ));
    let count_sql = d.sql(&format!("SELECT COUNT(*) AS n FROM acs_tasks WHERE {w}"));
    let mut lq = sqlx::query(sqlx::AssertSqlSafe(list_sql));
    let mut cq = sqlx::query(sqlx::AssertSqlSafe(count_sql));
    if let Some(k) = device_key {
        lq = lq.bind(k.to_string());
        cq = cq.bind(k.to_string());
    }
    if let Some(c) = code {
        lq = lq.bind(c);
        cq = cq.bind(c);
    }
    let rows = lq
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
        .map_err(|e| e.to_string())?;
    let total = cq
        .fetch_one(pool)
        .await
        .map(|r| i(&r, "n"))
        .map_err(|e| e.to_string())?;
    Ok(json!({
        "total": total, "limit": limit, "offset": offset,
        "faults": rows.iter().map(|r| json!({
            "task_id": i(r, "id"), "device_key": s(r, "device_key"), "rpc": s(r, "rpc"), "status": s(r, "status"),
            "fault_code": r.try_get::<Option<i64>, _>("fault_code").ok().flatten()
                .or_else(|| r.try_get::<Option<i32>, _>("fault_code").ok().flatten().map(i64::from)),
            "fault_string": s(r, "fault_string"), "attempts": i(r, "attempts"), "finished_at": s(r, "finished"),
        })).collect::<Vec<_>>(),
    }))
}
