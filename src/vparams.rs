//! Parameter virtual: satu nama untuk banyak path vendor. Sumber berupa path (segmen `*` = nomor instans)
//! atau `state:<domain>` (nilai yang sudah dinormalkan profil vendor). Tanpa skrip, hanya membaca,
//! dan nilai rahasia tidak pernah dipakai.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const SETTING: &str = "virtual_params";
pub const MAX_PARAMS: usize = 50;
pub const MAX_SOURCES: usize = 24;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirtualParam {
    pub name: String,
    pub sources: Vec<String>,
}

fn vp(name: &str, sources: &[&str]) -> VirtualParam {
    VirtualParam {
        name: name.into(),
        sources: sources.iter().map(|s| s.to_string()).collect(),
    }
}

/// Nama yang dibaca Salfanet Radius dari GenieACS.
pub fn builtins() -> Vec<VirtualParam> {
    const PPP: &str = "InternetGatewayDevice.WANDevice.*.WANConnectionDevice.*.WANPPPConnection.*.";
    let ppp = |leaf: &str| format!("{PPP}{leaf}");
    let (user, ip, mac) = (ppp("Username"), ppp("ExternalIPAddress"), ppp("MACAddress"));
    vec![
        vp(
            "pppUsername",
            &[
                "state:wan.pppoe_username",
                &user,
                "Device.PPP.Interface.*.Username",
            ],
        ),
        vp(
            "pppIP",
            &[
                "state:wan.ip",
                &ip,
                "Device.PPP.Interface.*.IPCP.LocalIPAddress",
            ],
        ),
        vp("RXPower", &["state:optical.rx_power"]),
        vp("TXPower", &["state:optical.tx_power"]),
        vp("temp", &["state:optical.temperature"]),
        vp(
            "uptimeDevice",
            &[
                "InternetGatewayDevice.DeviceInfo.UpTime",
                "Device.DeviceInfo.UpTime",
            ],
        ),
        vp(
            "softwareVersion",
            &[
                "InternetGatewayDevice.DeviceInfo.SoftwareVersion",
                "Device.DeviceInfo.SoftwareVersion",
            ],
        ),
        vp(
            "userconnected",
            &[
                "state:wifi.clients_24",
                "InternetGatewayDevice.LANDevice.*.WLANConfiguration.*.TotalAssociations",
            ],
        ),
        vp("MacAddress", &[&mac]),
    ]
}

pub fn parse(stored: Option<&str>) -> Vec<VirtualParam> {
    stored
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_else(builtins)
}

pub fn validate(list: &[VirtualParam]) -> Result<(), String> {
    if list.len() > MAX_PARAMS {
        return Err(format!("maksimal {MAX_PARAMS} parameter virtual"));
    }
    let mut seen = std::collections::BTreeSet::new();
    for p in list {
        let ok = (1..=48).contains(&p.name.len())
            && p.name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_-".contains(c));
        if !ok {
            return Err(
                "nama parameter virtual: 1–48 huruf, angka, garis bawah, atau minus".into(),
            );
        }
        if !seen.insert(&p.name) {
            return Err(format!("nama ganda: {}", p.name));
        }
        if p.sources.is_empty() || p.sources.len() > MAX_SOURCES {
            return Err(format!("{}: isi 1–{MAX_SOURCES} sumber", p.name));
        }
        for s in &p.sources {
            let path_ok = s.len() <= 256
                && (s.starts_with("InternetGatewayDevice.") || s.starts_with("Device."))
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-*".contains(c));
            let state_ok = s
                .strip_prefix("state:")
                .is_some_and(|d| crate::profiles::DOMAINS.iter().any(|(k, _)| *k == d));
            if !(path_ok || state_ok) {
                return Err(format!(
                    "{}: sumber tidak valid: {}",
                    p.name,
                    s.chars().take(60).collect::<String>()
                ));
            }
        }
    }
    Ok(())
}

fn matches(pattern: &str, path: &str) -> bool {
    let (mut a, mut b) = (pattern.split('.'), path.split('.'));
    loop {
        match (a.next(), b.next()) {
            (None, None) => return true,
            (Some("*"), Some(y)) if !y.is_empty() && y.bytes().all(|c| c.is_ascii_digit()) => {}
            (Some(x), Some(y)) if x == y => {}
            _ => return false,
        }
    }
}

fn natural(path: &str) -> Vec<(u64, &str)> {
    path.split('.')
        .map(|p| (p.parse().unwrap_or(0), p))
        .collect()
}

/// `params`: path → nilai (tanpa rahasia). `state`: domain → nilai normal yang valid.
pub fn resolve(
    p: &VirtualParam,
    params: &BTreeMap<String, String>,
    state: &BTreeMap<String, String>,
) -> Option<String> {
    p.sources.iter().find_map(|src| {
        if let Some(domain) = src.strip_prefix("state:") {
            return state.get(domain).filter(|v| !v.is_empty()).cloned();
        }
        params
            .iter()
            .filter(|(path, v)| !v.is_empty() && matches(src, path))
            .min_by_key(|(path, _)| natural(path))
            .map(|(_, v)| v.clone())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_in_source_order_with_wildcard() {
        let p = vp(
            "x",
            &["state:optical.rx_power", "Device.PPP.Interface.*.Username"],
        );
        let mut params = BTreeMap::new();
        params.insert(
            "Device.PPP.Interface.10.Username".to_string(),
            "sepuluh".to_string(),
        );
        params.insert(
            "Device.PPP.Interface.2.Username".to_string(),
            "dua".to_string(),
        );
        let mut state = BTreeMap::new();
        assert_eq!(resolve(&p, &params, &state).as_deref(), Some("dua"));
        state.insert("optical.rx_power".into(), "-21.50".into());
        assert_eq!(resolve(&p, &params, &state).as_deref(), Some("-21.50"));
        assert!(validate(&builtins()).is_ok());
        assert!(validate(&[vp("x", &["state:tidak.ada"])]).is_err());
    }
}
