//! Cadangan database SQLite yang aman saat layanan berjalan (`VACUUM INTO`), dipakai updater sebelum
//! mengganti biner. PostgreSQL dicadangkan dengan `pg_dump` oleh operator (dilewati di sini).

use std::path::{Path, PathBuf};

use sqlx::{AnyPool, Row};

use crate::persist::Dialect;

pub const KEEP: usize = 3;
const PREFIX: &str = "native-acs-";
const SUFFIX: &str = ".db";

/// Buat cadangan di `dir`. `Ok(None)` = tidak ada yang dicadangkan (PostgreSQL, atau DB masih kosong).
pub async fn run(
    pool: &AnyPool,
    d: Dialect,
    dir: &Path,
    keep: usize,
) -> Result<Option<PathBuf>, String> {
    if d != Dialect::Sqlite {
        return Ok(None);
    }
    let n: i64 = sqlx::query("SELECT COUNT(*) AS n FROM sqlite_master")
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?
        .try_get("n")
        .map_err(|e| e.to_string())?;
    if n == 0 {
        return Ok(None);
    }
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("tidak bisa membuat {}: {e}", dir.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    let stamp: String = sqlx::query("SELECT strftime('%Y%m%d-%H%M%S','now') AS t")
        .fetch_one(pool)
        .await
        .map_err(|e| e.to_string())?
        .try_get("t")
        .map_err(|e| e.to_string())?;
    let file = dir.join(format!("{PREFIX}{stamp}{SUFFIX}"));
    if file.exists() {
        return Ok(Some(file)); // sudah ada cadangan detik yang sama
    }
    let path = file
        .to_str()
        .ok_or("path cadangan bukan UTF-8")?
        .to_string();
    sqlx::query("VACUUM INTO $1")
        .bind(path)
        .execute(pool)
        .await
        .map_err(|e| format!("VACUUM INTO gagal: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600));
    }
    prune(dir, keep);
    Ok(Some(file))
}

/// Sisakan `keep` cadangan terbaru (nama berurut waktu).
pub fn prune(dir: &Path, keep: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<PathBuf> = rd
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(PREFIX) && n.ends_with(SUFFIX))
        })
        .collect();
    files.sort();
    let excess = files.len().saturating_sub(keep);
    for old in files.into_iter().take(excess) {
        let _ = std::fs::remove_file(old);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prune_keeps_newest() {
        let dir = std::env::temp_dir().join(format!("nacs-prune-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for i in 1..=8 {
            std::fs::write(dir.join(format!("native-acs-20260101-00000{i}.db")), b"x").unwrap();
        }
        std::fs::write(dir.join("lain.txt"), b"x").unwrap();
        prune(&dir, 5);
        let mut left: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left.len(), 6); // 5 cadangan + lain.txt
        assert!(!left.contains(&"native-acs-20260101-000001.db".to_string()));
        assert!(left.contains(&"native-acs-20260101-000008.db".to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
