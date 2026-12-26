//! Akun web (mode mandiri): peran, sesi, dan pembatasan percobaan login.
//!
//! * Token admin `ACS_INTERNAL_TOKEN` tetap ada sebagai akses mesin (NMS) dan berperan **admin**.
//! * Akun: `admin` (semua), `operator` (aksi operasional), `viewer` (hanya baca).
//! * Kata sandi di-hash Argon2id; sesi berupa token acak 256-bit yang hanya disimpan sebagai SHA-256.
//! * 5 login gagal berturut-turut (per IP + nama pengguna) mengunci 15 menit.
//! * Mengubah peran/status/kata sandi akun mencabut semua sesi akun itu.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use argon2::Argon2;
use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{AnyPool, Row};

use crate::persist::Dialect;

/// Sesi berakhir setelah selama ini tidak dipakai; pemakaian memperpanjangnya.
pub const SESSION_SECS: u64 = 7 * 24 * 3600;
/// Perpanjangan ditulis paling sering sekali per selang ini, bukan setiap permintaan.
const RENEW_SECS: u64 = 3600;
pub const MAX_FAILS: u32 = 5;
pub const LOCK_SECS: u64 = 15 * 60;
const MAX_TRACKED: usize = 10_000;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Role {
    Viewer,
    Operator,
    Admin,
}

impl Role {
    pub fn parse(s: &str) -> Option<Role> {
        match s {
            "viewer" => Some(Role::Viewer),
            "operator" => Some(Role::Operator),
            "admin" => Some(Role::Admin),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Viewer => "viewer",
            Role::Operator => "operator",
            Role::Admin => "admin",
        }
    }
}

/// Pemanggil yang sudah terautentikasi. `user_id = None` untuk token mesin.
#[derive(Clone, Debug)]
pub struct Principal {
    pub username: String,
    pub role: Role,
    pub user_id: Option<i64>,
}

#[derive(Debug, PartialEq)]
pub enum AuthError {
    /// Nama pengguna/kata sandi salah.
    Invalid,
    /// Terkunci; detik tersisa.
    Locked(u64),
    /// Input tidak valid (pesan untuk pengguna).
    Bad(String),
    Conflict(String),
    NotFound,
    Db(String),
}

impl From<sqlx::Error> for AuthError {
    fn from(e: sqlx::Error) -> Self {
        if let sqlx::Error::Database(d) = &e
            && d.is_unique_violation()
        {
            return AuthError::Conflict("nama pengguna sudah dipakai".into());
        }
        AuthError::Db(e.to_string())
    }
}

// ---------------------------------------------------------------- kata sandi

pub fn validate_username(u: &str) -> Result<(), AuthError> {
    let ok = (3..=64).contains(&u.len())
        && u.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    if ok {
        Ok(())
    } else {
        Err(AuthError::Bad(
            "nama pengguna 3–64 karakter: huruf, angka, titik, garis bawah, minus".into(),
        ))
    }
}

pub fn validate_password(p: &str) -> Result<(), AuthError> {
    if (10..=128).contains(&p.chars().count()) {
        Ok(())
    } else {
        Err(AuthError::Bad("kata sandi 10–128 karakter".into()))
    }
}

pub fn hash_password(pw: &str) -> Result<String, AuthError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(pw.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AuthError::Db(format!("hash gagal: {e}")))
}

pub fn verify_password(hash: &str, pw: &str) -> bool {
    PasswordHash::new(hash)
        .map(|h| Argon2::default().verify_password(pw.as_bytes(), &h).is_ok())
        .unwrap_or(false)
}

fn token_hash(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}

pub(crate) fn random_secret() -> String {
    new_token()
}

fn new_token() -> String {
    let mut b = [0u8; 32];
    rand::fill(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

// ---------------------------------------------------------------- pembatas login

struct Fail {
    count: u32,
    locked_until: Option<Instant>,
    last: Instant,
}

fn limiter() -> &'static Mutex<HashMap<String, Fail>> {
    static L: OnceLock<Mutex<HashMap<String, Fail>>> = OnceLock::new();
    L.get_or_init(|| Mutex::new(HashMap::new()))
}

fn lock_key(ip: &str, user: &str) -> String {
    format!("{ip}|{}", user.to_lowercase())
}

/// Detik terkunci tersisa (0 = boleh mencoba).
pub fn locked_for(ip: &str, user: &str) -> u64 {
    let m = limiter().lock().unwrap_or_else(|e| e.into_inner());
    m.get(&lock_key(ip, user))
        .and_then(|f| f.locked_until)
        .map(|t| t.saturating_duration_since(Instant::now()).as_secs() + 1)
        .filter(|_| {
            m.get(&lock_key(ip, user))
                .and_then(|f| f.locked_until)
                .is_some_and(|t| t > Instant::now())
        })
        .unwrap_or(0)
}

fn record_failure(ip: &str, user: &str) -> bool {
    let mut m = limiter().lock().unwrap_or_else(|e| e.into_inner());
    if m.len() >= MAX_TRACKED {
        let now = Instant::now();
        m.retain(|_, f| {
            f.locked_until.is_some_and(|t| t > now)
                || now.duration_since(f.last) < Duration::from_secs(LOCK_SECS)
        });
    }
    let f = m.entry(lock_key(ip, user)).or_insert(Fail {
        count: 0,
        locked_until: None,
        last: Instant::now(),
    });
    if f.locked_until.is_some_and(|t| t <= Instant::now()) {
        f.count = 0;
        f.locked_until = None;
    }
    f.count += 1;
    f.last = Instant::now();
    if f.count >= MAX_FAILS {
        f.locked_until = Some(Instant::now() + Duration::from_secs(LOCK_SECS));
        return true;
    }
    false
}

fn clear_failures(ip: &str, user: &str) {
    limiter()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&lock_key(ip, user));
}

// ---------------------------------------------------------------- akun & sesi

/// Akun awal pada instalasi tanpa akun apa pun. Web menampilkan peringatan sampai sandinya diganti.
pub const DEFAULT_USERNAME: &str = "admin";
pub const DEFAULT_PASSWORD: &str = "admin12345";

/// Buat akun bawaan bila belum ada akun sama sekali. `true` = baru dibuat.
pub async fn ensure_default_admin(pool: &AnyPool, d: Dialect) -> Result<bool, AuthError> {
    let any = sqlx::query("SELECT id FROM acs_users LIMIT 1")
        .fetch_optional(pool)
        .await?;
    if any.is_some() {
        return Ok(false);
    }
    create_user(pool, d, DEFAULT_USERNAME, DEFAULT_PASSWORD, Role::Admin).await?;
    Ok(true)
}

/// Pemulihan lupa sandi (dijalankan di server): akun `admin` aktif lagi dengan sandi bawaan.
pub async fn reset_default_admin(pool: &AnyPool, d: Dialect) -> Result<(), AuthError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(
        d.sql("SELECT id FROM acs_users WHERE username = $1"),
    ))
    .bind(DEFAULT_USERNAME.to_string())
    .fetch_optional(pool)
    .await?;
    match row {
        Some(r) => {
            let patch = UserPatch {
                role: Some(Role::Admin),
                active: Some(true),
                password: Some(DEFAULT_PASSWORD.into()),
            };
            update_user(pool, d, gi(&r, "id"), patch).await
        }
        None => create_user(pool, d, DEFAULT_USERNAME, DEFAULT_PASSWORD, Role::Admin)
            .await
            .map(|_| ()),
    }
}

async fn password_matches(
    pool: &AnyPool,
    d: Dialect,
    user_id: i64,
    password: &str,
) -> Result<bool, AuthError> {
    let r = sqlx::query(sqlx::AssertSqlSafe(
        d.sql("SELECT password_hash FROM acs_users WHERE id = $1"),
    ))
    .bind(user_id)
    .fetch_optional(pool)
    .await?
    .ok_or(AuthError::NotFound)?;
    let (hash, pw) = (
        gs(&r, "password_hash").unwrap_or_default(),
        password.to_string(),
    );
    tokio::task::spawn_blocking(move || verify_password(&hash, &pw))
        .await
        .map_err(|e| AuthError::Db(e.to_string()))
}

/// Konfirmasi ulang sandi pengguna yang sedang login sebelum menampilkan rahasia. Percobaan salah dikunci
/// terpisah dari login, sehingga salah ketik di sini tidak mengunci halaman masuk.
pub async fn confirm_password(
    pool: &AnyPool,
    d: Dialect,
    user_id: i64,
    username: &str,
    password: &str,
) -> Result<(), AuthError> {
    const KEY: &str = "konfirmasi";
    let left = locked_for(KEY, username);
    if left > 0 {
        return Err(AuthError::Locked(left));
    }
    if !password_matches(pool, d, user_id, password).await? {
        record_failure(KEY, username);
        return Err(AuthError::Invalid);
    }
    clear_failures(KEY, username);
    Ok(())
}

/// Ada akun mana pun yang masih memakai sandi bawaan. Gagal membaca dianggap ada.
pub async fn any_default_password(pool: &AnyPool, d: Dialect) -> bool {
    let Ok(rows) = sqlx::query("SELECT id FROM acs_users")
        .fetch_all(pool)
        .await
    else {
        return true;
    };
    for row in rows {
        let Ok(id) = sqlx::Row::try_get::<i64, _>(&row, 0) else {
            return true;
        };
        if uses_default_password(pool, d, id).await {
            return true;
        }
    }
    false
}

pub async fn uses_default_password(pool: &AnyPool, d: Dialect, user_id: i64) -> bool {
    password_matches(pool, d, user_id, DEFAULT_PASSWORD)
        .await
        .unwrap_or(false)
}

fn gi(r: &sqlx::any::AnyRow, c: &str) -> i64 {
    r.try_get::<i64, _>(c)
        .or_else(|_| r.try_get::<i32, _>(c).map(i64::from))
        .unwrap_or(0)
}
fn gs(r: &sqlx::any::AnyRow, c: &str) -> Option<String> {
    r.try_get::<Option<String>, _>(c).ok().flatten()
}

pub async fn create_user(
    pool: &AnyPool,
    d: Dialect,
    username: &str,
    password: &str,
    role: Role,
) -> Result<i64, AuthError> {
    validate_username(username)?;
    validate_password(password)?;
    let pw = password.to_string();
    let hash = tokio::task::spawn_blocking(move || hash_password(&pw))
        .await
        .map_err(|e| AuthError::Db(e.to_string()))??;
    let sql = d.sql("INSERT INTO acs_users (username, password_hash, role, active, created_at) VALUES ($1, $2, $3, 1, {now}) RETURNING id");
    let r = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(username.to_string())
        .bind(hash)
        .bind(role.as_str().to_string())
        .fetch_one(pool)
        .await?;
    Ok(gi(&r, "id"))
}

pub struct Session {
    pub token: String,
    pub username: String,
    pub role: Role,
    pub expires_in: u64,
}

/// Login. Kesalahan nama pengguna dan kata sandi tidak dibedakan (dan waktunya disamakan).
pub async fn login(
    pool: &AnyPool,
    d: Dialect,
    username: &str,
    password: &str,
    ip: &str,
) -> Result<Session, AuthError> {
    let left = locked_for(ip, username);
    if left > 0 {
        return Err(AuthError::Locked(left));
    }
    let sql = d.sql("SELECT id, password_hash, role, active FROM acs_users WHERE username = $1");
    let row = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(username.to_string())
        .fetch_optional(pool)
        .await?;
    // Selalu jalankan satu verifikasi Argon2 agar waktu respons tidak membocorkan keberadaan akun.
    let (hash, found) = match &row {
        Some(r) => (gs(r, "password_hash").unwrap_or_default(), true),
        None => (dummy_hash().to_string(), false),
    };
    let pw = password.to_string();
    let ok = tokio::task::spawn_blocking(move || verify_password(&hash, &pw))
        .await
        .map_err(|e| AuthError::Db(e.to_string()))?;
    let row = match (ok && found, row) {
        (true, Some(r)) if gi(&r, "active") == 1 => r,
        _ => {
            if record_failure(ip, username) {
                tracing::warn!(
                    user = username,
                    ip,
                    "login dikunci setelah terlalu banyak percobaan gagal"
                );
            } else {
                tracing::warn!(user = username, ip, "login gagal");
            }
            return Err(AuthError::Invalid);
        }
    };
    clear_failures(ip, username);
    let role = Role::parse(&gs(&row, "role").unwrap_or_default()).unwrap_or(Role::Viewer);
    let uid = gi(&row, "id");
    let token = new_token();
    let _ = sqlx::query(sqlx::AssertSqlSafe(
        d.sql("DELETE FROM acs_sessions WHERE expires_at < {now}"),
    ))
    .execute(pool)
    .await;
    let ins = d.sql(&format!(
        "INSERT INTO acs_sessions (user_id, token_hash, created_at, expires_at, ip) VALUES ($1, $2, {{now}}, {}, $3)",
        d.in_secs(SESSION_SECS)
    ));
    sqlx::query(sqlx::AssertSqlSafe(ins))
        .bind(uid)
        .bind(token_hash(&token))
        .bind(ip.to_string())
        .execute(pool)
        .await?;
    let _ = sqlx::query(sqlx::AssertSqlSafe(
        d.sql("UPDATE acs_users SET last_login_at = {now} WHERE id = $1"),
    ))
    .bind(uid)
    .execute(pool)
    .await;
    tracing::info!(user = username, ip, "login berhasil");
    Ok(Session {
        token,
        username: username.to_string(),
        role,
        expires_in: SESSION_SECS,
    })
}

fn dummy_hash() -> &'static str {
    static H: OnceLock<String> = OnceLock::new();
    H.get_or_init(|| {
        hash_password(&["tidak", "dipakai", "untuk", "login"].join("-")).unwrap_or_default()
    })
}

/// Pemilik token sesi yang masih berlaku dan aktif. `Err` = database bermasalah, bukan token salah.
pub async fn principal_for(
    pool: &AnyPool,
    d: Dialect,
    token: &str,
) -> Result<Option<Principal>, AuthError> {
    let sql = d.sql(&format!(
        "SELECT u.id, u.username, u.role, CASE WHEN s.expires_at < {} THEN 1 ELSE 0 END AS renew \
         FROM acs_sessions s JOIN acs_users u ON u.id = s.user_id \
         WHERE s.token_hash = $1 AND s.expires_at > {{now}} AND u.active = 1",
        d.in_secs(SESSION_SECS - RENEW_SECS)
    ));
    let r = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(token_hash(token))
        .fetch_optional(pool)
        .await?;
    let Some(r) = r else { return Ok(None) };
    if gi(&r, "renew") == 1 {
        let sql = d.sql(&format!(
            "UPDATE acs_sessions SET expires_at = {} WHERE token_hash = $1",
            d.in_secs(SESSION_SECS)
        ));
        let renewed = sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(token_hash(token))
            .execute(pool)
            .await;
        if let Err(e) = renewed {
            tracing::warn!(error = %e, "sesi web belum diperpanjang; dicoba lagi nanti");
        }
    }
    let role = gs(&r, "role").and_then(|v| Role::parse(&v));
    Ok(gs(&r, "username")
        .zip(role)
        .map(|(username, role)| Principal {
            username,
            role,
            user_id: Some(gi(&r, "id")),
        }))
}

pub async fn logout(pool: &AnyPool, d: Dialect, token: &str) {
    let _ = sqlx::query(sqlx::AssertSqlSafe(
        d.sql("DELETE FROM acs_sessions WHERE token_hash = $1"),
    ))
    .bind(token_hash(token))
    .execute(pool)
    .await;
}

pub async fn revoke_sessions(pool: &AnyPool, d: Dialect, user_id: i64) -> Result<(), AuthError> {
    sqlx::query(sqlx::AssertSqlSafe(
        d.sql("DELETE FROM acs_sessions WHERE user_id = $1"),
    ))
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn list_users(pool: &AnyPool, d: Dialect) -> Result<Value, AuthError> {
    let sql = format!(
        "SELECT id, username, role, active, {} AS created, {} AS last_login FROM acs_users ORDER BY username",
        d.ts("created_at"),
        d.ts("last_login_at")
    );
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
        .fetch_all(pool)
        .await?;
    Ok(json!({ "users": rows.iter().map(|r| json!({
        "id": gi(r, "id"), "username": gs(r, "username"), "role": gs(r, "role"),
        "active": gi(r, "active") == 1, "created_at": gs(r, "created"), "last_login_at": gs(r, "last_login"),
    })).collect::<Vec<_>>() }))
}

#[derive(Default)]
pub struct UserPatch {
    pub role: Option<Role>,
    pub active: Option<bool>,
    pub password: Option<String>,
}

pub async fn update_user(
    pool: &AnyPool,
    d: Dialect,
    id: i64,
    p: UserPatch,
) -> Result<(), AuthError> {
    let exists = sqlx::query(sqlx::AssertSqlSafe(
        d.sql("SELECT id FROM acs_users WHERE id = $1"),
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    if exists.is_none() {
        return Err(AuthError::NotFound);
    }
    if let Some(role) = p.role {
        sqlx::query(sqlx::AssertSqlSafe(
            d.sql("UPDATE acs_users SET role = $1 WHERE id = $2"),
        ))
        .bind(role.as_str().to_string())
        .bind(id)
        .execute(pool)
        .await?;
    }
    if let Some(a) = p.active {
        sqlx::query(sqlx::AssertSqlSafe(
            d.sql("UPDATE acs_users SET active = $1 WHERE id = $2"),
        ))
        .bind(i64::from(a))
        .bind(id)
        .execute(pool)
        .await?;
    }
    if let Some(pw) = p.password {
        validate_password(&pw)?;
        let hash = tokio::task::spawn_blocking(move || hash_password(&pw))
            .await
            .map_err(|e| AuthError::Db(e.to_string()))??;
        sqlx::query(sqlx::AssertSqlSafe(
            d.sql("UPDATE acs_users SET password_hash = $1 WHERE id = $2"),
        ))
        .bind(hash)
        .bind(id)
        .execute(pool)
        .await?;
    }
    revoke_sessions(pool, d, id).await
}

pub async fn delete_user(pool: &AnyPool, d: Dialect, id: i64) -> Result<(), AuthError> {
    revoke_sessions(pool, d, id).await?;
    let n = sqlx::query(sqlx::AssertSqlSafe(
        d.sql("DELETE FROM acs_users WHERE id = $1"),
    ))
    .bind(id)
    .execute(pool)
    .await?
    .rows_affected();
    if n == 0 {
        Err(AuthError::NotFound)
    } else {
        Ok(())
    }
}

/// Ganti kata sandi sendiri (harus tahu yang lama). Sesi lain ikut dicabut.
pub async fn change_own_password(
    pool: &AnyPool,
    d: Dialect,
    user_id: i64,
    old: &str,
    new: &str,
) -> Result<(), AuthError> {
    validate_password(new)?;
    if new == DEFAULT_PASSWORD {
        return Err(AuthError::Bad(
            "kata sandi baru tidak boleh sama dengan sandi bawaan".into(),
        ));
    }
    if !password_matches(pool, d, user_id, old).await? {
        return Err(AuthError::Invalid);
    }
    update_user(
        pool,
        d,
        user_id,
        UserPatch {
            password: Some(new.to_string()),
            ..Default::default()
        },
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_hash_roundtrip() {
        let pw = ["kata", "sandi", "panjang"].join("-");
        let h = hash_password(&pw).unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert!(verify_password(&h, &pw));
        assert!(!verify_password(&h, "salah"));
        assert!(!verify_password("bukan-hash", "x"));
    }

    #[test]
    fn validation() {
        assert!(validate_username("budi.santoso").is_ok());
        assert!(validate_username("ab").is_err());
        assert!(validate_username("a b c").is_err());
        assert!(validate_password("pendek").is_err());
        assert!(validate_password(&["sepuluh", "kar"].join("-")).is_ok());
        assert_eq!(Role::parse("operator"), Some(Role::Operator));
        assert!(Role::Admin > Role::Operator && Role::Operator > Role::Viewer);
        assert_eq!(Role::parse("root"), None);
    }

    #[test]
    fn lockout_after_five_failures() {
        let (ip, u) = ("203.0.113.9", "uji-kunci-unit");
        assert_eq!(locked_for(ip, u), 0);
        for _ in 0..MAX_FAILS - 1 {
            assert!(!record_failure(ip, u));
        }
        assert!(record_failure(ip, u));
        assert!(locked_for(ip, u) > 0);
        assert_eq!(locked_for("203.0.113.10", u), 0); // IP lain tidak ikut terkunci
        clear_failures(ip, u);
        assert_eq!(locked_for(ip, u), 0);
    }
}
