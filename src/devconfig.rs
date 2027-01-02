//! Konfigurasi perangkat per bagian (WiFi, WAN, LAN, admin web, manajemen), dipindahkan dari
//! `acs_config.py` Salfanet NMS. Hanya parameter yang DILAPORKAN modem dan ada di daftar ini yang
//! boleh diubah; URL/akun ACS sengaja tidak ada. Nilai rahasia hanya bisa ditulis, tidak dibaca.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use crate::persist::is_secret_path;

#[derive(Debug, Clone)]
pub struct Param {
    pub value: String,
    pub xsd_type: String,
    pub writable: Option<bool>,
    pub secret: bool,
}

pub type Params = BTreeMap<String, Param>;

#[derive(Debug, Serialize)]
pub struct Field {
    pub name: String,
    pub label: String,
    pub value: String,
    pub kind: &'static str,
    pub secret: bool,
    pub editable: bool,
    pub xsd: &'static str,
    /// Alias lain yang ikut ditulis (mis. dua path kata sandi WiFi Huawei).
    pub also: Vec<String>,
    /// Pilihan yang diizinkan; kosong = isian bebas.
    pub options: &'static [&'static str],
}

#[derive(Debug, Serialize)]
pub struct Section {
    pub section: &'static str,
    pub base: String,
    /// Judul ramah untuk WiFi (mis. "WiFi 1 · 2,4 GHz").
    pub title: Option<String>,
    pub fields: Vec<Field>,
}

type Leaf3 = (&'static str, &'static str, &'static str, bool);
type Leaf = (&'static str, &'static str, bool); // (suffix, jenis, boleh diubah)

const WIFI: &[Leaf] = &[
    ("Enable", "bool", true),
    ("SSID", "text", true),
    ("KeyPassphrase", "text", true),
    ("PreSharedKey.1.KeyPassphrase", "text", true),
    ("PreSharedKey.1.PreSharedKey", "text", true),
    ("SSIDAdvertisementEnabled", "bool", true),
    ("BeaconType", "text", true),
    ("IEEE11iEncryptionModes", "text", true),
    ("WPAEncryptionModes", "text", true),
    ("AutoChannelEnable", "bool", true),
    ("Channel", "number", true),
    ("TransmitPower", "number", true),
    ("Standard", "text", false),
    ("BSSID", "text", false),
    ("TotalAssociations", "number", false),
];
const WAN: &[Leaf] = &[
    ("Enable", "bool", true),
    ("Name", "text", true),
    ("ConnectionType", "text", false),
    ("Username", "text", true),
    ("Password", "text", true),
    ("VLANID", "number", true),
    ("VLANEnable", "bool", true),
    ("NATEnabled", "bool", true),
    ("MaxMTUSize", "number", true),
    ("MaxMRUSize", "number", true),
    ("DNSServers", "text", true),
    ("ConnectionStatus", "text", false),
    ("ExternalIPAddress", "text", false),
    ("MACAddress", "text", false),
];
/// Parameter WAN bernama vendor: akhir nama (tanpa tanda baca) → label umum, jenis, boleh diubah.
/// Urutan penting: `vlanenable` sebelum `vlan`.
const WAN_VENDOR: &[Leaf3] = &[
    ("vlanenable", "VLANEnable", "bool", true),
    ("vlanmode", "VLANMode", "number", true),
    ("8021p", "8021p", "number", true),
    ("8021pmark", "8021p", "number", true),
    ("hwpri", "8021p", "number", true),
    ("vlanidmark", "VLANID", "number", true),
    ("vlanid", "VLANID", "number", true),
    ("vlan", "VLANID", "number", true),
    ("ipmode", "IPMode", "text", true),
    ("servicelist", "ServiceList", "text", false),
];
const LAN: &[Leaf] = &[
    ("DHCPServerEnable", "bool", true),
    ("MinAddress", "text", true),
    ("MaxAddress", "text", true),
    ("SubnetMask", "text", true),
    ("DNSServers", "text", true),
    ("DomainName", "text", true),
    ("IPInterface.1.IPInterfaceIPAddress", "text", true),
    ("IPInterface.1.IPInterfaceSubnetMask", "text", true),
];
const MGMT: &[Leaf] = &[
    ("PeriodicInformEnable", "bool", true),
    ("PeriodicInformInterval", "number", true),
];

type Spec = (&'static str, Regex, &'static [Leaf]);

fn rx(s: &str) -> Regex {
    Regex::new(s).expect("regex tetap")
}

static TR098: LazyLock<Vec<Spec>> = LazyLock::new(|| {
    vec![
        (
            "wifi",
            rx(r"^(InternetGatewayDevice\.LANDevice\.\d+\.WLANConfiguration\.\d+\.)"),
            WIFI,
        ),
        (
            "wan",
            rx(
                r"^(InternetGatewayDevice\.WANDevice\.\d+\.WANConnectionDevice\.\d+\.WAN(?:PPP|IP)Connection\.\d+\.)",
            ),
            WAN,
        ),
        (
            "wanlink",
            rx(r"^(InternetGatewayDevice\.WANDevice\.\d+\.WANConnectionDevice\.\d+\.)"),
            &[],
        ),
        (
            "lan",
            rx(r"^(InternetGatewayDevice\.LANDevice\.\d+\.LANHostConfigManagement\.)"),
            LAN,
        ),
        (
            "mgmt",
            rx(r"^(InternetGatewayDevice\.ManagementServer\.)"),
            MGMT,
        ),
    ]
});
static TR181: LazyLock<Vec<Spec>> = LazyLock::new(|| {
    const SSID: &[Leaf] = &[("Enable", "bool", true), ("SSID", "text", true)];
    const AP: &[Leaf] = &[
        ("SSIDAdvertisementEnabled", "bool", true),
        ("Security.ModeEnabled", "text", true),
        ("Security.KeyPassphrase", "text", true),
    ];
    const RADIO: &[Leaf] = &[
        ("Enable", "bool", true),
        ("AutoChannelEnable", "bool", true),
        ("Channel", "number", true),
        ("TransmitPower", "number", true),
        ("OperatingFrequencyBand", "text", false),
    ];
    const PPP: &[Leaf] = &[
        ("Enable", "bool", true),
        ("Username", "text", true),
        ("Password", "text", true),
    ];
    const POOL: &[Leaf] = &[
        ("Enable", "bool", true),
        ("MinAddress", "text", true),
        ("MaxAddress", "text", true),
    ];
    vec![
        ("wifi", rx(r"^(Device\.WiFi\.SSID\.\d+\.)"), SSID),
        ("wifi", rx(r"^(Device\.WiFi\.AccessPoint\.\d+\.)"), AP),
        ("wifi", rx(r"^(Device\.WiFi\.Radio\.\d+\.)"), RADIO),
        ("wan", rx(r"^(Device\.PPP\.Interface\.\d+\.)"), PPP),
        ("lan", rx(r"^(Device\.DHCPv4\.Server\.Pool\.\d+\.)"), POOL),
        ("mgmt", rx(r"^(Device\.ManagementServer\.)"), MGMT),
    ]
});
/// Akun admin web modem: objek ekstensi vendor (X_...) yang namanya memuat Web/Admin.
static ADMIN: LazyLock<Regex> = LazyLock::new(|| {
    rx(
        r"(?i)^(InternetGatewayDevice\.(?:(?:DeviceInfo|UserInterface)\.(?:X_[^.]+\.)+[^.]*(?:Web|Admin)[^.]*|X_[^.]*UserInterface\.X_[^.]*WebUserInfo)\.)([^.]+)$",
    )
});

/// Urutan alami: `…Configuration.2.` sebelum `…Configuration.10.`.
fn natural(s: &str) -> Vec<(u64, &str)> {
    s.split('.').map(|p| (p.parse().unwrap_or(0), p)).collect()
}

pub fn xsd_of(t: &str) -> &'static str {
    match t
        .rsplit(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "int" => "int",
        "unsignedint" => "unsignedInt",
        "long" => "long",
        "unsignedlong" => "unsignedLong",
        "boolean" => "boolean",
        _ => "string",
    }
}

fn field(name: &str, p: &Param, hint: &'static str, editable: bool) -> Field {
    let secret = p.secret || is_secret_path(name);
    let xsd = xsd_of(&p.xsd_type);
    let kind = if secret {
        "text"
    } else {
        match xsd {
            "boolean" => "bool",
            "int" | "unsignedInt" | "long" | "unsignedLong" => "number",
            _ => hint,
        }
    };
    Field {
        name: name.to_string(),
        label: name.rsplit('.').next().unwrap_or(name).to_string(),
        value: if secret {
            String::new()
        } else {
            p.value.clone()
        },
        kind,
        secret,
        editable: editable && p.writable != Some(false),
        xsd,
        also: Vec::new(),
        options: options_of(name),
    }
}

/// Nilai standar TR-069 untuk parameter berpilihan.
fn options_of(name: &str) -> &'static [&'static str] {
    match name.rsplit('.').next().unwrap_or("") {
        "BeaconType" => &["None", "Basic", "WPA", "11i", "WPAand11i"],
        "IEEE11iEncryptionModes" | "WPAEncryptionModes" => {
            &["AESEncryption", "TKIPEncryption", "TKIPandAESEncryption"]
        }
        "ModeEnabled" => &[
            "None",
            "WPA2-Personal",
            "WPA-WPA2-Personal",
            "WPA3-Personal",
            "WPA3-Personal-Transition",
        ],
        _ => &[],
    }
}

/// Judul bagian WiFi; band hanya disebut bila modem benar-benar melaporkannya.
fn wifi_title(base: &str, ps: &Params) -> String {
    let get = |leaf: &str| ps.get(&format!("{base}{leaf}")).map(|p| p.value.as_str());
    let number = base.trim_end_matches('.').rsplit('.').next().unwrap_or("");
    let kind = if base.contains(".Radio.") {
        "Radio"
    } else if base.contains(".AccessPoint.") {
        "Keamanan WiFi"
    } else {
        "WiFi"
    };
    let channel = get("Channel").and_then(|c| c.trim().parse::<u32>().ok());
    let band = match (get("OperatingFrequencyBand"), channel) {
        (Some(b), _) if b.starts_with('5') => Some("5 GHz"),
        (Some(b), _) if b.starts_with("2.4") => Some("2,4 GHz"),
        (_, Some(1..=14)) => Some("2,4 GHz"),
        (_, Some(32..)) => Some("5 GHz"),
        _ => None,
    };
    match band {
        Some(b) => format!("{kind} {number} · {b}"),
        None => format!("{kind} {number}"),
    }
}

/// Modem (mis. Huawei) melaporkan beberapa alias kata sandi WiFi: tampilkan SATU kolom, tulis ke semua.
fn merge_wifi_password(base: &str, mut fields: Vec<Field>) -> Vec<Field> {
    let cands = [
        format!("{base}PreSharedKey.1.KeyPassphrase"),
        format!("{base}KeyPassphrase"),
    ];
    let present: Vec<String> = cands
        .into_iter()
        .filter(|c| fields.iter().any(|f| &f.name == c))
        .collect();
    let Some(main) = present.first().cloned() else {
        return fields;
    };
    let also: Vec<String> = present[1..]
        .iter()
        .filter(|n| fields.iter().any(|f| &&f.name == n && f.editable))
        .cloned()
        .collect();
    let raw = format!("{base}PreSharedKey.1.PreSharedKey");
    fields.retain(|f| f.name != raw && !present[1..].contains(&f.name));
    if let Some(f) = fields.iter_mut().find(|f| f.name == main) {
        f.also = also;
        f.label = "KeyPassphrase".into();
    }
    fields
}

/// Tambahkan parameter WAN khas vendor yang belum ada padanannya di daftar standar.
fn add_vendor_wan(base: &str, link: bool, ps: &Params, fields: &mut Vec<Field>) {
    for (path, p) in ps.range(base.to_string()..) {
        let Some(rest) = path.strip_prefix(base) else {
            break;
        };
        let leaf = match (link, rest.split_once('.')) {
            (false, None) => rest,
            (true, Some((o, l))) if o.starts_with("X_") && o.contains("ponLinkConfig") => l,
            _ => continue,
        };
        let plain = crate::wan::plain_leaf(leaf);
        let found = if link && plain == "mode" {
            Some(&("mode", "Mode", "number", true))
        } else {
            WAN_VENDOR.iter().find(|(end, ..)| plain.ends_with(end))
        };
        let Some((_, label, kind, editable)) = found else {
            continue;
        };
        if fields.iter().any(|f| f.label == *label) {
            continue;
        }
        let mut f = field(path, p, kind, *editable);
        f.label = (*label).to_string();
        fields.push(f);
    }
}

/// WAN (atau WANConnectionDevice) ini membawa TR-069?
fn carries_acs(base: &str, ps: &Params) -> bool {
    ps.range(base.to_string()..)
        .take_while(|(k, _)| k.starts_with(base))
        .filter(|(k, _)| k.ends_with(".Name") || k.to_ascii_lowercase().ends_with("servicelist"))
        .any(|(_, p)| p.value.to_ascii_uppercase().contains("TR069"))
}

pub fn build(data_model: &str, ps: &Params) -> Vec<Section> {
    let specs: &[Spec] = match data_model {
        "tr098" => &TR098,
        "tr181" => &TR181,
        _ => &[],
    };
    let mut out = Vec::new();
    for (section, re, leaves) in specs {
        let mut bases: Vec<&str> = ps
            .keys()
            .filter_map(|p| re.captures(p).and_then(|c| c.get(1)).map(|m| m.as_str()))
            .collect();
        bases.sort_by(|a, b| natural(a).cmp(&natural(b)));
        bases.dedup();
        for base in bases {
            let mut fields: Vec<Field> = leaves
                .iter()
                .filter_map(|(suf, kind, ed)| {
                    let name = format!("{base}{suf}");
                    ps.get(&name).map(|p| field(&name, p, kind, *ed))
                })
                .collect();
            match *section {
                "wifi" => fields = merge_wifi_password(base, fields),
                "wan" | "wanlink" => {
                    add_vendor_wan(base, *section == "wanlink", ps, &mut fields);
                    // Salah VLAN atau mematikan WAN manajemen memutus modem dari ACS untuk selamanya.
                    if carries_acs(base, ps) {
                        for f in fields.iter_mut().filter(|f| {
                            f.label.starts_with("VLAN")
                                || ["8021p", "Mode", "Enable"].contains(&f.label.as_str())
                        }) {
                            f.editable = false;
                        }
                    }
                }
                _ => {}
            }
            if !fields.is_empty() {
                out.push(Section {
                    section,
                    base: base.to_string(),
                    title: match *section {
                        "wifi" => Some(wifi_title(base, ps)),
                        "wan" => ps
                            .get(&format!("{base}Name"))
                            .map(|p| p.value.clone())
                            .filter(|n| !n.is_empty()),
                        _ => None,
                    },
                    fields,
                });
            }
        }
    }
    if data_model == "tr098" {
        let mut groups: BTreeMap<&str, Vec<(&str, &String, &Param)>> = BTreeMap::new();
        for (path, p) in ps {
            if let Some(c) = ADMIN.captures(path) {
                let (base, leaf) = (c.get(1).map(|m| m.as_str()), c.get(2).map(|m| m.as_str()));
                if let (Some(base), Some(leaf)) = (base, leaf) {
                    groups.entry(base).or_default().push((leaf, path, p));
                }
            }
        }
        for (base, leaves) in groups {
            let fields = leaves
                .into_iter()
                .map(|(leaf, path, p)| {
                    let low = leaf.to_ascii_lowercase();
                    let (hint, ed) = if low.contains("password") {
                        ("text", true)
                    } else if low.contains("enable") {
                        ("bool", true)
                    } else if (low.contains("user") && low.contains("name")) || low == "user" {
                        ("text", true)
                    } else {
                        ("text", false)
                    };
                    field(path, p, hint, ed)
                })
                .collect();
            out.push(Section {
                section: "admin",
                base: base.to_string(),
                title: None,
                fields,
            });
        }
    }
    out
}

#[derive(Debug, Serialize)]
pub struct WifiClient {
    pub wifi: String,
    pub ssid: String,
    pub mac: String,
    pub ip: String,
    /// Kekuatan sinyal persis seperti dilaporkan modem.
    pub signal: String,
    /// Kosong bila modem tidak melaporkannya.
    pub name: String,
    pub snr: String,
    pub rate: String,
    pub mode: String,
}

/// Perangkat yang tersambung ke WiFi (baca saja), dari tabel AssociatedDevice.
pub fn wifi_clients(ps: &Params) -> Vec<WifiClient> {
    static CLIENT: LazyLock<Regex> = LazyLock::new(|| {
        rx(
            r"^((?:InternetGatewayDevice\.LANDevice\.\d+\.WLANConfiguration|Device\.WiFi\.AccessPoint)\.(\d+)\.)(AssociatedDevice\.\d+)\.(.+)$",
        )
    });
    // (objek WiFi, objek klien) → (nomor WiFi, daun huruf kecil → nilai)
    type Rows<'a> = BTreeMap<(&'a str, &'a str), (&'a str, BTreeMap<String, &'a str>)>;
    let mut rows: Rows = BTreeMap::new();
    for (path, p) in ps {
        if let Some(c) = CLIENT.captures(path)
            && let (Some(base), Some(number), Some(dev), Some(leaf)) =
                (c.get(1), c.get(2), c.get(3), c.get(4))
        {
            rows.entry((base.as_str(), dev.as_str()))
                .or_insert_with(|| (number.as_str(), BTreeMap::new()))
                .1
                .insert(leaf.as_str().to_ascii_lowercase(), &p.value);
        }
    }
    let mut keys: Vec<_> = rows.keys().copied().collect();
    keys.sort_by(|a, b| (natural(a.0), natural(a.1)).cmp(&(natural(b.0), natural(b.1))));
    keys.iter()
        .filter_map(|key| {
            let (number, r) = &rows[key];
            let pick = |wanted: &[&str]| {
                wanted
                    .iter()
                    .find_map(|w| r.iter().find(|(k, v)| k.ends_with(w) && !v.is_empty()))
                    .map(|(_, v)| v.to_string())
                    .unwrap_or_default()
            };
            let mac = pick(&["macaddress", "_mac"]);
            (!mac.is_empty()).then(|| WifiClient {
                wifi: number.to_string(),
                ssid: ps
                    .get(&format!("{}SSID", key.0))
                    .map(|p| p.value.clone())
                    .unwrap_or_default(),
                mac,
                ip: pick(&["ipaddress"]),
                signal: pick(&["rssi", "signalstrength"]),
                name: pick(&[
                    "devicename",
                    "devicedescriptions",
                    "clientname",
                    "hostname",
                    "_name",
                ]),
                snr: pick(&["snr"]),
                rate: pick(&[
                    "datatransmitrate",
                    "devicerate",
                    "datarate",
                    "_rate",
                    "txrate",
                    "rxrate",
                ]),
                mode: pick(&[
                    "clientmode",
                    "devicemode",
                    "devicestandard",
                    "clientstandard",
                    "operatingstandard",
                    "wirelessstandard",
                    "wifi_standard",
                    "wlan_standard",
                    "_mode",
                ]),
            })
        })
        .collect()
}

#[derive(Debug, Serialize)]
pub struct Host {
    pub name: String,
    pub ip: String,
    pub mac: String,
    pub iface: String,
    /// `None` = modem tidak melaporkannya.
    pub active: Option<bool>,
}

/// Daftar host LAN (baca saja) dari tabel Hosts.Host.
pub fn hosts(ps: &Params) -> Vec<Host> {
    static HOST: LazyLock<Regex> = LazyLock::new(|| {
        rx(r"^((?:InternetGatewayDevice\.LANDevice\.\d+\.Hosts|Device\.Hosts)\.Host\.\d+)\.(.+)$")
    });
    let mut rows: BTreeMap<&str, BTreeMap<&str, &str>> = BTreeMap::new();
    for (path, p) in ps {
        if let Some(c) = HOST.captures(path)
            && let (Some(base), Some(leaf)) = (c.get(1), c.get(2))
        {
            rows.entry(base.as_str())
                .or_default()
                .insert(leaf.as_str(), &p.value);
        }
    }
    let mut keys: Vec<&str> = rows.keys().copied().collect();
    keys.sort_by(|a, b| natural(a).cmp(&natural(b)));
    keys.iter()
        .map(|k| {
            let r = &rows[k];
            let pick = |names: &[&str]| {
                names
                    .iter()
                    .find_map(|n| r.get(n).filter(|v| !v.is_empty()))
                    .map(|v| v.to_string())
                    .unwrap_or_default()
            };
            Host {
                name: pick(&["HostName", "X_HostName"]),
                ip: pick(&["IPAddress"]),
                mac: pick(&["MACAddress", "PhysAddress"]),
                iface: pick(&["InterfaceType", "Layer1Interface"]),
                active: Some(pick(&["Active"]).to_ascii_lowercase())
                    .filter(|v| !v.is_empty())
                    .map(|v| matches!(v.as_str(), "1" | "true")),
            }
        })
        .collect()
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Client {
    pub name: String,
    pub ip: String,
    pub mac: String,
    /// `wifi`, `lan`, atau kosong bila modem tidak menyebutkannya.
    pub link: &'static str,
    /// Nomor dan nama WiFi tempat perangkat tersambung.
    pub wifi: String,
    pub ssid: String,
    pub signal: String,
    pub snr: String,
    pub rate: String,
    pub mode: String,
}

/// Perangkat yang sedang tersambung: tabel WiFi digabung dengan daftar host lewat MAC, karena nama
/// hanya ada di host dan sinyal hanya ada di WiFi.
pub fn clients(ps: &Params) -> Vec<Client> {
    let key = |m: &str| -> String {
        m.chars()
            .filter(char::is_ascii_hexdigit)
            .map(|c| c.to_ascii_uppercase())
            .collect()
    };
    let hosts = hosts(ps);
    let radio = wifi_clients(ps);
    let mut out: Vec<Client> = radio
        .iter()
        .map(|c| {
            let h = hosts.iter().find(|h| key(&h.mac) == key(&c.mac));
            Client {
                name: h
                    .map(|h| h.name.clone())
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| c.name.clone()),
                ip: Some(c.ip.clone())
                    .filter(|v| !v.is_empty())
                    .or_else(|| h.map(|h| h.ip.clone()))
                    .unwrap_or_default(),
                mac: c.mac.clone(),
                link: "wifi",
                wifi: c.wifi.clone(),
                ssid: c.ssid.clone(),
                signal: c.signal.clone(),
                snr: c.snr.clone(),
                rate: c.rate.clone(),
                mode: c.mode.clone(),
            }
        })
        .collect();
    for h in &hosts {
        if h.active == Some(false)
            || (h.mac.is_empty() && h.ip.is_empty())
            || radio.iter().any(|c| key(&c.mac) == key(&h.mac))
        {
            continue;
        }
        let low = h.iface.to_ascii_lowercase();
        let number = h
            .iface
            .split_once("WLANConfiguration.")
            .map(|(_, n)| n.trim_end_matches('.').to_string())
            .unwrap_or_default();
        out.push(Client {
            name: h.name.clone(),
            ip: h.ip.clone(),
            mac: h.mac.clone(),
            link: match () {
                _ if !number.is_empty() || low.contains("802.11") || low.contains("wi") => "wifi",
                _ if low.contains("ethernet") => "lan",
                _ => "",
            },
            ssid: ps
                .get(&format!(
                    "InternetGatewayDevice.LANDevice.1.WLANConfiguration.{number}.SSID"
                ))
                .map(|p| p.value.clone())
                .unwrap_or_default(),
            wifi: number,
            signal: String::new(),
            snr: String::new(),
            rate: String::new(),
            mode: String::new(),
        });
    }
    out
}

/// Validasi nilai baru menurut jenis parameter. `Ok` = teks yang dikirim ke modem.
pub fn validate(f: &Field, raw: &str) -> Result<String, String> {
    let leaf = f.name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let label = &f.label;
    // Nilai vendor di luar standar tetap boleh bila memang itu yang sedang dipakai modem.
    if !f.options.is_empty() && !f.options.contains(&raw) && raw != f.value {
        return Err(format!(
            "{label}: pilih salah satu dari {}",
            f.options.join(", ")
        ));
    }
    match f.kind {
        "bool" => match raw.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "on" => Ok("true".into()),
            "false" | "0" | "off" => Ok("false".into()),
            _ => Err(format!("{label}: harus true/false")),
        },
        "number" => {
            let n: i64 = raw
                .trim()
                .parse()
                .map_err(|_| format!("{label}: harus angka"))?;
            let range = match leaf.as_str() {
                _ if label == "VLANID" => Some((0, 4094)),
                _ if label == "8021p" => Some((0, 7)),
                "maxmtusize" | "maxmrusize" => Some((576, 1540)),
                "channel" => Some((0, 196)),
                "periodicinforminterval" => Some((30, 604_800)),
                // -1 = otomatis (TR-181); selain itu persen.
                "transmitpower" => Some((-1, 100)),
                _ => None,
            };
            if let Some((lo, hi)) = range
                && !(lo..=hi).contains(&n)
            {
                return Err(format!("{label}: di luar rentang {lo}–{hi}"));
            }
            if f.xsd.starts_with("unsigned") && n < 0 {
                return Err(format!("{label}: tidak boleh negatif"));
            }
            Ok(n.to_string())
        }
        _ => {
            if raw.is_empty() || raw.len() > 128 || raw.chars().any(char::is_control) {
                return Err(format!("{label}: 1–128 karakter"));
            }
            let range = match leaf.as_str() {
                "ssid" => Some((1, 32)),
                _ => None,
            };
            // WPA: 8–63 karakter, atau kunci mentah 64 digit heksadesimal.
            if matches!(leaf.as_str(), "keypassphrase" | "presharedkey")
                && !((8..=63).contains(&raw.len())
                    || (raw.len() == 64 && raw.bytes().all(|b| b.is_ascii_hexdigit())))
            {
                return Err(format!("{label}: 8–63 karakter"));
            }
            if let Some((lo, hi)) = range
                && !(lo..=hi).contains(&raw.len())
            {
                return Err(format!("{label}: {lo}–{hi} karakter"));
            }
            Ok(raw.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(value: &str, secret: bool) -> Param {
        Param {
            value: value.into(),
            xsd_type: "xsd:string".into(),
            writable: None,
            secret,
        }
    }

    #[test]
    fn wifi_password_is_one_write_only_field() {
        let base = "InternetGatewayDevice.LANDevice.1.WLANConfiguration.1.";
        let ps: Params = [
            (format!("{base}SSID"), p("Budi", false)),
            (format!("{base}KeyPassphrase"), p("", true)),
            (format!("{base}PreSharedKey.1.KeyPassphrase"), p("", true)),
            (format!("{base}PreSharedKey.1.PreSharedKey"), p("", true)),
        ]
        .into();
        let s = build("tr098", &ps);
        let wifi = &s[0].fields;
        assert_eq!(wifi.len(), 2);
        assert!(wifi[1].secret && wifi[1].value.is_empty());
        assert_eq!(wifi[1].also, [format!("{base}KeyPassphrase")]);
        assert!(validate(&wifi[1], "pendek").is_err());
        assert!(validate(&wifi[0], "Nama Baru").is_ok());
    }

    #[test]
    fn clients_join_wifi_and_hosts_by_mac() {
        let lan = "InternetGatewayDevice.LANDevice.1.";
        let mut ps = Params::new();
        let mut put = |k: &str, v: &str| {
            ps.insert(format!("{lan}{k}"), p(v, false));
        };
        put("WLANConfiguration.1.SSID", "Rumah");
        put("WLANConfiguration.5.SSID", "Rumah-5G");
        let w = "WLANConfiguration.1.AssociatedDevice.1.";
        put(
            &format!("{w}AssociatedDeviceMACAddress"),
            "aa:bb:cc:00:11:22",
        );
        put(&format!("{w}X_HW_RSSI"), "-48");
        for (n, mac, name, iface, active) in [
            (1, "AA-BB-CC-00-11-22", "hp-budi", "802.11", "1"),
            (2, "AA:BB:CC:00:11:33", "laptop", "Ethernet", "1"),
            (3, "AA:BB:CC:00:11:44", "sudah-pergi", "802.11", "0"),
            (
                4,
                "AA:BB:CC:00:11:55",
                "tv",
                "InternetGatewayDevice.LANDevice.1.WLANConfiguration.5",
                "",
            ),
        ] {
            let h = format!("Hosts.Host.{n}.");
            put(&format!("{h}MACAddress"), mac);
            put(&format!("{h}HostName"), name);
            put(&format!("{h}IPAddress"), &format!("192.168.1.{n}"));
            put(&format!("{h}InterfaceType"), iface);
            put(&format!("{h}Active"), active);
        }
        let c = clients(&ps);
        let got: Vec<_> = c
            .iter()
            .map(|c| (c.name.as_str(), c.link, c.ssid.as_str(), c.signal.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                ("hp-budi", "wifi", "Rumah", "-48"),
                ("laptop", "lan", "", ""),
                ("tv", "wifi", "Rumah-5G", ""),
            ]
        );
        assert_eq!(c[0].ip, "192.168.1.1");
    }

    #[test]
    fn vendor_wan_fields_and_management_vlan_is_read_only() {
        let wan = "InternetGatewayDevice.WANDevice.1.WANConnectionDevice.";
        let ps: Params = [
            ("1.WANIPConnection.1.Name", "1_TR069_R_VID_10"),
            ("1.WANIPConnection.1.X_HW_VLAN", "10"),
            ("1.WANIPConnection.1.Enable", "1"),
            ("2.WANPPPConnection.1.Name", "2_INTERNET_R_VID_30"),
            ("2.WANPPPConnection.1.X_HW_VLAN", "30"),
            ("2.WANPPPConnection.1.X_HW_VlanMux8021p", "0"),
            ("2.X_CT-COM_WANGponLinkConfig.Mode", "2"),
        ]
        .into_iter()
        .map(|(k, v)| (format!("{wan}{k}"), p(v, false)))
        .collect();
        let s = build("tr098", &ps);
        let vlan = |i: usize| s[i].fields.iter().find(|f| f.label == "VLANID").unwrap();
        assert_eq!(s[1].title.as_deref(), Some("2_INTERNET_R_VID_30"));
        assert!(!vlan(0).editable);
        assert!(
            !s[0]
                .fields
                .iter()
                .any(|f| f.label == "Enable" && f.editable)
        );
        assert!(vlan(1).editable);
        assert!(validate(vlan(1), "4095").is_err());
        let prio = s[1].fields.iter().find(|f| f.label == "8021p").unwrap();
        assert!(validate(prio, "8").is_err());
        assert_eq!(s[2].fields[0].label, "Mode");
    }

    #[test]
    fn wifi_security_channel_power_and_clients() {
        let base = "InternetGatewayDevice.LANDevice.1.WLANConfiguration.5.";
        let ps: Params = [
            (format!("{base}SSID"), p("Budi-5G", false)),
            (format!("{base}BeaconType"), p("11i", false)),
            (format!("{base}Channel"), p("36", false)),
            (format!("{base}TransmitPower"), p("100", false)),
            (format!("{base}KeyPassphrase"), p("", true)),
            (
                format!("{base}AssociatedDevice.1.AssociatedDeviceMACAddress"),
                p("AA:BB:CC:00:11:22", false),
            ),
            (
                format!("{base}AssociatedDevice.1.X_FH_RSSI"),
                p("-55", false),
            ),
        ]
        .into();
        let s = build("tr098", &ps);
        assert_eq!(s[0].title.as_deref(), Some("WiFi 5 · 5 GHz"));
        let f = |n: &str| s[0].fields.iter().find(|f| f.label == n).unwrap();
        assert!(f("BeaconType").editable);
        assert!(validate(f("BeaconType"), "WPAand11i").is_ok());
        assert!(validate(f("BeaconType"), "apa-saja").is_err());
        assert!(validate(f("TransmitPower"), "101").is_err());
        assert!(validate(f("KeyPassphrase"), &"a".repeat(64)).is_ok());
        assert!(validate(f("KeyPassphrase"), &"z".repeat(64)).is_err());
        let c = wifi_clients(&ps);
        assert_eq!(
            (c[0].ssid.as_str(), c[0].signal.as_str()),
            ("Budi-5G", "-55")
        );
    }

    #[test]
    fn extra_vendor_spellings_are_read() {
        let w = "InternetGatewayDevice.LANDevice.1.WLANConfiguration.1.AssociatedDevice.1.";
        let web = "InternetGatewayDevice.X_TDTC_UserInterface.X_TDTC_WebUserInfo.";
        let ps: Params = [
            (format!("{w}X_ZTE-COM_MAC"), "aa:bb:cc:00:11:22"),
            (format!("{w}X_ZTE-COM_Name"), "hp-budi"),
            (format!("{w}X_ZTE-COM_RXRate"), "72"),
            (format!("{w}X_ZTE-COM_ClientStandard"), "n"),
            (format!("{web}AdminName"), "admin"),
            (format!("{web}AdminPassword"), "x"),
        ]
        .into_iter()
        .map(|(k, v)| (k, p(v, false)))
        .collect();
        let c = wifi_clients(&ps);
        assert_eq!(
            (c[0].name.as_str(), c[0].rate.as_str(), c[0].mode.as_str()),
            ("hp-budi", "72", "n")
        );
        let admin = build("tr098", &ps);
        assert!(admin.iter().any(|s| s.section == "admin" && s.base == web));
    }

    #[test]
    fn acs_url_is_never_editable() {
        let ps: Params = [(
            "InternetGatewayDevice.ManagementServer.URL".to_string(),
            p("x", false),
        )]
        .into();
        assert!(build("tr098", &ps).is_empty());
    }
}
