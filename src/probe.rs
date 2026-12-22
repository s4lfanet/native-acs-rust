//! Modem yang terlambat lapor dipanggil (Connection Request): yang ternyata hidup langsung
//! Inform dan kembali Aktif; yang tidak, alasannya ditampilkan di web. Hasil hanya di memori.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sqlx::{AnyPool, Row};

use crate::connreq::ConnReq;
use crate::persist::Dialect;

const CYCLE: Duration = Duration::from_secs(60);
const PER_CYCLE: usize = 20;
const AGAIN: Duration = Duration::from_secs(1800);

type Results = Mutex<HashMap<i64, (Instant, &'static str)>>;

fn results() -> &'static Results {
    static R: OnceLock<Results> = OnceLock::new();
    R.get_or_init(Default::default)
}

/// Hasil panggilan terakhir: `{status, ago_secs}` atau `null`.
pub fn result(device_id: i64) -> Value {
    let m = results().lock().unwrap_or_else(|e| e.into_inner());
    m.get(&device_id).map_or(
        Value::Null,
        |(at, status)| json!({ "status": status, "ago_secs": at.elapsed().as_secs() }),
    )
}

/// Satu putaran: panggil paling banyak [`PER_CYCLE`] modem terlambat yang belum dipanggil
/// dalam [`AGAIN`] terakhir. Mengembalikan jumlah yang dipanggil.
pub async fn run(pool: &AnyPool, d: Dialect, connreq: &Arc<ConnReq>) -> Result<usize, String> {
    let late = crate::devices::presence_expr(d, "stale").unwrap_or_default();
    let sql = format!(
        "SELECT id, conn_req_url, last_ip FROM acs_devices WHERE conn_req_url IS NOT NULL AND {late} \
         ORDER BY last_inform_at DESC"
    );
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
        .fetch_all(pool)
        .await
        .map_err(|e| e.to_string())?;
    let due: Vec<(i64, Option<String>, Option<String>)> = {
        let m = results().lock().unwrap_or_else(|e| e.into_inner());
        rows.iter()
            .filter_map(|r| {
                let id = r
                    .try_get::<i64, _>("id")
                    .or_else(|_| r.try_get::<i32, _>("id").map(i64::from))
                    .ok()?;
                m.get(&id)
                    .is_none_or(|(at, _)| at.elapsed() >= AGAIN)
                    .then(|| {
                        (
                            id,
                            r.try_get("conn_req_url").ok(),
                            r.try_get("last_ip").ok(),
                        )
                    })
            })
            .take(PER_CYCLE)
            .collect()
    };
    let n = due.len();
    let mut calls = tokio::task::JoinSet::new();
    for (id, url, ip) in due {
        let connreq = connreq.clone();
        calls.spawn(async move {
            (
                id,
                connreq.send(id, url.as_deref(), ip.as_deref()).await.status,
            )
        });
    }
    while let Some(Ok((id, status))) = calls.join_next().await {
        if status != "throttled" {
            let mut m = results().lock().unwrap_or_else(|e| e.into_inner());
            m.insert(id, (Instant::now(), status));
        }
    }
    Ok(n)
}

pub fn spawn(pool: AnyPool, d: Dialect, connreq: Arc<ConnReq>) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(CYCLE);
        tick.tick().await;
        loop {
            tick.tick().await;
            let started = Instant::now();
            let outcome = run(&pool, d, &connreq)
                .await
                .map(|n| format!("{n} modem dipanggil"));
            if let Err(e) = &outcome {
                tracing::warn!(error = %e, "modem terlambat tidak bisa diperiksa");
            }
            crate::jobs::record(
                "5-probe",
                "Panggil modem terlambat",
                CYCLE.as_secs(),
                started,
                outcome,
            );
        }
    });
}
