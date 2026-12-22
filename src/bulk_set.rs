//! Aksi massal yang menulis parameter: mode uplink Huawei, URL ACS, dan akun web modem.
//! Modul ini hanya menyusun rencana per modem; pembuatan tugasnya di `bulk`.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::automation::{Automation, Res};
use crate::cwmp::model::ParamValue;
use crate::provision::{SUPER_PATHS, USER_PATHS};

const IGD: &str = "InternetGatewayDevice.";
/// Port uplink Huawei; nilainya dari halaman Port Uplink genieacs-multitab.
const UPLINK: &str = "InternetGatewayDevice.DeviceInfo.X_HW_UpPortMode";
const ACCESS: &str = "InternetGatewayDevice.WANDevice.1.WANCommonInterfaceConfig.WANAccessType";
/// Akun super CT-COM lama: hanya kata sandi, tanpa nama pengguna.
const CT_SUPER: &str = "DeviceInfo.X_CT-COM_TeleComAccount.Password";
const HUAWEI_USER: &str = "UserInterface.X_HW_WebUserInfo.1.";
const HUAWEI_SUPER: &str = "UserInterface.X_HW_WebUserInfo.2.";
pub const CONFIRM_UPLINK: &str = "UBAH";
pub const CONFIRM_ACS: &str = "PINDAH";

#[derive(Default, Deserialize)]
pub struct Input {
    #[serde(default)]
    mode: i64,
    #[serde(default)]
    url: String,
    #[serde(default)]
    role: String,
    #[serde(default)]
    username: String,
    #[serde(default)]
    password: String,
}

/// Perubahan yang sudah divalidasi. Sengaja tanpa `Debug`: berisi kata sandi.
pub enum Change {
    Uplink(i64),
    AcsUrl {
        url: String,
        username: String,
        password: String,
    },
    WebAccount {
        super_admin: bool,
        username: String,
        password: String,
    },
}

/// Modem target beserta yang dibutuhkan untuk menyusun parameter.
pub struct Device {
    pub id: i64,
    pub manufacturer: String,
    pub tr181: bool,
}

/// Parameter tersimpan sebuah modem: path ke (nilai, tipe, bisa ditulis).
pub type Known = BTreeMap<String, (String, String, bool)>;

/// Hasil untuk satu modem: parameter yang dikirim, atau alasan dilewati.
pub type Plan = Result<Vec<ParamValue>, &'static str>;

#[derive(Default)]
pub struct Review {
    pub warnings: Vec<String>,
    /// Kata yang harus diketik sebelum dijalankan.
    pub confirm: Option<&'static str>,
}

pub fn valid_acs_url(url: &str) -> bool {
    url.len() <= 200
        && !url.contains(char::is_whitespace)
        && !url.contains('@')
        && ["http://", "https://"]
            .iter()
            .any(|p| url.strip_prefix(p).is_some_and(|h| !h.is_empty()))
}

fn mode_name(mode: i64) -> &'static str {
    match mode {
        1 => "GPON",
        2 => "EPON",
        _ => "Auto",
    }
}

fn credential(value: &str, max: usize, what: &str) -> Result<(), String> {
    if value.chars().count() > max || value.chars().any(char::is_control) {
        return Err(format!("{what} maksimal {max} karakter"));
    }
    Ok(())
}

impl Change {
    /// `None` bila `action` bukan aksi yang menulis parameter.
    pub fn parse(action: &str, i: Input) -> Option<Result<Self, String>> {
        let username = i.username.trim().to_string();
        let checked = credential(&username, 64, "nama pengguna")
            .and_then(|()| credential(&i.password, 128, "kata sandi"));
        let change = match action {
            "uplink" if matches!(i.mode, 1 | 2 | 4) => Ok(Self::Uplink(i.mode)),
            "uplink" => Err("pilih mode uplink: GPON, EPON, atau Auto".to_string()),
            "acs_url" if valid_acs_url(i.url.trim()) => Ok(Self::AcsUrl {
                url: i.url.trim().to_string(),
                username,
                password: i.password,
            }),
            "acs_url" => Err("URL ACS harus http(s)://host[:port]".to_string()),
            "web_account" if !matches!(i.role.as_str(), "super" | "user") => {
                Err("pilih akun: super admin atau pengguna biasa".to_string())
            }
            "web_account" if username.is_empty() && i.password.is_empty() => {
                Err("isi nama pengguna atau kata sandi baru".to_string())
            }
            "web_account" => Ok(Self::WebAccount {
                super_admin: i.role == "super",
                username,
                password: i.password,
            }),
            _ => return None,
        };
        Some(checked.and(change))
    }

    pub fn huawei_only(&self) -> bool {
        matches!(self, Self::Uplink(_))
    }

    pub fn has_password(&self) -> bool {
        match self {
            Self::Uplink(_) => false,
            Self::AcsUrl { password, .. } | Self::WebAccount { password, .. } => {
                !password.is_empty()
            }
        }
    }

    /// Nama riwayat. Tidak pernah memuat kata sandi.
    pub fn label(&self) -> String {
        match self {
            Self::Uplink(m) => format!("Mode uplink {}", mode_name(*m)),
            Self::AcsUrl { url, .. } => format!("Pindah ACS ke {url}"),
            Self::WebAccount { super_admin, .. } => {
                let who = if *super_admin {
                    "super admin"
                } else {
                    "pengguna biasa"
                };
                format!("Akun web {who}")
            }
        }
    }

    fn pairs(super_admin: bool) -> &'static [(&'static str, &'static str)] {
        if super_admin { SUPER_PATHS } else { USER_PATHS }
    }

    /// Path yang perlu dibaca dari database untuk menyusun rencana.
    fn paths(&self) -> Vec<String> {
        match self {
            Self::Uplink(_) => vec![UPLINK.into(), ACCESS.into()],
            Self::AcsUrl { .. } => Vec::new(),
            Self::WebAccount { super_admin, .. } => Self::pairs(*super_admin)
                .iter()
                .flat_map(|(u, p)| [*u, *p])
                .chain(super_admin.then_some(CT_SUPER))
                .map(|p| format!("{IGD}{p}"))
                .collect(),
        }
    }

    pub async fn known(&self, a: &Automation, devices: &[Device]) -> Res<BTreeMap<i64, Known>> {
        let mut out: BTreeMap<i64, Known> = devices.iter().map(|d| (d.id, Known::new())).collect();
        let paths = self.paths();
        if paths.is_empty() {
            return Ok(out);
        }
        for (id, path, found) in a.params_named(&paths).await? {
            if let Some(k) = out.get_mut(&id) {
                k.insert(path, found);
            }
        }
        Ok(out)
    }

    pub fn plan(&self, d: &Device, known: &Known) -> Plan {
        let param = |name: String, value: &str, xsd: &str| ParamValue {
            name,
            value: value.to_string(),
            xsd_type: xsd.to_string(),
        };
        match self {
            Self::Uplink(_) if d.tr181 => Err("modem tidak memakai model data TR-098"),
            Self::Uplink(mode) => {
                let xsd = match known.get(UPLINK) {
                    Some((_, _, false)) => return Err("modem melaporkan mode uplink hanya-baca"),
                    Some((_, t, _)) if !t.is_empty() => crate::devconfig::xsd_of(t),
                    _ => "unsignedInt",
                };
                Ok(vec![param(UPLINK.into(), &mode.to_string(), xsd)])
            }
            Self::AcsUrl {
                url,
                username,
                password,
            } => {
                let root = if d.tr181 { "Device." } else { IGD };
                let fields = [("URL", url), ("Username", username), ("Password", password)];
                Ok(fields
                    .into_iter()
                    .filter(|(_, v)| !v.is_empty())
                    .map(|(leaf, v)| param(format!("{root}ManagementServer.{leaf}"), v, "string"))
                    .collect())
            }
            Self::WebAccount {
                super_admin,
                username,
                password,
            } => {
                let mut out: Vec<ParamValue> = Vec::new();
                let mut add = |path: String, value: &str| {
                    if !value.is_empty() && known.get(&path).is_some_and(|k| k.2) {
                        out.push(param(path, value, "string"));
                    }
                };
                for (user, pass) in Self::pairs(*super_admin) {
                    add(format!("{IGD}{user}"), username);
                    add(format!("{IGD}{pass}"), password);
                }
                if *super_admin {
                    add(format!("{IGD}{CT_SUPER}"), password);
                }
                // Huawei hanya punya satu jalur, jadi bisa dikirim walau belum pernah terbaca.
                if out.is_empty() && known.is_empty() && !d.tr181 && is_huawei(&d.manufacturer) {
                    let base = if *super_admin {
                        HUAWEI_SUPER
                    } else {
                        HUAWEI_USER
                    };
                    for (leaf, value) in [("UserName", username), ("Password", password)] {
                        if !value.is_empty() {
                            out.push(param(format!("{IGD}{base}{leaf}"), value, "string"));
                        }
                    }
                }
                if out.is_empty() {
                    Err(
                        "akun web modem ini belum terbaca; jalankan Ambil parameter dulu, lalu ulangi",
                    )
                } else {
                    Ok(out)
                }
            }
        }
    }

    /// Peringatan dan konfirmasi sebelum dijalankan.
    pub async fn review(
        &self,
        a: &Automation,
        devices: &[Device],
        known: &BTreeMap<i64, Known>,
    ) -> Res<Review> {
        let mut r = Review::default();
        let skipped = devices
            .iter()
            .filter(|d| known.get(&d.id).is_none_or(|k| self.plan(d, k).is_err()))
            .count();
        if skipped > 0 {
            r.warnings.push(format!(
                "{skipped} modem akan dilewati karena parameternya belum terbaca atau tidak bisa ditulis."
            ));
        }
        match self {
            Self::Uplink(mode) => {
                r.warnings
                    .push("Mode baru berlaku setelah modem di-reboot. Reboot tidak otomatis.".into());
                let risky = known.values().filter(|k| risky(*mode, k)).count();
                if risky > 0 {
                    r.warnings.push(format!(
                        "{risky} modem tidak sedang memakai {} atau link-nya belum diketahui. Bila OLT-nya tidak cocok, modem putus setelah reboot dan hanya bisa dipulihkan di lokasi.",
                        mode_name(*mode)
                    ));
                    r.confirm = Some(CONFIRM_UPLINK);
                }
            }
            Self::AcsUrl { url, .. } => {
                r.confirm = Some(CONFIRM_ACS);
                let own = a.setting("acs_url").await?.unwrap_or_default();
                if own.trim_end_matches('/') != url.trim_end_matches('/') {
                    r.warnings.push(
                        "Modem akan melapor ke server baru dan tidak lagi bisa diatur dari sini. Pastikan alamatnya terjangkau dari modem.".into(),
                    );
                }
            }
            Self::WebAccount { .. } => r.warnings.push(
                "Sebagian modem menolak kata sandi yang terlalu sederhana; hasilnya tampil di riwayat.".into(),
            ),
        }
        let leaf = match self {
            Self::Uplink(_) => "X_HW_UpPortMode",
            Self::AcsUrl { .. } => "ManagementServer.URL",
            Self::WebAccount { .. } => "WebUserInfo",
        };
        for rule in a.rules().await? {
            let writes = rule.enabled
                && rule.mode == "apply"
                && rule.def.params.iter().any(|p| p.path.contains(leaf));
            if writes {
                r.warnings.push(format!(
                    "Aturan provision \"{}\" aktif dan mengatur parameter yang sama, jadi bisa mengembalikan nilainya.",
                    rule.name
                ));
            }
        }
        Ok(r)
    }
}

pub fn is_huawei(manufacturer: &str) -> bool {
    manufacturer.to_lowercase().contains("huawei")
}

/// Mode tujuan tidak cocok dengan link yang sekarang aktif, atau link tidak diketahui.
fn risky(mode: i64, known: &Known) -> bool {
    let link = known
        .get(ACCESS)
        .map(|k| k.0.to_uppercase())
        .unwrap_or_default();
    match mode {
        1 => !link.contains("GPON"),
        2 => !link.contains("EPON"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(maker: &str, tr181: bool) -> Device {
        Device {
            id: 1,
            manufacturer: maker.into(),
            tr181,
        }
    }
    fn known(list: &[(&str, &str, bool)]) -> Known {
        list.iter()
            .map(|(p, v, w)| (format!("{IGD}{p}"), (v.to_string(), String::new(), *w)))
            .collect()
    }
    fn parse(action: &str, body: serde_json::Value) -> Result<Change, String> {
        Change::parse(action, serde_json::from_value(body).unwrap()).unwrap()
    }
    fn names(p: Plan) -> Vec<String> {
        p.unwrap().into_iter().map(|p| p.name).collect()
    }

    #[test]
    fn uplink_only_takes_documented_modes_and_flags_mismatch() {
        assert!(parse("uplink", serde_json::json!({ "mode": 3 })).is_err());
        let c = parse("uplink", serde_json::json!({ "mode": 2 }))
            .ok()
            .unwrap();
        let p = c.plan(&dev("Huawei", false), &Known::new()).unwrap();
        assert_eq!(
            (
                p[0].name.as_str(),
                p[0].value.as_str(),
                p[0].xsd_type.as_str()
            ),
            (UPLINK, "2", "unsignedInt")
        );
        let ro = known(&[("DeviceInfo.X_HW_UpPortMode", "1", false)]);
        assert!(c.plan(&dev("Huawei", false), &ro).is_err());

        let access = "WANDevice.1.WANCommonInterfaceConfig.WANAccessType";
        let gpon = known(&[(access, "X_HW_GPON", true)]);
        assert!(!risky(1, &gpon) && risky(2, &gpon) && !risky(4, &gpon));
        assert!(risky(1, &Known::new()));
    }

    #[test]
    fn acs_url_follows_the_data_model_and_keeps_empty_credentials() {
        assert!(parse("acs_url", serde_json::json!({ "url": "10.0.0.1:7547" })).is_err());
        let c = parse(
            "acs_url",
            serde_json::json!({ "url": "http://10.0.0.1:7547/" }),
        )
        .ok()
        .unwrap();
        assert_eq!(
            names(c.plan(&dev("ZTE", true), &Known::new())),
            ["Device.ManagementServer.URL"]
        );
    }

    #[test]
    fn web_account_writes_only_reported_paths() {
        let secret = ["uji", "akun"].join("-");
        let body = serde_json::json!({ "role": "super", "username": "admin", "password": secret });
        let c = parse("web_account", body).ok().unwrap();
        assert!(c.has_password() && !c.label().contains(&secret));
        let zte = known(&[
            (
                "UserInterface.X_ZTE-COM_WebUserInfo.AdminName",
                "admin",
                true,
            ),
            (
                "UserInterface.X_ZTE-COM_WebUserInfo.AdminPassword",
                "",
                true,
            ),
        ]);
        assert_eq!(names(c.plan(&dev("ZTE", false), &zte)).len(), 2);
        assert!(c.plan(&dev("ZTE", false), &Known::new()).is_err());
        assert_eq!(
            names(c.plan(&dev("Huawei Technologies Co., Ltd", false), &Known::new()))[0],
            "InternetGatewayDevice.UserInterface.X_HW_WebUserInfo.2.UserName"
        );
        assert!(parse("web_account", serde_json::json!({ "role": "super" })).is_err());
    }
}
