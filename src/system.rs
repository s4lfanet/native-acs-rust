//! Informasi sistem: CPU, memori, disk, proses ACS, database, dan pekerjaan latar.
//! Angka host dibaca dari `/proc` (Linux); di sistem lain nilainya kosong. Di dalam container
//! (LXC, Docker) `/proc` bisa berisi angka server fisik, jadi pemakaian dibaca dari cgroup v2.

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

const CGROUP: &str = "/sys/fs/cgroup";

/// Pemakaian container dari cgroup v2. `None` di server biasa: cgroup akarnya tidak punya
/// `memory.current`.
#[derive(Debug, PartialEq)]
struct Container {
    memory: Usage,
    swap: Usage,
}

/// `total` kosong bila batas container tidak terbaca dari dalam.
#[derive(Debug, PartialEq)]
struct Usage {
    used: u64,
    total: Option<u64>,
    /// Kapasitas server fisik, hanya bila batas container tidak terbaca.
    server: Option<u64>,
}

impl Usage {
    fn json(&self) -> Value {
        json!({ "total": self.total, "used": self.used, "server": self.server })
    }
}

/// `lxcfs` = `/proc/meminfo` sudah berisi batas container, bukan server fisik. `outside` = salinan
/// `/proc/meminfo` dari luar pembatasan layanan (`ACS_MEMINFO`, dibuat systemd saat mulai).
fn container(dir: &str, meminfo: &str, lxcfs: bool, outside: &str) -> Option<Container> {
    let number = |file: &str| read(&format!("{dir}/{file}"))?.trim().parse::<u64>().ok();
    let current = number("memory.current")?;
    let cache = read(&format!("{dir}/memory.stat"))
        .and_then(|s| cgroup_value(&s, "inactive_file"))
        .unwrap_or(0);
    let limit = |file: &str, key: &str| {
        let seen = field(meminfo, key);
        // Batas cgroup boleh lebih besar dari RAM fisik; yang berlaku yang terkecil.
        match number(file) {
            Some(max) => Some(seen.map_or(max, |s| max.min(s))),
            None if lxcfs => seen,
            // Sama dengan server fisik berarti salinannya pun tidak memuat batas container.
            None => field(outside, key).filter(|&own| seen.is_none_or(|s| own < s)),
        }
    };
    let usage = |used: u64, file: &str, key: &str| {
        let total = limit(file, key);
        let server = field(meminfo, key).filter(|_| total.is_none());
        Usage {
            used,
            total,
            server,
        }
    };
    Some(Container {
        memory: usage(current.saturating_sub(cache), "memory.max", "MemTotal"),
        swap: usage(
            number("memory.swap.current").unwrap_or(0),
            "memory.swap.max",
            "SwapTotal",
        ),
    })
}

/// Nilai baris `kunci 123` pada berkas statistik cgroup.
fn cgroup_value(text: &str, key: &str) -> Option<u64> {
    text.lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix(' '))?
        .trim()
        .parse()
        .ok()
}

/// Apakah `file` di `/proc` disediakan lxcfs (isinya sudah milik container).
fn from_lxcfs(mountinfo: &str, file: &str) -> bool {
    mountinfo
        .lines()
        .any(|l| l.split_whitespace().nth(4) == Some(file) && l.contains("fuse.lxcfs"))
}

/// Detik sejak proses pertama container dimulai, dari waktu nyala server fisik.
fn init_age(uptime: f64, init_stat: &str) -> Option<f64> {
    const TICKS_PER_SEC: f64 = 100.0;
    let start: f64 = init_stat
        .rsplit_once(')')?
        .1
        .split_whitespace()
        .nth(19)?
        .parse()
        .ok()?;
    Some((uptime - start / TICKS_PER_SEC).max(0.0))
}

/// CPU container % dari core miliknya: selisih `usage_usec` dibagi waktu dan jumlah core.
async fn container_cpu(cores: usize) -> Option<f64> {
    let sample = || cgroup_value(&read(&format!("{CGROUP}/cpu.stat"))?, "usage_usec");
    let (a, at) = (sample()?, std::time::Instant::now());
    tokio::time::sleep(Duration::from_millis(500)).await;
    let used = sample()?.saturating_sub(a) as f64;
    let pct = used * 100.0 / (at.elapsed().as_micros() as f64 * cores.max(1) as f64);
    Some((pct.min(100.0) * 10.0).round() / 10.0)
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
    let mem = read("/proc/meminfo").unwrap_or_default();
    let mounts = read("/proc/self/mountinfo").unwrap_or_default();
    let outside = std::env::var("ACS_MEMINFO")
        .ok()
        .and_then(|p| read(&p))
        .unwrap_or_default();
    let lxcfs = from_lxcfs(&mounts, "/proc/meminfo");
    let own = container(CGROUP, &mem, lxcfs, &outside);
    let cores = std::thread::available_parallelism().ok().map(|n| n.get());
    let (cpu, own_cpu) = tokio::join!(cpu_percent(), async {
        match &own {
            Some(_) => container_cpu(cores.unwrap_or(1)).await,
            None => None,
        }
    });
    let uptime = read("/proc/uptime")
        .and_then(|u| u.split_whitespace().next()?.parse::<f64>().ok())
        .map(|up| match &own {
            Some(_) if !from_lxcfs(&mounts, "/proc/uptime") => read("/proc/1/stat")
                .and_then(|s| init_age(up, &s))
                .unwrap_or(up),
            _ => up,
        });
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
            "container": own.is_some(),
            "uptime_secs": uptime.map(|v| v as u64),
            "cpu_cores": cores,
            "cpu_percent": if own.is_some() { own_cpu } else { cpu.map(|c| c.0) },
            // Load di container adalah milik server fisik, jadi tidak ditampilkan.
            "load": if own.is_some() { Vec::new() } else { load },
            "memory": own.as_ref().map(|c| c.memory.json()).or_else(|| used("MemTotal", "MemAvailable")),
            "swap": own.as_ref().map(|c| c.swap.json()).or_else(|| used("SwapTotal", "SwapFree")),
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
    fn container_usage_comes_from_cgroup() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().to_str().unwrap();
        let mem = "MemTotal: 16000 kB\nSwapTotal: 8000 kB\n";
        assert_eq!(container(dir, mem, false, ""), None);
        let put = |f: &str, v: &str| std::fs::write(tmp.path().join(f), v).unwrap();
        put("memory.current", "5000\n");
        put("memory.stat", "anon 1\ninactive_file 2000\n");
        put("memory.max", "max\n");
        let total = |lxcfs| container(dir, mem, lxcfs, "").unwrap().memory;
        // tanpa lxcfs, 16000 kB adalah RAM server fisik dan tidak boleh diaku batas container
        assert_eq!(
            total(false),
            Usage {
                used: 3000,
                total: None,
                server: Some(16_384_000)
            }
        );
        assert_eq!(total(true).total, Some(16_384_000));
        let outside = |text: &str| container(dir, mem, false, text).unwrap();
        let own = outside("MemTotal: 4000 kB\nSwapTotal: 0 kB\n");
        assert_eq!(
            (own.memory.total, own.memory.server, own.swap.total),
            (Some(4_096_000), None, Some(0))
        );
        assert_eq!(outside(mem).memory.total, None);
        put("memory.max", "1048576\n");
        assert_eq!(total(false).total, Some(1_048_576));

        let mounts = "90 80 0:50 /proc/meminfo /proc/meminfo rw - fuse.lxcfs lxcfs rw";
        assert!(from_lxcfs(mounts, "/proc/meminfo") && !from_lxcfs(mounts, "/proc/uptime"));
        let init = "1 (systemd) S 0 1 1 0 -1 0 0 0 0 0 1 1 0 0 20 0 1 0 5000 0 0";
        assert_eq!(init_age(80.0, init), Some(30.0));
    }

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
