//! Skema database milik ACS sendiri (mode mandiri, `ACS_AUTO_SCHEMA=1`).
//!
//! Mode terpadu dengan NMS tidak memakai ini: tabel dibuat NMS. Di mode mandiri DDL tertanam
//! di biner dibuat saat start bila tabel belum ada, lalu versi skema dicatat di `acs_schema_meta`.
//! Perubahan skema berikutnya = tambah entri di `MIGRATIONS` (urut, tidak boleh diubah setelah rilis).

use sqlx::AnyPool;

use crate::db;
use crate::persist::Dialect;

/// Versi skema yang dibuat biner ini (DDL dasar = versi 1; versi 2 = akun & sesi web;
/// versi 3 = pengaturan, tag, aturan provision, preset;
/// versi 4 = workflow; versi 5 = firmware & aksi massal; versi 6 = ingatan `id` modem yang dihapus).
pub const SCHEMA_VERSION: i64 = 6;

const SQLITE_DDL: &str = include_str!("../schema/sqlite.sql");
const POSTGRES_DDL: &str = include_str!("../schema/postgres.sql");

type Migrations = &'static [(i64, &'static [&'static str])];

/// Migrasi setelah versi dasar: `(versi, [pernyataan SQL])`. Per dialek; tidak boleh diubah setelah rilis.
const SQLITE_MIGRATIONS: Migrations = &[
    (
        2,
        &[
            "CREATE TABLE acs_users (id INTEGER PRIMARY KEY AUTOINCREMENT, username VARCHAR(64) NOT NULL UNIQUE, \
         password_hash VARCHAR(255) NOT NULL, role VARCHAR(16) NOT NULL, active INTEGER NOT NULL DEFAULT 1, \
         created_at DATETIME NOT NULL, last_login_at DATETIME)",
            "CREATE TABLE acs_sessions (id INTEGER PRIMARY KEY AUTOINCREMENT, \
         user_id INTEGER NOT NULL REFERENCES acs_users (id) ON DELETE CASCADE, token_hash VARCHAR(64) NOT NULL UNIQUE, \
         created_at DATETIME NOT NULL, expires_at DATETIME NOT NULL, ip VARCHAR(64))",
            "CREATE INDEX ix_acs_sessions_user ON acs_sessions (user_id)",
        ],
    ),
    (
        3,
        &[
            "CREATE TABLE acs_settings (key VARCHAR(64) PRIMARY KEY, value TEXT NOT NULL)",
            "CREATE TABLE acs_device_tags (device_id INTEGER NOT NULL REFERENCES acs_devices (id) ON DELETE CASCADE, tag VARCHAR(32) NOT NULL, PRIMARY KEY (device_id, tag))",
            "CREATE TABLE acs_prov_rules (id INTEGER PRIMARY KEY AUTOINCREMENT, builtin_key VARCHAR(32), name VARCHAR(120) NOT NULL, enabled INTEGER NOT NULL DEFAULT 0, mode VARCHAR(8) NOT NULL, def TEXT NOT NULL, updated_at DATETIME NOT NULL, updated_by VARCHAR(100))",
            "CREATE TABLE acs_prov_state (device_id INTEGER NOT NULL REFERENCES acs_devices (id) ON DELETE CASCADE, rule_id INTEGER NOT NULL REFERENCES acs_prov_rules (id) ON DELETE CASCADE, rule_hash VARCHAR(40) NOT NULL, status VARCHAR(12) NOT NULL, attempts INTEGER NOT NULL DEFAULT 0, note VARCHAR(400), applied_at DATETIME, checked_at DATETIME, PRIMARY KEY (device_id, rule_id))",
            "CREATE TABLE acs_presets (id INTEGER PRIMARY KEY AUTOINCREMENT, builtin_key VARCHAR(32), name VARCHAR(120) NOT NULL, enabled INTEGER NOT NULL DEFAULT 0, mode VARCHAR(8) NOT NULL, def TEXT NOT NULL, last_event_id INTEGER NOT NULL DEFAULT 0, matched INTEGER NOT NULL DEFAULT 0, executed INTEGER NOT NULL DEFAULT 0, last_run_at DATETIME, updated_at DATETIME NOT NULL, updated_by VARCHAR(100))",
        ],
    ),
    (
        4,
        &[
            "CREATE TABLE acs_workflows (id INTEGER PRIMARY KEY AUTOINCREMENT, device_id INTEGER NOT NULL REFERENCES acs_devices (id) ON DELETE CASCADE, kind VARCHAR(32) NOT NULL, args TEXT NOT NULL, secret TEXT, memo TEXT NOT NULL, status VARCHAR(12) NOT NULL, note VARCHAR(400), steps INTEGER NOT NULL DEFAULT 0, last_task_id INTEGER, created_at DATETIME NOT NULL, updated_at DATETIME NOT NULL, finished_at DATETIME, created_by VARCHAR(100))",
            "CREATE INDEX ix_acs_workflows_status ON acs_workflows (status, updated_at)",
        ],
    ),
    (
        5,
        &[
            "CREATE TABLE acs_firmware (id INTEGER PRIMARY KEY AUTOINCREMENT, name VARCHAR(120) NOT NULL, model VARCHAR(64) NOT NULL, version VARCHAR(64) NOT NULL, filename VARCHAR(128) NOT NULL, size INTEGER NOT NULL, sha256 VARCHAR(64) NOT NULL, token VARCHAR(80) NOT NULL UNIQUE, created_at DATETIME NOT NULL, created_by VARCHAR(100))",
            "CREATE TABLE acs_bulk_jobs (id INTEGER PRIMARY KEY AUTOINCREMENT, action VARCHAR(16) NOT NULL, label VARCHAR(200) NOT NULL, total INTEGER NOT NULL, cancelled INTEGER NOT NULL DEFAULT 0, created_at DATETIME NOT NULL, created_by VARCHAR(100))",
            "CREATE TABLE acs_bulk_items (job_id INTEGER NOT NULL REFERENCES acs_bulk_jobs (id) ON DELETE CASCADE, device_id INTEGER NOT NULL REFERENCES acs_devices (id) ON DELETE CASCADE, task_id INTEGER, command_key VARCHAR(32) NOT NULL, note VARCHAR(300), PRIMARY KEY (job_id, device_id))",
        ],
    ),
    (
        6,
        &[
            "CREATE TABLE acs_removed_devices (device_key VARCHAR(200) PRIMARY KEY, device_id INTEGER NOT NULL, removed_at DATETIME NOT NULL)",
        ],
    ),
];
const POSTGRES_MIGRATIONS: Migrations = &[
    (
        2,
        &[
            "CREATE TABLE acs_users (id SERIAL PRIMARY KEY, username VARCHAR(64) NOT NULL UNIQUE, \
         password_hash VARCHAR(255) NOT NULL, role VARCHAR(16) NOT NULL, active INTEGER NOT NULL DEFAULT 1, \
         created_at TIMESTAMP NOT NULL, last_login_at TIMESTAMP)",
            "CREATE TABLE acs_sessions (id SERIAL PRIMARY KEY, \
         user_id INTEGER NOT NULL REFERENCES acs_users (id) ON DELETE CASCADE, token_hash VARCHAR(64) NOT NULL UNIQUE, \
         created_at TIMESTAMP NOT NULL, expires_at TIMESTAMP NOT NULL, ip VARCHAR(64))",
            "CREATE INDEX ix_acs_sessions_user ON acs_sessions (user_id)",
        ],
    ),
    (
        3,
        &[
            "CREATE TABLE acs_settings (key VARCHAR(64) PRIMARY KEY, value TEXT NOT NULL)",
            "CREATE TABLE acs_device_tags (device_id INTEGER NOT NULL REFERENCES acs_devices (id) ON DELETE CASCADE, tag VARCHAR(32) NOT NULL, PRIMARY KEY (device_id, tag))",
            "CREATE TABLE acs_prov_rules (id SERIAL PRIMARY KEY, builtin_key VARCHAR(32), name VARCHAR(120) NOT NULL, enabled INTEGER NOT NULL DEFAULT 0, mode VARCHAR(8) NOT NULL, def TEXT NOT NULL, updated_at TIMESTAMP NOT NULL, updated_by VARCHAR(100))",
            "CREATE TABLE acs_prov_state (device_id INTEGER NOT NULL REFERENCES acs_devices (id) ON DELETE CASCADE, rule_id INTEGER NOT NULL REFERENCES acs_prov_rules (id) ON DELETE CASCADE, rule_hash VARCHAR(40) NOT NULL, status VARCHAR(12) NOT NULL, attempts INTEGER NOT NULL DEFAULT 0, note VARCHAR(400), applied_at TIMESTAMP, checked_at TIMESTAMP, PRIMARY KEY (device_id, rule_id))",
            "CREATE TABLE acs_presets (id SERIAL PRIMARY KEY, builtin_key VARCHAR(32), name VARCHAR(120) NOT NULL, enabled INTEGER NOT NULL DEFAULT 0, mode VARCHAR(8) NOT NULL, def TEXT NOT NULL, last_event_id INTEGER NOT NULL DEFAULT 0, matched INTEGER NOT NULL DEFAULT 0, executed INTEGER NOT NULL DEFAULT 0, last_run_at TIMESTAMP, updated_at TIMESTAMP NOT NULL, updated_by VARCHAR(100))",
        ],
    ),
    (
        4,
        &[
            "CREATE TABLE acs_workflows (id SERIAL PRIMARY KEY, device_id INTEGER NOT NULL REFERENCES acs_devices (id) ON DELETE CASCADE, kind VARCHAR(32) NOT NULL, args TEXT NOT NULL, secret TEXT, memo TEXT NOT NULL, status VARCHAR(12) NOT NULL, note VARCHAR(400), steps INTEGER NOT NULL DEFAULT 0, last_task_id INTEGER, created_at TIMESTAMP NOT NULL, updated_at TIMESTAMP NOT NULL, finished_at TIMESTAMP, created_by VARCHAR(100))",
            "CREATE INDEX ix_acs_workflows_status ON acs_workflows (status, updated_at)",
        ],
    ),
    (
        5,
        &[
            "CREATE TABLE acs_firmware (id SERIAL PRIMARY KEY, name VARCHAR(120) NOT NULL, model VARCHAR(64) NOT NULL, version VARCHAR(64) NOT NULL, filename VARCHAR(128) NOT NULL, size BIGINT NOT NULL, sha256 VARCHAR(64) NOT NULL, token VARCHAR(80) NOT NULL UNIQUE, created_at TIMESTAMP NOT NULL, created_by VARCHAR(100))",
            "CREATE TABLE acs_bulk_jobs (id SERIAL PRIMARY KEY, action VARCHAR(16) NOT NULL, label VARCHAR(200) NOT NULL, total INTEGER NOT NULL, cancelled INTEGER NOT NULL DEFAULT 0, created_at TIMESTAMP NOT NULL, created_by VARCHAR(100))",
            "CREATE TABLE acs_bulk_items (job_id INTEGER NOT NULL REFERENCES acs_bulk_jobs (id) ON DELETE CASCADE, device_id INTEGER NOT NULL REFERENCES acs_devices (id) ON DELETE CASCADE, task_id INTEGER, command_key VARCHAR(32) NOT NULL, note VARCHAR(300), PRIMARY KEY (job_id, device_id))",
        ],
    ),
    (
        6,
        &[
            "CREATE TABLE acs_removed_devices (device_key VARCHAR(200) PRIMARY KEY, device_id INTEGER NOT NULL, removed_at TIMESTAMP NOT NULL)",
        ],
    ),
];

/// Pecah berkas DDL menjadi pernyataan (tanpa komentar `--`).
fn statements(ddl: &str) -> Vec<String> {
    ddl.split(';')
        .map(|chunk| {
            chunk
                .lines()
                .filter(|l| !l.trim_start().starts_with("--"))
                .collect::<Vec<_>>()
                .join("\n")
                .trim()
                .to_string()
        })
        .filter(|s| !s.is_empty())
        .collect()
}

/// Buat tabel bila belum ada dan jalankan migrasi yang tertinggal. Aman dipanggil berulang.
pub async fn ensure(pool: &AnyPool, d: Dialect) -> Result<(), String> {
    if db::check_schema(pool).await.is_err() {
        let ddl = match d {
            Dialect::Sqlite => SQLITE_DDL,
            Dialect::Postgres => POSTGRES_DDL,
        };
        let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
        for s in statements(ddl) {
            sqlx::query(sqlx::AssertSqlSafe(s))
                .execute(&mut *tx)
                .await
                .map_err(|e| format!("DDL gagal: {e}"))?;
        }
        tx.commit().await.map_err(|e| e.to_string())?;
        tracing::info!("skema database dibuat (mode mandiri)");
    }
    sqlx::query("CREATE TABLE IF NOT EXISTS acs_schema_meta (key VARCHAR(64) PRIMARY KEY, value VARCHAR(64) NOT NULL)")
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
    let current = current_version(pool).await?;
    let mut v = current.unwrap_or(1);
    let migrations = match d {
        Dialect::Sqlite => SQLITE_MIGRATIONS,
        Dialect::Postgres => POSTGRES_MIGRATIONS,
    };
    for (ver, stmts) in migrations {
        if *ver > v {
            let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
            for s in *stmts {
                sqlx::query(sqlx::AssertSqlSafe((*s).to_string()))
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| format!("migrasi {ver} gagal: {e}"))?;
            }
            tx.commit().await.map_err(|e| e.to_string())?;
            v = *ver;
            tracing::info!(version = v, "migrasi skema diterapkan");
        }
    }
    set_version(pool, d, v.max(SCHEMA_VERSION)).await
}

async fn current_version(pool: &AnyPool) -> Result<Option<i64>, String> {
    use sqlx::Row;
    let row = sqlx::query("SELECT value FROM acs_schema_meta WHERE key = 'schema_version'")
        .fetch_optional(pool)
        .await
        .map_err(|e| e.to_string())?;
    Ok(row.and_then(|r| r.try_get::<String, _>("value").ok()?.parse().ok()))
}

async fn set_version(pool: &AnyPool, d: Dialect, v: i64) -> Result<(), String> {
    let sql = match d {
        Dialect::Sqlite => {
            "INSERT OR REPLACE INTO acs_schema_meta (key, value) VALUES ('schema_version', ?1)"
        }
        Dialect::Postgres => {
            "INSERT INTO acs_schema_meta (key, value) VALUES ('schema_version', $1) ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value"
        }
    };
    sqlx::query(sql)
        .bind(v.to_string())
        .execute(pool)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ddl_is_split_without_comments() {
        let s = statements(SQLITE_DDL);
        assert!(s.iter().any(|x| x.starts_with("CREATE TABLE acs_devices")));
        assert!(s.iter().all(|x| !x.starts_with("--") && !x.is_empty()));
        assert!(s.len() >= 6);
    }
}
