//! Parameter virtual: satu nama untuk banyak path vendor. Sumber berupa path (segmen `*` = nomor instans),
//! `state:<domain>` (nilai yang sudah dinormalkan profil vendor), `sum:<path>` (jumlahkan semua instans),
//! `duration:<path>` (detik menjadi `1d 02:03:04`), atau `calc:<nama>` (hitungan tetap, lihat `CALCS`).
//! Tanpa skrip, hanya membaca, dan nilai rahasia tidak pernah dipakai.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::automation::Automation;

pub const SETTING: &str = "virtual_params";
pub const MAX_PARAMS: usize = 50;
pub const MAX_SOURCES: usize = 24;
pub const CALCS: &[&str] = &["active_devices", "ssid_active", "pon_mode", "serial"];
/// Penanda bahwa daftar tersimpan sudah diberi bawaan tambahan.
const REV_SETTING: &str = "virtual_params_rev";
const REV: &str = "2";
/// Bawaan yang sudah ada sebelum revisi 2; tidak ditambahkan lagi bila admin menghapusnya.
const REV1: &[&str] = &[
    "pppUsername",
    "pppIP",
    "RXPower",
    "TXPower",
    "temp",
    "uptimeDevice",
    "softwareVersion",
    "userconnected",
    "MacAddress",
];
const WLAN: &str = "InternetGatewayDevice.LANDevice.1.WLANConfiguration.";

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

/// Nama yang dibaca Salfanet Radius dan yang dipakai genieacs-multitab. Kata sandi sengaja tidak ada.
pub fn builtins() -> Vec<VirtualParam> {
    const PPP: &str = "InternetGatewayDevice.WANDevice.*.WANConnectionDevice.*.WANPPPConnection.*.";
    let ppp = |leaf: &str| format!("{PPP}{leaf}");
    let (user, ip, mac) = (ppp("Username"), ppp("ExternalIPAddress"), ppp("MACAddress"));
    let ip_conn = |leaf: &str| {
        format!("InternetGatewayDevice.WANDevice.*.WANConnectionDevice.*.WANIPConnection.*.{leaf}")
    };
    let (ip_ip, ip_mac) = (ip_conn("ExternalIPAddress"), ip_conn("MACAddress"));
    let (ip_type, ppp_type) = (ip_conn("AddressingType"), ppp("TransportType"));
    let ppp_up = format!("duration:{}", ppp("Uptime"));
    let assoc: Vec<String> = [2, 3, 5]
        .iter()
        .map(|i| format!("{WLAN}{i}.TotalAssociations"))
        .collect();
    let lan_mac = "InternetGatewayDevice.LANDevice.1.LANHostConfigManagement.MACAddress";
    let cu_serial = "InternetGatewayDevice.DeviceInfo.X_CU_SerialNumber";
    let web = |paths: &[&str]| -> Vec<String> {
        paths
            .iter()
            .map(|p| format!("InternetGatewayDevice.{p}"))
            .collect()
    };
    let owned = |name: &str, sources: Vec<String>| VirtualParam {
        name: name.into(),
        sources,
    };
    let mut list = vec![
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
        vp(
            "MacAddress",
            &[&mac, &ip_mac, lan_mac, "Device.PPP.Interface.*.MACAddress"],
        ),
        vp("redaman", &["state:optical.rx_power"]),
        vp("gettemp", &["state:optical.temperature"]),
        vp(
            "pppoeUsername",
            &[
                "state:wan.pppoe_username",
                &user,
                "Device.PPP.Interface.*.Username",
            ],
        ),
        vp(
            "pppoeIP",
            &[
                "state:wan.ip",
                &ip,
                "Device.IP.Interface.1.IPv4Address.1.IPAddress",
            ],
        ),
        vp("pppMac", &[&mac]),
        vp("PonMac", &[cu_serial, lan_mac, &mac]),
        vp(
            "WanIP",
            &[&ip, &ip_ip, "Device.IP.Interface.1.IPv4Address.1.IPAddress"],
        ),
        vp("WanMac", &[&mac, &ip_mac]),
        vp("WanType", &[&ppp_type, &ip_type]),
        vp("IPTR069", &[&ip_ip]),
        vp(
            "WlanSSID",
            &[
                "state:wifi.ssid_24",
                "InternetGatewayDevice.LANDevice.*.WLANConfiguration.1.SSID",
                "Device.WiFi.SSID.1.SSID",
            ],
        ),
        owned("getAssociation", assoc),
        vp("activedevices", &["calc:active_devices"]),
        vp("ssidActive", &["calc:ssid_active"]),
        vp("getponmode", &["calc:pon_mode"]),
        vp("PonMode", &["calc:pon_mode"]),
        vp("getSerialNumber", &["calc:serial"]),
        vp(
            "getaccesstype",
            &[
                "Device.DeviceInfo.AccessType",
                "InternetGatewayDevice.DeviceInfo.AccessType",
            ],
        ),
        vp(
            "getdeviceuptime",
            &[
                "duration:InternetGatewayDevice.DeviceInfo.UpTime",
                "duration:Device.DeviceInfo.UpTime",
            ],
        ),
        vp("getpppuptime", &[&ppp_up]),
    ];
    list.push(owned(
        "superAdmin",
        web(&[
            "X_CU_Function.Web.AdminName",
            "UserInterface.X_ZTE-COM_WebUserInfo.AdminName",
            "UserInterface.X_HW_WebUserInfo.2.UserName",
            "DeviceInfo.X_CMCC_TeleComAccount.Username",
            "DeviceInfo.X_FH_Account.X_FH_WebUserInfo.WebSuperUsername",
            "User.1.Username",
            "DeviceInfo.X_CT-COM_TeleComAccount.UserAccount.1.UserName",
            "X_ZTE-COM_UserInterface.X_ZTE-COM_WebUserInfo.AdminName",
            "X_Authentication.WebAccount.UserName",
            "X_TDTC_UserInterface.X_TDTC_WebUserInfo.AdminName",
        ]),
    ));
    list.push(owned(
        "userAdmin",
        web(&[
            "X_CU_Function.Web.UserName",
            "UserInterface.X_ZTE-COM_WebUserInfo.UserName",
            "UserInterface.X_HW_WebUserInfo.1.UserName",
            "DeviceInfo.X_FH_Account.X_FH_WebUserInfo.WebUsername",
            "User.2.Username",
            "DeviceInfo.X_CT-COM_TeleComAccount.UserAccount.2.UserName",
            "X_ZTE-COM_UserInterface.X_ZTE-COM_WebUserInfo.UserName",
            "X_Authentication.Account.UserName",
            "X_TDTC_UserInterface.X_TDTC_WebUserInfo.UserName",
        ]),
    ));
    list
}

/// Daftar tersimpan dari versi lama mendapat bawaan baru satu kali saja.
pub async fn load(a: &Automation) -> Result<Vec<VirtualParam>, String> {
    let Some(stored) = a.setting(SETTING).await? else {
        return Ok(builtins());
    };
    let mut list = parse(Some(&stored));
    if a.setting(REV_SETTING).await?.as_deref() != Some(REV) {
        add_new_builtins(&mut list);
        save(a, &list).await?;
    }
    Ok(list)
}

fn add_new_builtins(list: &mut Vec<VirtualParam>) {
    for b in builtins() {
        if list.len() < MAX_PARAMS
            && !REV1.contains(&b.name.as_str())
            && !list.iter().any(|p| p.name == b.name)
        {
            list.push(b);
        }
    }
}

pub async fn save(a: &Automation, list: &[VirtualParam]) -> Result<(), String> {
    let json = serde_json::to_string(list).map_err(|e| e.to_string())?;
    a.set_setting(SETTING, &json).await?;
    a.set_setting(REV_SETTING, REV).await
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
            let path = s
                .strip_prefix("sum:")
                .or_else(|| s.strip_prefix("duration:"))
                .unwrap_or(s);
            let path_ok = s.len() <= 256
                && (path.starts_with("InternetGatewayDevice.") || path.starts_with("Device."))
                && path
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-*".contains(c));
            let calc_ok = s.strip_prefix("calc:").is_some_and(|c| CALCS.contains(&c));
            let state_ok = s
                .strip_prefix("state:")
                .is_some_and(|d| crate::profiles::DOMAINS.iter().any(|(k, _)| *k == d));
            if !(path_ok || state_ok || calc_ok) {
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

type Map = BTreeMap<String, String>;

/// Nilai terisi yang cocok dengan pola, urut nomor instans. Alamat serba nol dianggap kosong.
fn found<'a>(params: &'a Map, pattern: &str) -> Vec<(&'a str, &'a str)> {
    let mut list: Vec<(&str, &str)> = params
        .iter()
        .filter(|(path, v)| {
            !matches!(v.as_str(), "" | "0.0.0.0" | "00:00:00:00:00:00") && matches(pattern, path)
        })
        .map(|(path, v)| (path.as_str(), v.as_str()))
        .collect();
    list.sort_by_key(|(path, _)| natural(path));
    list
}

fn first<'a>(params: &'a Map, pattern: &str) -> Option<&'a str> {
    found(params, pattern).first().map(|(_, v)| *v)
}

fn sum(values: impl Iterator<Item = u64>) -> Option<String> {
    values.reduce(u64::saturating_add).map(|n| n.to_string())
}

fn duration(seconds: &str) -> Option<String> {
    let t: u64 = seconds.trim().parse().ok()?;
    Some(format!(
        "{}d {:02}:{:02}:{:02}",
        t / 86400,
        t % 86400 / 3600,
        t % 3600 / 60,
        t % 60
    ))
}

/// SSID yang aktif: (nama, jumlah klien), urut nomor instans.
fn active_wlans(params: &Map) -> Vec<(Option<&str>, Option<u64>)> {
    found(params, &format!("{WLAN}*.Enable"))
        .into_iter()
        .filter(|(_, v)| *v == "1" || v.eq_ignore_ascii_case("true"))
        .map(|(path, _)| {
            let wlan = path.trim_end_matches("Enable");
            let get = |leaf: &str| params.get(&format!("{wlan}{leaf}")).map(String::as_str);
            (
                get("SSID").filter(|s| !s.is_empty()),
                get("TotalAssociations").and_then(|n| n.parse().ok()),
            )
        })
        .collect()
}

fn pon_name(value: &str) -> Option<&'static str> {
    let v = value.to_ascii_uppercase();
    ["EPON", "GPON", "XPON"].into_iter().find(|n| v.contains(n))
}

/// Jenis PON dari bukti di parameter; `None` bila modem belum melaporkan apa pun yang relevan.
pub(crate) fn pon_mode(params: &Map) -> Option<String> {
    const WAN: &str = "InternetGatewayDevice.WANDevice.*.";
    let access = first(
        params,
        &format!("{WAN}WANCommonInterfaceConfig.WANAccessType"),
    );
    if let Some(n) = access.and_then(pon_name) {
        return Some(n.into());
    }
    let has = |part: &str| {
        params.keys().any(|k| {
            k.starts_with("InternetGatewayDevice.WANDevice.")
                && k.split('.')
                    .any(|seg| seg.starts_with("X_") && seg.contains(part))
        })
    };
    // `X_GponInterafceConfig` (Huawei) ikut cocok; `WANPONInterfaceConfig` (ZTE) tidak.
    if has("Gpon") || has("GPONInterface") {
        return Some("GPON".into());
    }
    if has("Epon") || has("EPONInterface") {
        return Some("EPON".into());
    }
    match first(params, "InternetGatewayDevice.DeviceInfo.X_HW_UpPortMode") {
        Some("1") => return Some("GPON".into()),
        Some("2") => return Some("EPON".into()),
        Some("4") => return Some("XPON".into()),
        _ => {}
    }
    let zte = first(
        params,
        &format!("{WAN}X_ZTE-COM_WANPONInterfaceConfig.PONType"),
    );
    if let Some(n) = zte.and_then(pon_name) {
        return Some(n.into());
    }
    if first(
        params,
        "InternetGatewayDevice.DeviceInfo.XponInterface.RXPower",
    )
    .is_some()
    {
        return Some("XPON".into());
    }
    access.map(str::to_string)
}

/// Serial yang 8 karakter pertamanya huruf dalam heksa (mis. `5A544547…`) menjadi `ZTEG…`.
fn serial(params: &Map) -> Option<String> {
    let raw = params
        .get("DeviceID.SerialNumber")
        .filter(|s| !s.is_empty())?;
    let vendor: Option<String> = (raw.len() > 8 && raw.bytes().all(|c| c.is_ascii_hexdigit()))
        .then(|| {
            (0..8)
                .step_by(2)
                .filter_map(|i| u8::from_str_radix(&raw[i..i + 2], 16).ok())
                .filter(u8::is_ascii_uppercase)
                .map(char::from)
                .collect()
        })
        .filter(|v: &String| v.len() == 4);
    Some(match vendor {
        Some(v) => format!("{v}{}", &raw[8..]),
        None => raw.clone(),
    })
}

fn calc(name: &str, params: &Map) -> Option<String> {
    match name {
        "active_devices" => sum(active_wlans(params).into_iter().filter_map(|(_, n)| n)),
        "ssid_active" => {
            let list: Vec<String> = active_wlans(params)
                .into_iter()
                .filter_map(|(s, n)| Some(format!("{} ({})", s?, n.unwrap_or(0))))
                .collect();
            (!list.is_empty()).then(|| list.join(" | "))
        }
        "pon_mode" => pon_mode(params),
        "serial" => serial(params),
        _ => None,
    }
}

/// `params`: path → nilai (tanpa rahasia). `state`: domain → nilai normal yang valid.
pub fn resolve(p: &VirtualParam, params: &Map, state: &Map) -> Option<String> {
    p.sources.iter().find_map(|src| {
        if let Some(domain) = src.strip_prefix("state:") {
            state.get(domain).filter(|v| !v.is_empty()).cloned()
        } else if let Some(name) = src.strip_prefix("calc:") {
            calc(name, params)
        } else if let Some(path) = src.strip_prefix("sum:") {
            sum(found(params, path)
                .into_iter()
                .filter_map(|(_, v)| v.parse().ok()))
        } else if let Some(path) = src.strip_prefix("duration:") {
            first(params, path).and_then(duration)
        } else {
            first(params, src).map(str::to_string)
        }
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

    fn map(list: &[(&str, &str)]) -> Map {
        list.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn get(name: &str, params: &Map) -> Option<String> {
        let p = builtins().into_iter().find(|p| p.name == name).unwrap();
        resolve(&p, params, &Map::new())
    }

    #[test]
    fn multitab_calculations() {
        let w = |i: u8, leaf: &str| format!("{WLAN}{i}.{leaf}");
        let mut params = Map::new();
        for (i, on, ssid, n) in [
            (1, "1", "Rumah", "3"),
            (2, "0", "Mati", "9"),
            (5, "true", "Rumah5", "2"),
        ] {
            params.insert(w(i, "Enable"), on.into());
            params.insert(w(i, "SSID"), ssid.into());
            params.insert(w(i, "TotalAssociations"), n.into());
        }
        assert_eq!(get("activedevices", &params).as_deref(), Some("5"));
        assert_eq!(
            get("ssidActive", &params).as_deref(),
            Some("Rumah (3) | Rumah5 (2)")
        );

        let up = map(&[("InternetGatewayDevice.DeviceInfo.UpTime", "93784")]);
        assert_eq!(get("getdeviceuptime", &up).as_deref(), Some("1d 02:03:04"));

        let sn = map(&[("DeviceID.SerialNumber", "5A544547C1234567")]);
        assert_eq!(get("getSerialNumber", &sn).as_deref(), Some("ZTEGC1234567"));
        let plain = map(&[("DeviceID.SerialNumber", "ZTEGC1234567")]);
        assert_eq!(
            get("getSerialNumber", &plain).as_deref(),
            Some("ZTEGC1234567")
        );

        let huawei = map(&[(
            "InternetGatewayDevice.WANDevice.1.X_GponInterafceConfig.RXPower",
            "-21",
        )]);
        assert_eq!(get("getponmode", &huawei).as_deref(), Some("GPON"));
        let epon = map(&[(
            "InternetGatewayDevice.WANDevice.1.X_CT-COM_EponInterfaceConfig.RXPower",
            "7",
        )]);
        assert_eq!(get("getponmode", &epon).as_deref(), Some("EPON"));
        assert_eq!(get("getponmode", &Map::new()), None);

        let ip = map(&[
            (
                "InternetGatewayDevice.WANDevice.1.WANConnectionDevice.1.WANPPPConnection.1.ExternalIPAddress",
                "0.0.0.0",
            ),
            (
                "InternetGatewayDevice.WANDevice.1.WANConnectionDevice.2.WANIPConnection.1.ExternalIPAddress",
                "10.0.0.2",
            ),
        ]);
        assert_eq!(get("WanIP", &ip).as_deref(), Some("10.0.0.2"));
    }

    #[test]
    fn old_custom_list_gets_new_builtins_without_reviving_deleted_ones() {
        let mut list = vec![vp("redaman", &["state:optical.tx_power"])];
        add_new_builtins(&mut list);
        assert_eq!(list[0].sources, ["state:optical.tx_power"]);
        assert!(list.iter().any(|p| p.name == "ssidActive"));
        assert!(list.iter().all(|p| p.name != "pppUsername"));
        assert_eq!(list.iter().filter(|p| p.name == "redaman").count(), 1);
    }

    #[test]
    fn builtins_never_expose_secrets() {
        for p in builtins() {
            for s in &p.sources {
                assert!(!crate::persist::is_secret_path(s), "{}: {s}", p.name);
            }
        }
    }
}
