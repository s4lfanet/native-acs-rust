//! Daftar login CWMP yang ditolak, supaya modem yang salah akun terlihat di web.
//!
//! Hanya di memori, ukurannya dibatasi, dan kosong lagi setelah restart. Kata sandi
//! tidak pernah disimpan. Kunci = (IP, nama pengguna) agar beberapa modem di balik
//! NAT yang sama tidak saling menimpa.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::http::{HeaderMap, header};
use base64::Engine as _;
use serde::Serialize;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Rejected {
    pub ip: String,
    /// `None` = modem tidak mengirim kredensial.
    pub username: Option<String>,
    pub first_seen: u64,
    pub last_seen: u64,
    pub attempts: u64,
}

type Key = (IpAddr, Option<String>);

pub struct RejectedList {
    max: usize,
    map: Mutex<HashMap<Key, Rejected>>,
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Nama pengguna dari header Basic. Nilai tanpa `:` diabaikan karena bisa jadi itu sandinya.
pub fn basic_username(headers: &HeaderMap) -> Option<String> {
    let v = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let raw = base64::engine::general_purpose::STANDARD
        .decode(v.strip_prefix("Basic ")?.trim())
        .ok()?;
    let (user, _) = std::str::from_utf8(&raw).ok()?.split_once(':')?;
    Some(user.chars().filter(|c| !c.is_control()).take(64).collect())
}

impl RejectedList {
    pub fn new(max: usize) -> Self {
        Self {
            max: max.max(1),
            map: Mutex::new(HashMap::new()),
        }
    }

    /// `true` bila ini entri baru (dipakai untuk menulis log sekali saja).
    pub fn record(&self, ip: IpAddr, username: Option<String>) -> bool {
        let now = unix_now();
        let mut map = self.map.lock().unwrap_or_else(|e| e.into_inner());
        let key = (ip, username.clone());
        if let Some(r) = map.get_mut(&key) {
            r.last_seen = now;
            r.attempts += 1;
            return false;
        }
        if map.len() >= self.max
            && let Some(old) = map
                .iter()
                .min_by_key(|(_, r)| r.last_seen)
                .map(|(k, _)| k.clone())
        {
            map.remove(&old);
        }
        map.insert(
            key,
            Rejected {
                ip: ip.to_string(),
                username,
                first_seen: now,
                last_seen: now,
                attempts: 1,
            },
        );
        true
    }

    /// Login berhasil: hapus tantangan awal (tanpa kredensial) dan kegagalan akun yang sama.
    pub fn accepted(&self, ip: IpAddr, username: &str) {
        let mut map = self.map.lock().unwrap_or_else(|e| e.into_inner());
        if map.is_empty() {
            return;
        }
        map.remove(&(ip, None));
        map.remove(&(ip, Some(username.to_string())));
    }

    pub fn clear(&self) {
        self.map.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    /// Terbaru lebih dulu.
    pub fn list(&self) -> Vec<Rejected> {
        let map = self.map.lock().unwrap_or_else(|e| e.into_inner());
        let mut v: Vec<_> = map.values().cloned().collect();
        v.sort_by(|a, b| b.last_seen.cmp(&a.last_seen).then_with(|| a.ip.cmp(&b.ip)));
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_and_username_never_contains_password() {
        let l = RejectedList::new(2);
        for i in 1..=3u8 {
            l.record(IpAddr::from([10, 0, 0, i]), None);
        }
        assert_eq!(l.list().len(), 2);

        let mut h = HeaderMap::new();
        let enc = |s: &str| {
            format!(
                "Basic {}",
                base64::engine::general_purpose::STANDARD.encode(s)
            )
            .parse()
            .unwrap()
        };
        h.insert(header::AUTHORIZATION, enc(&["user", "x", "y"].join(":")));
        assert_eq!(basic_username(&h).as_deref(), Some("user"));
        h.insert(header::AUTHORIZATION, enc("tanpa-titik-dua"));
        assert_eq!(basic_username(&h), None);
    }
}
