//! Pembatas untuk endpoint CWMP (Phase 13).
//!
//! - Inform per menit per modem (jendela tetap). Melindungi DB dari CPE yang Inform berulang
//!   (bug firmware). Sengaja bukan per IP: ratusan modem di balik satu NAT harus tetap
//!   diterima. 0 = mati.
//! - Blokir sementara IP yang gagal autentikasi berkali-kali (tebak kata sandi ACS).
//!
//! Data hanya di memori dan dibatasi ukurannya; bila penuh, entri yang sudah kedaluwarsa
//! dibuang dulu, lalu entri baru tidak dibatasi (gagal-terbuka) dan dihitung di metrik —
//! lebih baik daripada menolak semua modem karena tabel penuh.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_secs(60);
const FAIL_WINDOW: Duration = Duration::from_secs(600);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LimitConfig {
    pub informs_per_min: u32,
    pub auth_fail_max: u32,
    pub auth_block: Duration,
    pub max_entries: usize,
}

impl LimitConfig {
    /// Semua pembatasan mati (dipakai tes dan benchmark).
    pub fn off() -> Self {
        Self {
            informs_per_min: 0,
            auth_fail_max: 0,
            ..Self::default()
        }
    }
}

impl Default for LimitConfig {
    fn default() -> Self {
        Self {
            informs_per_min: 20,
            auth_fail_max: 10,
            auth_block: Duration::from_secs(600),
            max_entries: 200_000,
        }
    }
}

#[derive(Debug)]
struct Entry {
    fail_start: Instant,
    fails: u32,
    blocked_until: Option<Instant>,
}

impl Entry {
    fn new(now: Instant) -> Self {
        Self {
            fail_start: now,
            fails: 0,
            blocked_until: None,
        }
    }

    fn expired(&self, now: Instant) -> bool {
        now.duration_since(self.fail_start) >= FAIL_WINDOW
            && self.blocked_until.is_none_or(|b| now >= b)
    }
}

/// Hitungan Inform satu modem dalam jendela berjalan.
#[derive(Debug)]
struct Window {
    start: Instant,
    informs: u32,
    rejected: u32,
}

impl Window {
    fn expired(&self, now: Instant) -> bool {
        now.duration_since(self.start) >= WINDOW
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Allow,
    /// Ditolak; detik sampai boleh mencoba lagi.
    Limited(u64),
}

pub struct PeerLimiter {
    cfg: LimitConfig,
    map: Mutex<HashMap<IpAddr, Entry>>,
    informs: Mutex<HashMap<String, Window>>,
}

impl PeerLimiter {
    pub fn new(cfg: LimitConfig) -> Self {
        Self {
            cfg,
            map: Mutex::new(HashMap::new()),
            informs: Mutex::new(HashMap::new()),
        }
    }

    pub fn config(&self) -> &LimitConfig {
        &self.cfg
    }

    fn with_entry<R>(
        &self,
        ip: IpAddr,
        now: Instant,
        f: impl FnOnce(&mut Entry) -> R,
    ) -> Option<R> {
        let mut map = self.map.lock().unwrap_or_else(|e| e.into_inner());
        if !map.contains_key(&ip) && map.len() >= self.cfg.max_entries {
            map.retain(|_, e| !e.expired(now));
            if map.len() >= self.cfg.max_entries {
                return None;
            }
        }
        Some(f(map.entry(ip).or_insert_with(|| Entry::new(now))))
    }

    /// IP sedang diblokir karena terlalu sering gagal autentikasi?
    pub fn blocked(&self, ip: IpAddr, now: Instant) -> Verdict {
        let map = self.map.lock().unwrap_or_else(|e| e.into_inner());
        match map.get(&ip).and_then(|e| e.blocked_until) {
            Some(b) if now < b => Verdict::Limited(b.duration_since(now).as_secs().max(1)),
            _ => Verdict::Allow,
        }
    }

    /// Catat kegagalan autentikasi. `true` bila IP baru saja diblokir.
    pub fn auth_failed(&self, ip: IpAddr, now: Instant) -> bool {
        if self.cfg.auth_fail_max == 0 {
            return false;
        }
        let (max, block) = (self.cfg.auth_fail_max, self.cfg.auth_block);
        self.with_entry(ip, now, |e| {
            if now.duration_since(e.fail_start) >= FAIL_WINDOW {
                e.fail_start = now;
                e.fails = 0;
            }
            e.fails += 1;
            if e.fails >= max && e.blocked_until.is_none_or(|b| now >= b) {
                e.blocked_until = Some(now + block);
                e.fails = 0;
                e.fail_start = now;
                return true;
            }
            false
        })
        .unwrap_or(false)
    }

    pub fn auth_succeeded(&self, ip: IpAddr) {
        let mut map = self.map.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(e) = map.get_mut(&ip) {
            e.fails = 0;
        }
    }

    /// Lepas semua blokir dan hitungan gagal (akun CWMP baru saja diganti).
    pub fn reset_auth(&self) {
        let mut map = self.map.lock().unwrap_or_else(|e| e.into_inner());
        for e in map.values_mut() {
            e.fails = 0;
            e.blocked_until = None;
        }
    }

    /// Satu Inform (awal sesi) dari modem ini. `None` = tabel penuh (tidak dibatasi).
    pub fn inform(&self, device: &str, now: Instant) -> Option<Verdict> {
        let max = self.cfg.informs_per_min;
        if max == 0 {
            return Some(Verdict::Allow);
        }
        let mut map = self.informs.lock().unwrap_or_else(|e| e.into_inner());
        if !map.contains_key(device) && map.len() >= self.cfg.max_entries {
            map.retain(|_, w| !w.expired(now));
            if map.len() >= self.cfg.max_entries {
                return None;
            }
        }
        let w = map.entry(device.to_string()).or_insert(Window {
            start: now,
            informs: 0,
            rejected: 0,
        });
        if w.expired(now) {
            w.start = now;
            w.informs = 0;
            w.rejected = 0;
        }
        if w.informs >= max {
            w.rejected = w.rejected.saturating_add(1);
            let left = WINDOW.saturating_sub(now.duration_since(w.start));
            return Some(Verdict::Limited(left.as_secs().max(1)));
        }
        w.informs += 1;
        Some(Verdict::Allow)
    }

    /// `true` bila penolakan terakhir adalah yang pertama di jendela ini (cukup sekali di log).
    pub fn first_rejection(&self, device: &str) -> bool {
        let map = self.informs.lock().unwrap_or_else(|e| e.into_inner());
        map.get(device).is_some_and(|w| w.rejected == 1)
    }

    pub fn sweep(&self, now: Instant) {
        let mut map = self.map.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, e| !e.expired(now));
        drop(map);
        let mut informs = self.informs.lock().unwrap_or_else(|e| e.into_inner());
        informs.retain(|_, w| !w.expired(now));
    }

    pub fn len(&self) -> usize {
        self.map.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn blocked_count(&self, now: Instant) -> usize {
        let map = self.map.lock().unwrap_or_else(|e| e.into_inner());
        map.values()
            .filter(|e| e.blocked_until.is_some_and(|b| now < b))
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(n: u8) -> IpAddr {
        IpAddr::from([10, 0, 0, n])
    }

    #[test]
    fn informs_limited_per_device_and_reset() {
        let l = PeerLimiter::new(LimitConfig {
            informs_per_min: 3,
            ..Default::default()
        });
        let t = Instant::now();
        for _ in 0..3 {
            assert_eq!(l.inform("a", t), Some(Verdict::Allow));
        }
        assert!(matches!(
            l.inform("a", t + Duration::from_secs(10)),
            Some(Verdict::Limited(50))
        ));
        assert!(l.first_rejection("a"));
        l.inform("a", t + Duration::from_secs(11));
        assert!(!l.first_rejection("a"));
        assert_eq!(
            l.inform("b", t),
            Some(Verdict::Allow),
            "modem lain tidak terpengaruh"
        );
        assert_eq!(l.inform("a", t + WINDOW), Some(Verdict::Allow));
    }

    #[test]
    fn zero_disables() {
        let l = PeerLimiter::new(LimitConfig {
            informs_per_min: 0,
            auth_fail_max: 0,
            ..Default::default()
        });
        let t = Instant::now();
        for _ in 0..1000 {
            assert_eq!(l.inform("a", t), Some(Verdict::Allow));
            assert!(!l.auth_failed(ip(1), t));
        }
        assert!(l.is_empty());
    }

    #[test]
    fn auth_failures_block_then_expire() {
        let l = PeerLimiter::new(LimitConfig {
            auth_fail_max: 3,
            auth_block: Duration::from_secs(100),
            ..Default::default()
        });
        let t = Instant::now();
        assert!(!l.auth_failed(ip(1), t));
        assert!(!l.auth_failed(ip(1), t));
        assert!(l.auth_failed(ip(1), t));
        assert_eq!(
            l.blocked(ip(1), t + Duration::from_secs(40)),
            Verdict::Limited(60)
        );
        assert_eq!(l.blocked(ip(2), t), Verdict::Allow);
        assert_eq!(l.blocked_count(t), 1);
        assert_eq!(
            l.blocked(ip(1), t + Duration::from_secs(100)),
            Verdict::Allow
        );
    }

    #[test]
    fn success_resets_failures() {
        let l = PeerLimiter::new(LimitConfig {
            auth_fail_max: 2,
            ..Default::default()
        });
        let t = Instant::now();
        assert!(!l.auth_failed(ip(1), t));
        l.auth_succeeded(ip(1));
        assert!(!l.auth_failed(ip(1), t));
        assert_eq!(l.blocked(ip(1), t), Verdict::Allow);
    }

    #[test]
    fn full_table_fails_open_after_sweeping_expired() {
        let l = PeerLimiter::new(LimitConfig {
            informs_per_min: 1,
            max_entries: 2,
            ..Default::default()
        });
        let t = Instant::now();
        l.inform("a", t);
        l.inform("b", t);
        assert_eq!(l.inform("c", t), None);
        // Setelah entri lama kedaluwarsa, modem baru dapat tempat.
        assert_eq!(l.inform("c", t + WINDOW), Some(Verdict::Allow));
    }
}
