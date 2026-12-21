//! Skema database milik ACS sendiri (mode mandiri, `ACS_AUTO_SCHEMA=1`).
//!
//! Mode terpadu dengan NMS tidak memakai ini: tabel dibuat NMS. Di mode mandiri DDL tertanam
//! di biner dibuat saat start bila tabel belum ada, lalu versi skema dicatat di `acs_schema_meta`.
//! Perubahan skema berikutnya = tambah entri di `MIGRATIONS` (urut, tidak boleh diubah setelah rilis).

use sqlx::AnyPool;

use crate::db;
use crate::persist::Dialect;

/// Versi skema yang dibuat biner ini (DDL dasar = versi 1; versi 2 = akun & sesi web).
pub const SCHEMA_VERSION: i64 = 2;

const SQLITE_DDL: &str = include_str!("../schema/sqlite.sql");
const POSTGRES_DDL: &str = include_str!("../schema/postgres.sql");

type Migrations = &'static [(i64, &'static [&'static str])];

/// Migrasi setelah versi dasar: `(versi, [pernyataan SQL])`. Per dialek; tidak boleh diubah setelah rilis.
const SQLITE_MIGRATIONS: Migrations = &[(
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
)];
const POSTGRES_MIGRATIONS: Migrations = &[(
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
)];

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
