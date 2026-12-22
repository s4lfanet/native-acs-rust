//! Saringan daftar perangkat. Dipakai daftar di web dan aksi tag, supaya "semua hasil saringan"
//! selalu berarti modem yang sama dengan yang tampil.

use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{AnyPool, Row};

use crate::devices::{online_expr, presence_expr};
use crate::persist::Dialect;

/// Nama model yang ditampilkan: `ModelName`, atau `ProductClass` bila kosong.
const MODEL: &str = "COALESCE(NULLIF(TRIM(model_name), ''), TRIM(product_class))";
const VENDOR: &str = "TRIM(manufacturer)";
const VERSION: &str = "TRIM(COALESCE(software_version, ''))";
/// Nilai saringan untuk modem yang tidak punya data itu.
const NONE: &str = "-";
const HOT_CELSIUS: u32 = 60;
const DAY_SECS: u64 = 86_400;
const MAX_VALUE: usize = 128;

#[derive(Default, Deserialize)]
pub struct DeviceFilter {
    pub q: Option<String>,
    pub online: Option<bool>,
    pub presence: Option<String>,
    pub tag: Option<String>,
    /// Rentang redaman: `strong`, `good`, `weak`, `critical`, `none`.
    pub rx: Option<String>,
    pub vendor: Option<String>,
    pub model: Option<String>,
    pub version: Option<String>,
    /// `queued`, `failed`, `hot`, `new`, `rebooted`, `no_pppoe`.
    pub state: Option<String>,
}

/// Potongan `WHERE` beserta nilai untuk `$1..$n`.
pub struct Sql {
    pub where_: String,
    pub binds: Vec<String>,
}

fn filled(v: &Option<String>) -> Option<String> {
    let v = v.as_deref()?.trim();
    (!v.is_empty()).then(|| v.chars().take(MAX_VALUE).collect())
}

fn state_exists(cond: &str) -> String {
    format!(
        "EXISTS (SELECT 1 FROM acs_device_state st WHERE st.device_id = acs_devices.id AND st.valid \
         AND st.value <> '' AND {cond})"
    )
}

/// Angka ada di dalam CASE agar PostgreSQL tidak mencoba mengubah nilai domain lain menjadi angka.
fn number_exists(domain: &str, cond: &str) -> String {
    state_exists(&format!(
        "CASE WHEN st.domain = '{domain}' THEN CAST(st.value AS DOUBLE PRECISION) {cond} ELSE FALSE END"
    ))
}

fn rx_expr(band: &str) -> Option<String> {
    let cond = match band {
        "strong" => "> -20",
        "good" => "BETWEEN -25 AND -20",
        "weak" => "BETWEEN -27 AND -25",
        "critical" => "< -27",
        "none" => {
            let any = state_exists("st.domain = 'optical.rx_power'");
            return Some(format!("NOT {any}"));
        }
        _ => return None,
    };
    let expr = number_exists("optical.rx_power", cond);
    // Batas -25 milik rentang "baik", sama dengan warna redaman dan hitungan dashboard.
    Some(match band {
        "weak" => format!(
            "({expr} AND NOT {})",
            number_exists("optical.rx_power", "= -25")
        ),
        _ => expr,
    })
}

fn state_expr(d: Dialect, state: &str) -> Option<String> {
    let since = |column: &str| {
        let at = d.secs_ago(DAY_SECS);
        format!("({column} IS NOT NULL AND {column} >= {at})")
    };
    let task =
        |cond: String| format!("device_key IN (SELECT t.device_key FROM acs_tasks t WHERE {cond})");
    Some(match state {
        "queued" => task("t.status IN ('queued', 'running')".into()),
        "failed" => task(format!(
            "t.status = 'failed' AND {}",
            since("t.finished_at")
        )),
        "hot" => number_exists("optical.temperature", &format!(">= {HOT_CELSIUS}")),
        "new" => since("first_seen_at"),
        "rebooted" => since("last_boot_at"),
        "no_pppoe" => format!("NOT {}", state_exists("st.domain = 'wan.pppoe_username'")),
        _ => return None,
    })
}

impl DeviceFilter {
    /// `tags` = tabel tag tersedia (mode mandiri).
    pub fn sql(&self, d: Dialect, tags: bool) -> Sql {
        let mut parts = vec!["1=1".to_string()];
        let mut binds: Vec<String> = Vec::new();
        if let Some(t) = filled(&self.q) {
            let esc = t
                .to_lowercase()
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            binds.push(format!("%{esc}%"));
            let like = format!("LIKE ${} ESCAPE '\\'", binds.len());
            parts.push(format!(
                "(LOWER(serial_number) {like} OR LOWER(COALESCE(mac_address,'')) {like} \
                 OR LOWER(COALESCE(model_name,'')) {like} OR LOWER(device_key) {like} \
                 OR LOWER(COALESCE(last_ip,'')) {like} \
                 OR EXISTS (SELECT 1 FROM acs_device_state st WHERE st.device_id = acs_devices.id \
                    AND st.domain IN ('wan.pppoe_username','wan.ip','wifi.ssid_24','wifi.ssid_5') \
                    AND LOWER(COALESCE(st.value,'')) {like}))"
            ));
        }
        for (column, value) in [
            (VENDOR, &self.vendor),
            (MODEL, &self.model),
            (VERSION, &self.version),
        ] {
            let Some(v) = filled(value) else { continue };
            binds.push(if v == NONE { String::new() } else { v });
            parts.push(format!("LOWER({column}) = LOWER(${})", binds.len()));
        }
        if let Some(t) = filled(&self.tag).filter(|_| tags) {
            let any = "SELECT 1 FROM acs_device_tags t WHERE t.device_id = acs_devices.id";
            if t == NONE {
                parts.push(format!("NOT EXISTS ({any})"));
            } else {
                binds.push(t);
                parts.push(format!("EXISTS ({any} AND t.tag = ${})", binds.len()));
            }
        }
        match self.online {
            Some(true) => parts.push(online_expr(d)),
            Some(false) => parts.push(format!("NOT {}", online_expr(d))),
            None => {}
        }
        parts.extend(filled(&self.presence).and_then(|p| presence_expr(d, &p)));
        parts.extend(filled(&self.rx).and_then(|b| rx_expr(&b)));
        parts.extend(filled(&self.state).and_then(|s| state_expr(d, &s)));
        Sql {
            where_: parts.join(" AND "),
            binds,
        }
    }
}

/// Pilihan saringan yang benar-benar ada: merek, model, dan versi firmware beserta jumlahnya.
pub async fn facets(pool: &AnyPool) -> Result<Value, String> {
    let sql = format!(
        "SELECT MIN({VENDOR}) AS vendor, MIN({MODEL}) AS model, MIN({VERSION}) AS version, COUNT(*) AS n \
         FROM acs_devices GROUP BY LOWER({VENDOR}), LOWER({MODEL}), LOWER({VERSION}) ORDER BY 1, 2, 3"
    );
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
        .fetch_all(pool)
        .await
        .map_err(|e| e.to_string())?;
    let text = |r: &sqlx::any::AnyRow, c: &str| {
        let v = r.try_get::<Option<String>, _>(c).ok().flatten();
        v.filter(|v| !v.is_empty()).unwrap_or_else(|| NONE.into())
    };
    let groups: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({
                "vendor": text(r, "vendor"), "model": text(r, "model"), "version": text(r, "version"),
                "count": r.try_get::<i64, _>("n").unwrap_or(0),
            })
        })
        .collect();
    Ok(json!({ "groups": groups }))
}
