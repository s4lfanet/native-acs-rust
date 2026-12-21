//! API sinkronisasi untuk klien yang menyimpan salinan data ACS (mis. NMS di server terpisah).
//!
//! * Ekspor bertahap: `GET /api/v1/sync/{tabel}?since=&after_id=&limit=&offset=` — baris beserta `id` asli,
//!   urut stabil, aman diulang (klien memakai tumpang-tindih waktu; penerima melakukan upsert).
//! * Impor idempoten: `POST /api/v1/sync/{tabel}` `{"rows":[…]}` — upsert menurut `id` agar `id` dipertahankan
//!   (dipakai memindahkan data dari DB NMS lama tanpa mengubah `device_id` yang dirujuk tabel NMS).
//!
//! Tabel dan kolom berasal dari daftar tetap di bawah (bukan input), nilai selalu lewat bind.

use serde_json::{Map, Value, json};
use sqlx::{AnyPool, Row};

use crate::persist::Dialect;

#[derive(Clone, Copy, PartialEq, Eq)]
enum K {
    Int,
    Str,
    Time,
    Bool,
}

struct Col {
    name: &'static str,
    kind: K,
    null: bool,
}

const fn c(name: &'static str, kind: K, null: bool) -> Col {
    Col { name, kind, null }
}

pub struct Table {
    pub name: &'static str,
    cols: &'static [Col],
    /// Ekspresi SQL waktu perubahan untuk `since`; `None` = hanya `after_id`.
    change_ts: Option<&'static str>,
}

use K::{Bool, Int, Str, Time};

static DEVICES: Table = Table {
    name: "acs_devices",
    change_ts: Some("COALESCE(last_inform_at, first_seen_at)"),
    cols: &[
        c("id", Int, false),
        c("device_key", Str, false),
        c("oui", Str, false),
        c("product_class", Str, false),
        c("serial_number", Str, false),
        c("manufacturer", Str, false),
        c("model_name", Str, true),
        c("software_version", Str, true),
        c("hardware_version", Str, true),
        c("data_model", Str, true),
        c("conn_req_url", Str, true),
        c("last_ip", Str, true),
        c("inform_count", Int, false),
        c("first_seen_at", Time, true),
        c("last_inform_at", Time, true),
        c("last_boot_at", Time, true),
        c("last_bootstrap_at", Time, true),
        c("profile_key", Str, true),
        c("profile_version", Int, true),
        c("profile_status", Str, true),
        c("mac_address", Str, true),
    ],
};
static EVENTS: Table = Table {
    name: "acs_device_events",
    change_ts: None,
    cols: &[
        c("id", Int, false),
        c("device_id", Int, false),
        c("code", Str, false),
        c("command_key", Str, false),
        c("detail", Str, true),
        c("at", Time, false),
    ],
};
static PARAMETERS: Table = Table {
    name: "acs_parameters",
    change_ts: Some("updated_at"),
    cols: &[
        c("id", Int, false),
        c("device_id", Int, false),
        c("path", Str, false),
        c("value", Str, false),
        c("xsd_type", Str, false),
        c("writable", Bool, true),
        c("secret", Bool, false),
        c("updated_at", Time, false),
    ],
};
static STATE: Table = Table {
    name: "acs_device_state",
    change_ts: Some("updated_at"),
    cols: &[
        c("id", Int, false),
        c("device_id", Int, false),
        c("domain", Str, false),
        c("raw_path", Str, false),
        c("raw_value", Str, false),
        c("value", Str, true),
        c("unit", Str, false),
        c("encoding", Str, false),
        c("valid", Bool, false),
        c("note", Str, true),
        c("profile_key", Str, true),
        c("profile_version", Int, true),
        c("updated_at", Time, false),
    ],
};
static TASKS: Table = Table {
    name: "acs_tasks",
    change_ts: Some("COALESCE(finished_at, claimed_at, created_at)"),
    cols: &[
        c("id", Int, false),
        c("device_key", Str, false),
        c("rpc", Str, false),
        c("payload", Str, false),
        c("payload_encrypted", Bool, false),
        c("status", Str, false),
        c("priority", Int, false),
        c("idempotency_key", Str, true),
        c("attempts", Int, false),
        c("max_attempts", Int, false),
        c("not_before", Time, true),
        c("expires_at", Time, true),
        c("created_at", Time, false),
        c("claimed_at", Time, true),
        c("finished_at", Time, true),
        c("result", Str, true),
        c("fault_code", Int, true),
        c("fault_string", Str, true),
        c("created_by", Str, true),
    ],
};
static ATTEMPTS: Table = Table {
    name: "acs_task_attempts",
    change_ts: None,
    cols: &[
        c("id", Int, false),
        c("task_id", Int, false),
        c("started_at", Time, false),
        c("ended_at", Time, true),
        c("outcome", Str, true),
        c("detail", Str, true),
    ],
};

/// Urutan impor (induk dulu): devices → anak.
pub const IMPORT_ORDER: [&str; 6] = [
    "devices",
    "parameters",
    "state",
    "events",
    "tasks",
    "attempts",
];

pub fn table(key: &str) -> Option<&'static Table> {
    Some(match key {
        "devices" => &DEVICES,
        "events" => &EVENTS,
        "parameters" => &PARAMETERS,
        "state" => &STATE,
        "tasks" => &TASKS,
        "attempts" => &ATTEMPTS,
        _ => return None,
    })
}

pub const MAX_EXPORT: i64 = 5000;
pub const MAX_IMPORT_ROWS: usize = 500;

pub fn valid_ts(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 19
        && b.iter().enumerate().all(|(i, ch)| match i {
            4 | 7 => *ch == b'-',
            10 => *ch == b' ',
            13 | 16 => *ch == b':',
            _ => ch.is_ascii_digit(),
        })
}

fn select_expr(d: Dialect, col: &Col) -> String {
    let n = col.name;
    match col.kind {
        K::Int | K::Str => n.to_string(),
        K::Time => format!("{} AS {n}", d.ts(n)),
        K::Bool => format!("CASE WHEN {n} IS NULL THEN NULL WHEN {n} THEN 1 ELSE 0 END AS {n}"),
    }
}

fn get_i64(r: &sqlx::any::AnyRow, c: &str) -> Option<i64> {
    r.try_get::<Option<i64>, _>(c)
        .ok()
        .flatten()
        .or_else(|| r.try_get::<Option<i32>, _>(c).ok().flatten().map(i64::from))
}

impl Table {
    /// Satu halaman ekspor. `since` (waktu UTC) menyaring perubahan; `after_id` untuk tabel tanpa waktu.
    pub async fn export(
        &self,
        pool: &AnyPool,
        d: Dialect,
        since: Option<&str>,
        after_id: i64,
        limit: i64,
        offset: i64,
    ) -> Result<Value, String> {
        let cols = self
            .cols
            .iter()
            .map(|c| select_expr(d, c))
            .collect::<Vec<_>>()
            .join(", ");
        let (where_, order, bind_since) = match (self.change_ts, since) {
            (Some(ts), Some(_)) => {
                let cmp = match d {
                    Dialect::Sqlite => format!("substr(CAST({ts} AS TEXT),1,19) >= $1"),
                    Dialect::Postgres => format!("{ts} >= CAST($1 AS TIMESTAMP)"),
                };
                (format!("id > $2 AND {cmp}"), format!("{ts}, id"), true)
            }
            (Some(ts), None) => ("id > $2".to_string(), format!("{ts}, id"), false),
            (None, _) => ("id > $2".to_string(), "id".to_string(), false),
        };
        // Selalu bind $1 dan $2 agar nomor placeholder konsisten (nilai $1 dipakai bila `bind_since`).
        let where_ = if bind_since {
            where_
        } else {
            format!("CAST($1 AS TEXT) = CAST($1 AS TEXT) AND {where_}")
        };
        let sql = d.sql(&format!(
            "SELECT {cols} FROM {} WHERE {where_} ORDER BY {order} LIMIT {} OFFSET {}",
            self.name,
            limit.clamp(1, MAX_EXPORT),
            offset.max(0)
        ));
        let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(since.unwrap_or("").to_string())
            .bind(after_id)
            .fetch_all(pool)
            .await
            .map_err(|e| e.to_string())?;
        let out: Vec<Value> = rows
            .iter()
            .map(|r| {
                let mut m = Map::new();
                for col in self.cols {
                    let v = match col.kind {
                        K::Int | K::Bool => get_i64(r, col.name).map_or(Value::Null, |v| json!(v)),
                        K::Str | K::Time => r
                            .try_get::<Option<String>, _>(col.name)
                            .ok()
                            .flatten()
                            .map_or(Value::Null, Value::String),
                    };
                    m.insert(col.name.to_string(), v);
                }
                Value::Object(m)
            })
            .collect();
        Ok(json!({ "table": self.name, "count": out.len(), "rows": out }))
    }

    /// Upsert menurut `id`. Mengembalikan jumlah baris yang diproses.
    pub async fn import(
        &self,
        pool: &AnyPool,
        d: Dialect,
        rows: &[Value],
    ) -> Result<usize, String> {
        let names: Vec<&str> = self.cols.iter().map(|c| c.name).collect();
        let placeholders: Vec<String> = self
            .cols
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let p = format!("${}", i + 1);
                match (d, c.kind) {
                    (Dialect::Postgres, K::Time) => format!("CAST({p} AS TIMESTAMP)"),
                    (Dialect::Postgres, K::Bool) => format!("({p} <> 0)"),
                    _ => p,
                }
            })
            .collect();
        let updates: Vec<String> = names
            .iter()
            .filter(|n| **n != "id")
            .map(|n| format!("{n} = excluded.{n}"))
            .collect();
        let sql = d.sql(&format!(
            "INSERT INTO {} ({}) VALUES ({}) ON CONFLICT (id) DO UPDATE SET {}",
            self.name,
            names.join(", "),
            placeholders.join(", "),
            updates.join(", ")
        ));
        let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
        for (n, row) in rows.iter().enumerate() {
            let obj = row
                .as_object()
                .ok_or_else(|| format!("baris {n}: bukan objek"))?;
            let mut q = sqlx::query(sqlx::AssertSqlSafe(sql.clone()));
            for col in self.cols {
                let v = obj.get(col.name).filter(|v| !v.is_null());
                if v.is_none() && !col.null {
                    return Err(format!("baris {n}: kolom {} wajib", col.name));
                }
                q = match col.kind {
                    K::Int | K::Bool => {
                        let x = match v {
                            None => None,
                            Some(v) => Some(
                                v.as_i64()
                                    .or_else(|| v.as_bool().map(i64::from))
                                    .ok_or_else(|| {
                                        format!("baris {n}: {} bukan angka", col.name)
                                    })?,
                            ),
                        };
                        q.bind(x)
                    }
                    K::Str => {
                        let x = match v {
                            None => None,
                            Some(v) => Some(
                                v.as_str()
                                    .ok_or_else(|| format!("baris {n}: {} bukan teks", col.name))?
                                    .to_string(),
                            ),
                        };
                        q.bind(x)
                    }
                    K::Time => {
                        let x = match v {
                            None => None,
                            Some(v) => {
                                let s = v.as_str().unwrap_or("");
                                let s = s.get(..19).unwrap_or(s);
                                if !valid_ts(s) {
                                    return Err(format!(
                                        "baris {n}: {} bukan waktu YYYY-MM-DD HH:MM:SS",
                                        col.name
                                    ));
                                }
                                Some(s.to_string())
                            }
                        };
                        q.bind(x)
                    }
                };
            }
            q.execute(&mut *tx)
                .await
                .map_err(|e| format!("baris {n}: {e}"))?;
        }
        tx.commit().await.map_err(|e| e.to_string())?;
        Ok(rows.len())
    }

    /// PostgreSQL: sesuaikan urutan id setelah impor ber-id eksplisit. SQLite: tidak perlu.
    pub async fn fix_sequence(&self, pool: &AnyPool, d: Dialect) {
        if d == Dialect::Postgres {
            let sql = format!(
                "SELECT setval(pg_get_serial_sequence('{0}', 'id'), COALESCE((SELECT MAX(id) FROM {0}), 1))",
                self.name
            );
            let _ = sqlx::query(sqlx::AssertSqlSafe(sql)).execute(pool).await;
        }
    }
}

pub async fn server_time(pool: &AnyPool, d: Dialect) -> Result<String, String> {
    let sql = format!(
        "SELECT {} AS t",
        match d {
            Dialect::Sqlite => "strftime('%Y-%m-%d %H:%M:%S','now')".to_string(),
            Dialect::Postgres =>
                "to_char(NOW() AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI:SS')".to_string(),
        }
    );
    let r = sqlx::query(sqlx::AssertSqlSafe(sql))
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?;
    r.try_get::<String, _>("t").map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_validation() {
        assert!(valid_ts("2026-12-21 20:30:00"));
        assert!(!valid_ts("2026-12-21T20:30:00"));
        assert!(!valid_ts("2026-12-21 20:30"));
        assert!(!valid_ts("x'; DROP TABLE acs_devices;--"));
    }

    #[test]
    fn tables_known() {
        for k in IMPORT_ORDER {
            assert!(table(k).is_some(), "{k}");
        }
        assert!(table("users").is_none());
    }
}
