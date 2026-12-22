//! Informasi sistem: CPU, memori, disk, proses ACS, database, dan pekerjaan latar.
//! Angka host dibaca dari `/proc` (Linux); di sistem lain nilainya kosong.

use std::time::Duration;

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};
use sqlx::Row;

use crate::app::Shared;

fn read(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// (total, idle) dari baris `cpu` di `/proc/stat`.
fn cpu_ticks(stat: &str) -> Option<(u64, u64)> {
    let ticks: Vec<u64> = stat
        .lines()
        .next()?
        .strip_prefix("cpu ")?
        .split_whitespace()
        .take(8)
        .filter_map(|v| v.parse().ok())
        .collect();
    // idle + iowait
    Some((ticks.iter().sum(), ticks.get(3)? + ticks.get(4)?))
}

/// utime + stime dari `/proc/self/stat`. Nama proses boleh berisi spasi, jadi mulai setelah `)`.
fn process_ticks(stat: &str) -> Option<u64> {
    let mut f = stat.rsplit_once(')')?.1.split_whitespace().skip(11);
    Some(f.next()?.parse::<u64>().ok()? + f.next()?.parse::<u64>().ok()?)
}

/// Nilai `Kunci:   123 kB` dalam byte (atau apa adanya bila tanpa satuan).
fn field(text: &str, key: &str) -> Option<u64> {
    let rest = text
        .lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix(':'))?;
    let mut parts = rest.split_whitespace();
    let n: u64 = parts.next()?.parse().ok()?;
    Some(if parts.next() == Some("kB") {
        n * 1024
    } else {
        n
    })
}

/// (pemakaian CPU host %, pemakaian CPU proses % dari seluruh core).
async fn cpu_percent() -> Option<(f64, f64)> {
    let sample = || {
        Some((
            cpu_ticks(&read("/proc/stat")?)?,
            process_ticks(&read("/proc/self/stat")?)?,
        ))
    };
    let (a, pa) = sample()?;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let (b, pb) = sample()?;
    let total = b.0.saturating_sub(a.0);
    if total == 0 {
        return None;
    }
    let busy = total.saturating_sub(b.1.saturating_sub(a.1));
    let pct = |v: u64| (v as f64 * 1000.0 / total as f64).round() / 10.0;
    Some((pct(busy), pct(pb.saturating_sub(pa))))
}

/// (total, terpakai) byte dari keluaran `df -Pk`.
fn parse_df(out: &str) -> Option<(u64, u64)> {
    let mut f = out.lines().nth(1)?.split_whitespace().skip(1);
    Some((
        f.next()?.parse::<u64>().ok()? * 1024,
        f.next()?.parse::<u64>().ok()? * 1024,
    ))
}

/// Folder data: tempat file SQLite, selain itu `/`.
fn data_dir(database_url: &str) -> String {
    database_url
        .strip_prefix("sqlite:")
        .map(|p| p.split('?').next().unwrap_or(p))
        .map(|p| p.strip_prefix("//").unwrap_or(p))
        .and_then(|p| std::path::Path::new(p).parent()?.to_str())
        .filter(|d| !d.is_empty())
        .unwrap_or("/")
        .to_string()
}

async fn disk(dir: &str) -> Value {
    let out = tokio::time::timeout(
        Duration::from_secs(3),
        tokio::process::Command::new("df")
            .args(["-Pk", "--", dir])
            .kill_on_drop(true)
            .output(),
    )
    .await;
    match out {
        Ok(Ok(o)) => match parse_df(&String::from_utf8_lossy(&o.stdout)) {
            Some((total, used)) => json!({ "path": dir, "total": total, "used": used }),
            None => Value::Null,
        },
        _ => Value::Null,
    }
}

async fn database(s: &Shared) -> Value {
    let postgres = s.cfg.database_url.starts_with("postgres");
    let sql = if postgres {
        "SELECT pg_database_size(current_database()) AS size"
    } else {
        "SELECT page_count * page_size AS size FROM pragma_page_count(), pragma_page_size()"
    };
    let size = sqlx::query(sql)
        .fetch_one(&s.pool)
        .await
        .ok()
        .and_then(|r| r.try_get::<i64, _>("size").ok());
    json!({ "engine": if postgres { "PostgreSQL" } else { "SQLite" }, "size": size })
}

async fn info(State(s): State<Shared>) -> Json<Value> {
    let cpu = cpu_percent().await;
    let mem = read("/proc/meminfo").unwrap_or_default();
    let status = read("/proc/self/status").unwrap_or_default();
    let load: Vec<f64> = read("/proc/loadavg")
        .map(|l| {
            l.split_whitespace()
                .take(3)
                .filter_map(|v| v.parse().ok())
                .collect()
        })
        .unwrap_or_default();
    let used = |total: &str, free: &str| {
        let t = field(&mem, total)?;
        Some(json!({ "total": t, "used": t.saturating_sub(field(&mem, free)?) }))
    };
    let trimmed = |path: &str| read(path).map(|v| v.trim().to_string());
    Json(json!({
        "host": {
            "hostname": trimmed("/proc/sys/kernel/hostname"),
            "kernel": trimmed("/proc/sys/kernel/osrelease"),
            "uptime_secs": read("/proc/uptime")
                .and_then(|u| u.split_whitespace().next()?.parse::<f64>().ok())
                .map(|v| v as u64),
            "cpu_cores": std::thread::available_parallelism().ok().map(|n| n.get()),
            "cpu_percent": cpu.map(|c| c.0),
            "load": load,
            "memory": used("MemTotal", "MemAvailable"),
            "swap": used("SwapTotal", "SwapFree"),
            "disk": disk(&data_dir(&s.cfg.database_url)).await,
        },
        "process": {
            "pid": std::process::id(),
            "version": env!("CARGO_PKG_VERSION"),
            "uptime_secs": crate::jobs::service_uptime_secs(),
            "cpu_percent": cpu.map(|c| c.1),
            "rss": field(&status, "VmRSS"),
            "threads": field(&status, "Threads"),
            "open_files": std::fs::read_dir("/proc/self/fd").ok().map(Iterator::count),
        },
        "database": database(&s).await,
        "jobs": crate::jobs::snapshot(),
    }))
}

pub fn routes() -> Router<Shared> {
    Router::new().route("/system/info", get(info))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_formats() {
        assert_eq!(
            cpu_ticks("cpu  10 0 10 70 10 0 0 0 0 0\ncpu0 1"),
            Some((100, 80))
        );
        assert_eq!(
            process_ticks("7 (a b) S 1 1 1 0 -1 0 0 0 0 0 3 4 0 0"),
            Some(7)
        );
        assert_eq!(field("VmRSS:\t  2 kB\nThreads:\t5", "VmRSS"), Some(2048));
        assert_eq!(field("VmRSS:\t  2 kB\nThreads:\t5", "Threads"), Some(5));
        assert_eq!(
            parse_df("h\n/dev/sda1 100 40 60 40% /"),
            Some((102_400, 40_960))
        );
        assert_eq!(
            data_dir("sqlite:///var/lib/native-acs/acs.db?mode=rwc"),
            "/var/lib/native-acs"
        );
        assert_eq!(data_dir("postgres://x@y/z"), "/");
    }
}
