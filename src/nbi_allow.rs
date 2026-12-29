//! Daftar IP yang boleh mengakses NBI, mengikuti halaman "Akses NBI" GenieACS Multitab. Multitab
//! memakai firewall pada port 7557; di sini NBI satu port dengan web admin, jadi diperiksa di
//! aplikasi: web tidak ikut terblokir dan tidak perlu akses root.
//!
//! Bawaan mati, supaya pembaruan tidak memutus aplikasi yang sudah tersambung. Koneksi loopback
//! (program di server ini sendiri) selalu boleh.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::connreq::Cidr;

pub const SETTING: &str = "nbi_allow";
const MAX_ENTRIES: usize = 50;
const MAX_SOURCES: usize = 50;

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Entry {
    pub cidr: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct AllowList {
    pub enabled: bool,
    #[serde(default)]
    pub entries: Vec<Entry>,
}

impl AllowList {
    /// Nilai tersimpan. Kosong = belum pernah diatur (mati). Rusak = aktif tanpa entri, supaya
    /// pembatasan tidak hilang diam-diam.
    pub fn from_setting(value: &str) -> Self {
        if value.is_empty() {
            return Self::default();
        }
        serde_json::from_str(value).unwrap_or(Self {
            enabled: true,
            entries: vec![],
        })
    }

    pub fn allows(&self, ip: Option<IpAddr>) -> bool {
        if !self.enabled {
            return true;
        }
        ip.is_some_and(|ip| {
            ip.to_canonical().is_loopback()
                || self
                    .entries
                    .iter()
                    .filter_map(|e| Cidr::parse(&e.cidr))
                    .any(|c| c.contains(ip))
        })
    }

    /// Periksa dan rapikan masukan admin.
    pub fn validated(self) -> Result<Self, String> {
        if self.entries.len() > MAX_ENTRIES {
            return Err(format!("maksimal {MAX_ENTRIES} entri"));
        }
        let mut entries: Vec<Entry> = Vec::new();
        for e in self.entries {
            let cidr = e.cidr.trim().to_string();
            let (addr, prefix) = match cidr.split_once('/') {
                Some((a, p)) => (a, p.parse::<u8>().ok()),
                None => (cidr.as_str(), None),
            };
            let ip: Option<IpAddr> = addr.parse().ok();
            let (Some(ip), Some(_)) = (ip, Cidr::parse(&cidr)) else {
                let shown: String = cidr.chars().take(40).collect();
                return Err(format!("alamat tidak valid: '{shown}'"));
            };
            // Blok terlalu lebar sama saja dengan membuka NBI untuk sebagian besar internet.
            let min = if ip.is_ipv4() { 16 } else { 48 };
            if ip.is_unspecified() || prefix.is_some_and(|p| p < min) {
                return Err(format!(
                    "'{cidr}' terlalu lebar; IPv4 paling lebar /16, IPv6 /48"
                ));
            }
            if entries.iter().all(|x| x.cidr != cidr) {
                let note = e.note.trim().chars().filter(|c| !c.is_control());
                entries.push(Entry {
                    note: note.take(60).collect(),
                    cidr,
                });
            }
        }
        Ok(Self { entries, ..self })
    }
}

#[derive(Clone, Copy)]
struct Seen {
    count: u64,
    last: i64,
}

/// Alamat yang belakangan mengakses NBI (diingat sejak layanan jalan), agar admin bisa memilih
/// "Izinkan" tanpa membaca log.
#[derive(Default)]
pub struct Sources(Mutex<BTreeMap<IpAddr, Seen>>);

impl Sources {
    pub fn record(&self, ip: IpAddr, now: i64) {
        let Ok(mut map) = self.0.lock() else { return };
        let ip = ip.to_canonical();
        if map.len() >= MAX_SOURCES
            && !map.contains_key(&ip)
            && let Some(oldest) = map.iter().min_by_key(|(_, s)| s.last).map(|(ip, _)| *ip)
        {
            map.remove(&oldest);
        }
        let seen = map.entry(ip).or_insert(Seen {
            count: 0,
            last: now,
        });
        seen.count += 1;
        seen.last = now;
    }

    /// (alamat, jumlah permintaan, detik UNIX terakhir), terbaru dulu.
    pub fn list(&self) -> Vec<(IpAddr, u64, i64)> {
        let Ok(map) = self.0.lock() else {
            return Vec::new();
        };
        let mut out: Vec<_> = map.iter().map(|(ip, s)| (*ip, s.count, s.last)).collect();
        out.sort_by_key(|x| std::cmp::Reverse(x.2));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(cidrs: &[&str]) -> AllowList {
        AllowList {
            enabled: true,
            entries: cidrs
                .iter()
                .map(|c| Entry {
                    cidr: c.to_string(),
                    note: String::new(),
                })
                .collect(),
        }
    }
    fn ip(s: &str) -> Option<IpAddr> {
        s.parse().ok()
    }

    #[test]
    fn allow_rules() {
        let l = list(&["10.8.0.0/24", "114.122.75.181"]);
        for ok in [
            "10.8.0.9",
            "114.122.75.181",
            "127.0.0.1",
            "::1",
            "::ffff:10.8.0.9",
        ] {
            assert!(l.allows(ip(ok)), "{ok}");
        }
        assert!(!l.allows(ip("10.8.1.9")));
        assert!(!l.allows(None));
        assert!(AllowList::default().allows(ip("8.8.8.8")), "mati = semua");
        assert!(!AllowList::from_setting("rusak").allows(ip("8.8.8.8")));
    }

    #[test]
    fn validation() {
        for bad in [
            "0.0.0.0/0",
            "10.0.0.0/8",
            "0.0.0.0",
            "::/0",
            "abc",
            "1.2.3.4/33",
        ] {
            assert!(list(&[bad]).validated().is_err(), "{bad}");
        }
        let ok = list(&[" 10.1.0.0/16 ", "10.1.0.0/16", "fd00:1::/48"]);
        assert_eq!(ok.validated().unwrap().entries.len(), 2);
    }

    #[test]
    fn sources_are_bounded() {
        let s = Sources::default();
        for i in 0..60u8 {
            s.record(IpAddr::from([10, 0, 0, i]), i64::from(i));
        }
        assert_eq!(s.list().len(), MAX_SOURCES);
        assert_eq!(s.list()[0].0, IpAddr::from([10, 0, 0, 59]));
    }
}
