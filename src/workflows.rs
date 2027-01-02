//! Workflow yang membuat OBJEK di modem, dipindahkan dari `acs_workflows.py` Salfanet NMS:
//! `nokia_pppoe`, `fh_acl_rules`, `zte_http_wan`. Cara kerja = rekonsiliasi: tiap putaran membaca kondisi
//! modem, menentukan SATU langkah (tulis / tambah objek / baca ulang), lalu menunggu tugasnya selesai.
//! Aman diulang (tidak menumpuk objek), dibatasi 24 langkah dan 30 menit.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{Row, any::AnyRow};

use crate::automation::{Automation, Res};
use crate::cwmp::model::{AcsRequest, ParamValue};
use crate::provision::same;
use crate::tasks::NewTask;

pub const KINDS: &[&str] = &[
    "nokia_pppoe",
    "fh_acl_rules",
    "zte_http_wan",
    "port_forward",
    "add_wan",
    "web_wan_open",
    "web_wan_close",
];
/// Jenis tanpa argumen, boleh dipakai aksi preset.
pub const PRESET_KINDS: &[&str] = &["fh_acl_rules", "zte_http_wan"];
const MAX_STEPS: i64 = 24;
const MAX_AGE_SECS: u64 = 30 * 60;
const COOLDOWN_SECS: u64 = 24 * 3600;
const CYCLE_LIMIT: usize = 20;
const BY: &str = "acs-workflow";
const WCD: &str = "InternetGatewayDevice.WANDevice.1.WANConnectionDevice.";
const FH_ACL: &str = "InternetGatewayDevice.X_FH_ACL.";
const FH_RULES: &str = "InternetGatewayDevice.X_FH_ACL.Rule.";
const ZTE_FW: &str = "InternetGatewayDevice.Firewall.X_ZTE-COM_ServiceControl.";
const ZTE_SC: &str = "InternetGatewayDevice.Firewall.X_ZTE-COM_ServiceControl.IPV4ServiceControl.";

pub type Params = BTreeMap<String, (String, bool)>;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Args {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vlan: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(default)]
    pub has_password: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_port: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub internal_port: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocol: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// `add_wan`: `pppoe`, `dhcp`, atau `bridge`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wan: Option<crate::wan::Options>,
}

/// Ingatan antar-langkah.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Memo {
    #[serde(default)]
    pub(crate) adds: u32,
    #[serde(default)]
    pub(crate) adds_ppp: u32,
    #[serde(default)]
    pub(crate) pw_set: bool,
    #[serde(default)]
    pub(crate) probed: bool,
    /// WANConnectionDevice yang sedang diisi `add_wan`.
    #[serde(default)]
    pub(crate) device: Option<u32>,
    /// WANConnectionDevice yang sudah ada sebelum `add_wan` menambah yang baru.
    #[serde(default)]
    pub(crate) before: Vec<u32>,
    #[serde(default)]
    pub(crate) sets: u32,
    /// Pelengkap `add_wan`: indeks berikutnya, yang sedang dicoba, dan yang dilewati.
    #[serde(default)]
    pub(crate) extra: usize,
    #[serde(default)]
    pub(crate) trying: Option<String>,
    #[serde(default)]
    pub(crate) skipped: Vec<String>,
    /// Path yang harus dibaca ulang sebelum memutuskan langkah berikutnya.
    #[serde(default)]
    refresh: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub enum Step {
    /// (path, nilai, tipe); nilai `None` = rahasia workflow.
    Set(Vec<(String, Option<String>, &'static str)>, String),
    Add(String, String),
    Refresh(Vec<String>, String),
    Done(String),
    Fail(String),
}

fn value<'a>(p: &'a Params, path: &str) -> Option<&'a str> {
    p.get(path).map(|v| v.0.as_str())
}

fn int(v: Option<&str>) -> Option<i64> {
    v.and_then(|s| s.trim().parse().ok())
}

fn truthy(v: Option<&str>) -> bool {
    v.is_some_and(|s| matches!(s.trim().to_ascii_lowercase().as_str(), "1" | "true"))
}

/// `{indeks: nilai}` untuk `table<N>.leaf`.
fn rows<'a>(p: &'a Params, table: &str, leaf: &str) -> BTreeMap<u32, &'a str> {
    p.iter()
        .filter_map(|(k, (v, _))| {
            let (idx, rest) = k.strip_prefix(table)?.split_once('.')?;
            (rest == leaf).then_some(())?;
            Some((idx.parse().ok()?, v.as_str()))
        })
        .collect()
}

/// Item yang nilainya belum sesuai.
fn diff(
    p: &Params,
    items: &[(String, &str, &'static str)],
) -> Vec<(String, Option<String>, &'static str)> {
    items
        .iter()
        .filter(|(path, want, typ)| !value(p, path).is_some_and(|cur| same(cur, want, typ)))
        .map(|(path, want, typ)| (path.clone(), Some(want.to_string()), *typ))
        .collect()
}

fn set(items: &[(String, &str, &'static str)], note: impl Into<String>) -> Step {
    Step::Set(
        items
            .iter()
            .map(|(p, v, t)| (p.clone(), Some(v.to_string()), *t))
            .collect(),
        note.into(),
    )
}

fn plan_nokia(manufacturer: &str, p: &Params, args: &Args, memo: &mut Memo) -> Step {
    if !manufacturer.eq_ignore_ascii_case("ALCL") {
        return Step::Done("bukan Nokia/ALCL, tidak berlaku".into());
    }
    let (Some(vlan), Some(user)) = (args.vlan, args.username.as_deref()) else {
        return Step::Fail("VLAN atau nama pengguna kosong".into());
    };
    let vlan = i64::from(vlan);
    if !p.keys().any(|k| k.starts_with(WCD)) {
        if memo.probed {
            return Step::Fail("data WAN tidak dilaporkan modem".into());
        }
        memo.probed = true;
        return Step::Refresh(vec![WCD.into()], "ambil data WAN".into());
    }
    let vlans = rows(p, WCD, "X_CT-COM_WANGponLinkConfig.VLANIDMark");
    let idle = |i: u32| {
        int(value(
            p,
            &format!("{WCD}{i}.WANPPPConnectionNumberOfEntries"),
        )) == Some(0)
            && int(value(
                p,
                &format!("{WCD}{i}.WANIPConnectionNumberOfEntries"),
            )) == Some(0)
    };
    let found = vlans
        .iter()
        .find(|(_, v)| int(Some(v)) == Some(vlan))
        .or_else(|| {
            vlans
                .iter()
                .find(|(i, v)| int(Some(v)) == Some(0) && idle(**i))
        })
        .map(|(i, _)| *i);
    let Some(idx) = found else {
        if memo.adds >= 1 {
            return Step::Fail("WANConnectionDevice baru tidak muncul setelah ditambah".into());
        }
        memo.adds += 1;
        return Step::Add(WCD.into(), "tambah WANConnectionDevice".into());
    };
    let link = format!("{WCD}{idx}.X_CT-COM_WANGponLinkConfig.");
    // Mode tagged dulu, baru VLAN.
    if !(truthy(value(p, &format!("{link}Enable")))
        && int(value(p, &format!("{link}Mode"))) == Some(2))
    {
        return set(
            &[
                (format!("{link}Enable"), "true", "boolean"),
                (format!("{link}Mode"), "2", "unsignedInt"),
            ],
            "aktifkan link, mode tagged",
        );
    }
    if int(value(p, &format!("{link}VLANIDMark"))) != Some(vlan) {
        return Step::Set(
            vec![(
                format!("{link}VLANIDMark"),
                Some(vlan.to_string()),
                "unsignedInt",
            )],
            format!("set VLAN {vlan}"),
        );
    }
    let ppp = format!("{WCD}{idx}.WANPPPConnection.");
    let first = p
        .keys()
        .filter_map(|k| k.strip_prefix(&ppp)?.split_once('.')?.0.parse::<u32>().ok())
        .min();
    let Some(n) = first else {
        if memo.adds_ppp >= 1 {
            return Step::Fail("WANPPPConnection baru tidak muncul setelah ditambah".into());
        }
        memo.adds_ppp += 1;
        return Step::Add(ppp, "tambah WANPPPConnection".into());
    };
    let c = format!("{ppp}{n}.");
    let mut want = vec![
        (format!("{c}Enable"), "true", "boolean"),
        (format!("{c}ConnectionType"), "IP_Routed", "string"),
        (format!("{c}NATEnabled"), "true", "boolean"),
        (format!("{c}Username"), user, "string"),
    ];
    if p.contains_key(&format!("{c}X_D0542D_ServiceList")) {
        want.push((format!("{c}X_D0542D_ServiceList"), "INTERNET", "string"));
    }
    let todo = diff(p, &want);
    if !todo.is_empty() {
        return Step::Set(todo, "set parameter PPPoE".into());
    }
    if args.has_password && !memo.pw_set {
        memo.pw_set = true;
        return Step::Set(
            vec![(format!("{c}Password"), None, "string")],
            "set kata sandi PPPoE".into(),
        );
    }
    Step::Done(format!("WAN PPPoE siap (WCD {idx}, VLAN {vlan})"))
}

fn plan_fh(manufacturer: &str, p: &Params, memo: &mut Memo) -> Step {
    let enable = format!("{FH_ACL}Enable");
    if !p.contains_key(&enable) {
        let m = manufacturer.to_ascii_lowercase();
        if !memo.probed && (m.contains("fiberhome") || m.starts_with("fh")) {
            memo.probed = true;
            return Step::Refresh(vec![FH_ACL.into()], "ambil tabel ACL".into());
        }
        return Step::Done("bukan FiberHome / tabel ACL tidak ada, tidak berlaku".into());
    }
    let dirs = rows(p, FH_RULES, "Direction");
    for want in ["1", "0"] {
        let Some((&have, _)) = dirs.iter().find(|(_, v)| **v == want) else {
            if let Some((&blank, _)) = dirs.iter().find(|(_, v)| v.is_empty()) {
                let r = format!("{FH_RULES}{blank}.");
                return set(
                    &[
                        (format!("{r}Direction"), want, "string"),
                        (format!("{r}Enable"), "1", "string"),
                        (format!("{r}Protocol"), "ALL", "string"),
                    ],
                    format!("isi aturan ACL Direction {want}"),
                );
            }
            if memo.adds >= 2 {
                return Step::Fail("aturan ACL baru tidak muncul setelah ditambah".into());
            }
            memo.adds += 1;
            return Step::Add(
                FH_RULES.into(),
                format!("tambah aturan ACL (Direction {want})"),
            );
        };
        let r = format!("{FH_RULES}{have}.");
        let todo = diff(
            p,
            &[
                (format!("{r}Enable"), "1", "string"),
                (format!("{r}Protocol"), "ALL", "string"),
            ],
        );
        if !todo.is_empty() {
            return Step::Set(todo, format!("rapikan aturan ACL Direction {want}"));
        }
    }
    Step::Done("aturan ACL FiberHome (Direction 1 & 0) siap".into())
}

fn plan_zte(manufacturer: &str, p: &Params, memo: &mut Memo) -> Step {
    if !manufacturer.eq_ignore_ascii_case("ZTE") {
        return Step::Done("bukan ZTE, tidak berlaku".into());
    }
    if !memo.probed && !p.keys().any(|k| k.starts_with(ZTE_FW)) {
        memo.probed = true;
        return Step::Refresh(vec![ZTE_FW.into()], "ambil aturan layanan".into());
    }
    let types = rows(p, ZTE_SC, "ServiceType");
    let ingress = rows(p, ZTE_SC, "Ingress");
    let ok = types
        .iter()
        .find(|(i, v)| **v == "HTTP" && ingress.get(i) == Some(&"WAN_ALL"))
        .map(|(i, _)| *i);
    let Some(ok) = ok else {
        let Some((&blank, _)) = types.iter().find(|(_, v)| v.is_empty()) else {
            if memo.adds >= 1 {
                return Step::Fail(
                    "aturan layanan baru tidak muncul (modem mungkin tidak mendukung)".into(),
                );
            }
            memo.adds += 1;
            return Step::Add(ZTE_SC.into(), "tambah aturan layanan HTTP dari WAN".into());
        };
        let r = format!("{ZTE_SC}{blank}.");
        return set(
            &[
                (format!("{r}ServiceType"), "HTTP", "string"),
                (format!("{r}Ingress"), "WAN_ALL", "string"),
                (format!("{r}Mode"), "Accept", "string"),
                (format!("{r}Enable"), "true", "boolean"),
            ],
            "isi aturan HTTP dari WAN",
        );
    };
    let r = format!("{ZTE_SC}{ok}.");
    let todo = diff(
        p,
        &[
            (format!("{r}Mode"), "Accept", "string"),
            (format!("{r}Enable"), "true", "boolean"),
        ],
    );
    if todo.is_empty() {
        Step::Done("aturan web ZTE dari WAN siap".into())
    } else {
        Step::Set(todo, "rapikan aturan HTTP".into())
    }
}

const FH_WEB: &str = "InternetGatewayDevice.X_FH_Remoteweblogin.";
const ZTE_ACL: &str = "InternetGatewayDevice.X_ZTE-COM_Security.AclServices.";

/// Satu aturan akses web dari WAN pada modem ZTE.
struct WebRule {
    path: String,
    on: bool,
    /// Hanya HTTP/HTTPS dan hanya dari WAN: aman dinyalakan atau dimatikan.
    pure: bool,
}

fn web_rules(p: &Params, table: &str, service: &str, from: &str) -> Vec<WebRule> {
    let tokens = |v: &str| -> Vec<String> {
        v.split(',')
            .map(|x| x.trim().to_ascii_uppercase())
            .filter(|x| !x.is_empty())
            .collect()
    };
    let web = |t: &String| t == "HTTP" || t == "HTTPS";
    let wan = |t: &String| t.contains("WAN");
    let sources = rows(p, table, from);
    rows(p, table, service)
        .into_iter()
        .filter_map(|(i, services)| {
            let services = tokens(services);
            let sources = tokens(sources.get(&i)?);
            let path = format!("{table}{i}.");
            let mode = value(p, &format!("{path}Mode")).unwrap_or_default();
            // Aturan penolak bukan pembuka akses; jangan disentuh.
            let allows = mode.is_empty() || mode.eq_ignore_ascii_case("Accept");
            (allows && services.iter().any(web) && sources.iter().any(wan)).then(|| WebRule {
                on: truthy(value(p, &format!("{path}Enable"))),
                pure: services.iter().all(web) && sources.iter().all(wan),
                path,
            })
        })
        .collect()
}

/// Buka atau tutup halaman web modem dari sisi WAN (ZTE, FiberHome). Hanya dijalankan manual.
fn plan_web(manufacturer: &str, p: &Params, open: bool, memo: &mut Memo) -> Step {
    let m = manufacturer.to_ascii_lowercase();
    let fh = m.contains("fiberhome") || m.starts_with("fh");
    if !fh && m != "zte" {
        return Step::Done("bukan ZTE/FiberHome, tidak berlaku".into());
    }
    // Selalu baca ulang dulu: jangan menyimpulkan "sudah tertutup" dari data lama.
    if !memo.probed {
        memo.probed = true;
        let mut read: Vec<String> = [FH_WEB, ZTE_ACL, ZTE_FW]
            .iter()
            .filter(|t| p.keys().any(|k| k.starts_with(**t)))
            .map(|t| t.to_string())
            .collect();
        if read.is_empty() {
            read.push(if fh { FH_WEB } else { ZTE_FW }.to_string());
        }
        return Step::Refresh(read, "baca aturan akses web".into());
    }
    if fh {
        let path = format!("{FH_WEB}webloginenable");
        // Bit 1 = web dari WAN; bit lain dipertahankan.
        let Some(now) = value(p, &path).and_then(|v| v.trim().parse::<u32>().ok()) else {
            return Step::Fail(
                "modem tidak melaporkan X_FH_Remoteweblogin; buka/tutup tidak didukung".into(),
            );
        };
        let want = if open { now | 1 } else { now & !1 };
        if want == now {
            return Step::Done(format!(
                "akses web dari WAN sudah {}",
                if open { "terbuka" } else { "tertutup" }
            ));
        }
        return Step::Set(
            vec![(path, Some(want.to_string()), "unsignedInt")],
            "ubah akses web dari WAN".into(),
        );
    }

    let mut rules = web_rules(p, ZTE_ACL, "Service", "INCName");
    let has_acl = p.keys().any(|k| k.starts_with(ZTE_ACL));
    rules.extend(web_rules(p, ZTE_SC, "ServiceType", "Ingress"));
    if open {
        if rules.iter().any(|r| r.pure && r.on) {
            return Step::Done("akses web dari WAN sudah terbuka".into());
        }
        if let Some(r) = rules.iter().find(|r| r.pure) {
            return set(
                &[(format!("{}Enable", r.path), "true", "boolean")],
                "nyalakan aturan web dari WAN",
            );
        }
        if has_acl {
            return Step::Fail(
                "belum ada aturan HTTP dari WAN; buat sekali di halaman web modem".into(),
            );
        }
        return plan_zte(manufacturer, p, memo);
    }
    let off: Vec<_> = rules
        .iter()
        .filter(|r| r.pure && r.on)
        .map(|r| (format!("{}Enable", r.path), "false", "boolean"))
        .collect();
    if !off.is_empty() {
        return set(&off, "matikan aturan web dari WAN");
    }
    if rules.iter().any(|r| !r.pure && r.on) {
        return Step::Fail(
            "ada aturan yang juga mengatur LAN atau layanan lain; tutup lewat halaman web modem"
                .into(),
        );
    }
    if !has_acl && !p.keys().any(|k| k.starts_with(ZTE_SC)) {
        return Step::Fail(
            "aturan akses tidak terbaca; jalankan \"Ambil semua parameter\" lalu coba lagi".into(),
        );
    }
    Step::Done("akses web dari WAN tertutup".into())
}

fn plan_port(p: &Params, args: &Args, memo: &mut Memo) -> Step {
    let (Some(base), Some(ext), Some(int_port), Some(client), Some(protocol)) = (
        args.base.as_deref(),
        args.external_port,
        args.internal_port,
        args.client.as_deref(),
        args.protocol.as_deref(),
    ) else {
        return Step::Fail("data port forwarding tidak lengkap".into());
    };
    let table = format!("{base}PortMapping.");
    let (enable, proto, description) = crate::portmap::leaves(base);
    let (ext, int_port) = (ext.to_string(), int_port.to_string());
    let externals = rows(p, &table, "ExternalPort");
    let protocols = rows(p, &table, proto);
    let clients = rows(p, &table, "InternalClient");
    let existing = externals
        .iter()
        .find(|(i, v)| {
            **v == ext
                && protocols
                    .get(i)
                    .is_some_and(|x| x.eq_ignore_ascii_case(protocol))
        })
        .map(|(i, _)| *i);
    let slot = existing.or_else(|| clients.iter().find(|(_, v)| v.is_empty()).map(|(i, _)| *i));
    let Some(n) = slot else {
        // Baca ulang koneksinya dulu (tabel kosong tidak bisa diminta langsung pada sebagian modem).
        if !memo.probed {
            memo.probed = true;
            return Step::Refresh(vec![base.to_string()], "ambil data port forwarding".into());
        }
        if memo.adds >= 1 {
            return Step::Fail("entri baru tidak muncul setelah ditambah".into());
        }
        memo.adds += 1;
        return Step::Add(table, "tambah entri port forwarding".into());
    };
    let r = format!("{table}{n}.");
    let note = args.description.as_deref().unwrap_or_default();
    let mut want = vec![
        (format!("{r}ExternalPort"), ext.as_str(), "unsignedInt"),
        (format!("{r}InternalPort"), int_port.as_str(), "unsignedInt"),
        (format!("{r}{proto}"), protocol, "string"),
        (format!("{r}InternalClient"), client, "string"),
        (format!("{r}{enable}"), "true", "boolean"),
    ];
    if p.contains_key(&format!("{r}{description}")) {
        want.push((format!("{r}{description}"), note, "string"));
    }
    if p.contains_key(&format!("{r}AllInterfaces")) {
        want.push((format!("{r}AllInterfaces"), "true", "boolean"));
    }
    let todo = diff(p, &want);
    if todo.is_empty() {
        Step::Done(format!(
            "port {ext}/{protocol} diteruskan ke {client}:{int_port}"
        ))
    } else {
        Step::Set(todo, "isi entri port forwarding".into())
    }
}

pub fn plan(kind: &str, manufacturer: &str, p: &Params, args: &Args, memo: &mut Memo) -> Step {
    match kind {
        "nokia_pppoe" => plan_nokia(manufacturer, p, args, memo),
        "fh_acl_rules" => plan_fh(manufacturer, p, memo),
        "zte_http_wan" => plan_zte(manufacturer, p, memo),
        "web_wan_open" => plan_web(manufacturer, p, true, memo),
        "web_wan_close" => plan_web(manufacturer, p, false, memo),
        "port_forward" => plan_port(p, args, memo),
        "add_wan" => crate::wan::plan(p, args, memo),
        _ => Step::Fail("jenis workflow tidak dikenal".into()),
    }
}

/// Validasi argumen dari pengguna → (args tersimpan, kata sandi).
pub fn validate(
    kind: &str,
    manufacturer: &str,
    vlan: Option<i64>,
    username: Option<&str>,
    password: Option<&str>,
) -> Res<(Args, Option<String>)> {
    if !KINDS.contains(&kind) || [crate::portmap::KIND, crate::wan::KIND].contains(&kind) {
        return Err("jenis workflow tidak dikenal".into());
    }
    if kind != "nokia_pppoe" {
        return Ok((Args::default(), None));
    }
    if !manufacturer.eq_ignore_ascii_case("ALCL") {
        return Err("WAN PPPoE ini hanya untuk modem Nokia/ALCL".into());
    }
    let vlan = vlan
        .filter(|v| (1..=4094).contains(v))
        .ok_or("VLAN harus 1–4094")?;
    let user = username.map(str::trim).unwrap_or_default();
    if user.is_empty() || user.len() > 64 || user.chars().any(char::is_control) {
        return Err("nama pengguna PPPoE wajib (maks 64 karakter)".into());
    }
    let password = password.filter(|p| !p.is_empty());
    if password.is_some_and(|p| p.len() > 64 || p.chars().any(char::is_control)) {
        return Err("kata sandi PPPoE tidak valid".into());
    }
    let args = Args {
        vlan: Some(vlan as u16),
        username: Some(user.into()),
        has_password: password.is_some(),
        ..Args::default()
    };
    Ok((args, password.map(str::to_string)))
}

fn num(r: &AnyRow, c: &str) -> i64 {
    r.try_get::<i64, _>(c)
        .or_else(|_| r.try_get::<i32, _>(c).map(i64::from))
        .unwrap_or(0)
}
fn txt(r: &AnyRow, c: &str) -> String {
    r.try_get::<Option<String>, _>(c)
        .ok()
        .flatten()
        .unwrap_or_default()
}

/// `true`/`false` untuk parameter yang ternyata bertipe angka.
fn as_type(value: String, typ: &str) -> String {
    match (value.as_str(), typ) {
        ("true", "int" | "unsignedInt") => "1".into(),
        ("false", "int" | "unsignedInt") => "0".into(),
        _ => value,
    }
}

impl Automation {
    /// Tipe yang dilaporkan modem untuk parameter di bawah `prefix`; yang tanpa tipe tidak ikut.
    async fn types_of(&self, device_id: i64, prefix: &str) -> Res<BTreeMap<String, &'static str>> {
        let rows = sqlx::query(self.sql(
            "SELECT path, xsd_type FROM acs_parameters WHERE device_id = $1 AND path LIKE $2",
        ))
        .bind(device_id)
        .bind(format!("{prefix}%"))
        .fetch_all(&self.pool)
        .await
        .map_err(|e| e.to_string())?;
        Ok(rows
            .iter()
            .filter(|r| !txt(r, "xsd_type").is_empty())
            .map(|r| {
                (
                    txt(r, "path"),
                    crate::devconfig::xsd_of(&txt(r, "xsd_type")),
                )
            })
            .collect())
    }

    /// Buat workflow; satu yang berjalan per modem per jenis. `auto` (dari preset): lewati bila baru selesai.
    pub async fn create_workflow(
        &self,
        device_id: i64,
        kind: &str,
        args: &Args,
        secret: Option<&str>,
        by: &str,
        auto: bool,
    ) -> Res<Option<i64>> {
        let mut block = "status = 'running'".to_string();
        if auto {
            block = format!(
                "({block} OR finished_at > {})",
                self.d.secs_ago(COOLDOWN_SECS)
            );
        }
        let sql = format!(
            "SELECT id FROM acs_workflows WHERE device_id = $1 AND kind = $2 AND {block} LIMIT 1"
        );
        let busy = sqlx::query(self.sql(&sql))
            .bind(device_id)
            .bind(kind.to_string())
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| e.to_string())?;
        if busy.is_some() {
            return Ok(None);
        }
        let secret = match secret {
            Some(s) => Some(
                self.cipher
                    .as_ref()
                    .ok_or("kunci enkripsi (CREDENTIAL_ENCRYPTION_KEY) belum diatur di server")?
                    .encrypt(s),
            ),
            None => None,
        };
        let row = sqlx::query(self.sql(
            "INSERT INTO acs_workflows (device_id, kind, args, secret, memo, status, steps, created_at, updated_at, created_by) \
             VALUES ($1, $2, $3, $4, '{}', 'running', 0, {now}, {now}, $5) RETURNING id",
        ))
        .bind(device_id)
        .bind(kind.to_string())
        .bind(serde_json::to_string(args).map_err(|e| e.to_string())?)
        .bind(secret)
        .bind(by.to_string())
        .fetch_one(&self.pool)
        .await
        .map_err(|e| e.to_string())?;
        // Langkah pertama langsung, tidak menunggu putaran berikutnya.
        self.step_workflows("w.device_id = $1", Some(device_id))
            .await?;
        Ok(Some(num(&row, "id")))
    }

    pub async fn workflows_of(&self, device_id: i64) -> Res<Vec<Value>> {
        let sql = format!(
            "SELECT id, kind, status, note, steps, {} AS created, {} AS finished FROM acs_workflows WHERE device_id = $1 ORDER BY id DESC LIMIT 10",
            self.d.ts("created_at"),
            self.d.ts("finished_at")
        );
        let found = sqlx::query(self.sql(&sql))
            .bind(device_id)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| e.to_string())?;
        Ok(found
            .iter()
            .map(|r| {
                json!({ "id": num(r, "id"), "kind": txt(r, "kind"), "status": txt(r, "status"), "note": txt(r, "note"),
                    "steps": num(r, "steps"), "created_at": txt(r, "created"), "finished_at": txt(r, "finished") })
            })
            .collect())
    }

    async fn finish_workflow(&self, id: i64, ok: bool, note: &str) -> Res<()> {
        sqlx::query(self.sql(
            "UPDATE acs_workflows SET status = $1, note = $2, secret = NULL, finished_at = {now}, updated_at = {now} WHERE id = $3",
        ))
        .bind(if ok { "done" } else { "failed" }.to_string())
        .bind(note.chars().take(300).collect::<String>())
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Satu langkah untuk satu workflow.
    async fn advance(&self, w: &AnyRow) -> Res<()> {
        let id = num(w, "id");
        if num(w, "old") == 1 {
            return self
                .finish_workflow(
                    id,
                    false,
                    "melebihi batas waktu 30 menit (modem tidak merespons?)",
                )
                .await;
        }
        let mut memo: Memo = serde_json::from_str(&txt(w, "memo")).unwrap_or_default();
        let last = num(w, "last_task_id");
        if last > 0 {
            let t = sqlx::query(
                self.sql("SELECT status, rpc, fault_string FROM acs_tasks WHERE id = $1"),
            )
            .bind(last)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| e.to_string())?;
            if let Some(t) = t {
                match txt(&t, "status").as_str() {
                    "queued" | "running" => return Ok(()),
                    "completed" => {}
                    other => {
                        let why = Some(txt(&t, "fault_string"))
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| other.to_string());
                        // Pelengkap yang ditolak modem tidak membatalkan WAN yang sudah jadi.
                        if let Some(label) = memo.trying.take() {
                            memo.skipped.push(format!("{label} ditolak modem ({why})"));
                            memo.refresh.clear();
                        } else {
                            return self
                                .finish_workflow(
                                    id,
                                    false,
                                    &format!("tugas {} gagal: {why}", txt(&t, "rpc")),
                                )
                                .await;
                        }
                    }
                }
            }
        }
        let steps = num(w, "steps");
        let args: Args = serde_json::from_str(&txt(w, "args")).unwrap_or_default();
        let step = if !memo.refresh.is_empty() {
            Step::Refresh(
                std::mem::take(&mut memo.refresh),
                "baca ulang kondisi modem".into(),
            )
        } else if steps >= MAX_STEPS {
            Step::Fail("melebihi batas langkah".into())
        } else {
            let params = self.params_of(num(w, "device_id")).await?;
            plan(
                &txt(w, "kind"),
                &txt(w, "manufacturer"),
                &params,
                &args,
                &mut memo,
            )
        };
        let parameter_key = format!("acs-wf-{id}");
        let (request, note) = match step {
            Step::Done(note) => return self.finish_workflow(id, true, &note).await,
            Step::Fail(note) => return self.finish_workflow(id, false, &note).await,
            Step::Refresh(names, note) => (AcsRequest::GetParameterValues { names }, note),
            Step::Add(object, note) => {
                memo.refresh = vec![object.clone()];
                (
                    AcsRequest::AddObject {
                        object,
                        parameter_key,
                    },
                    note,
                )
            }
            Step::Set(items, note) => {
                let mut params = Vec::new();
                // Nama parameter WAN bersifat vendor: pakai tipe yang dilaporkan modem.
                let types = match txt(w, "kind").as_str() {
                    crate::wan::KIND => self.types_of(num(w, "device_id"), WCD).await?,
                    _ => BTreeMap::new(),
                };
                for (name, value, typ) in items {
                    let typ = types.get(&name).copied().unwrap_or(typ);
                    let value = match value {
                        Some(v) => {
                            memo.refresh.push(name.clone());
                            v
                        }
                        None => self
                            .cipher
                            .as_ref()
                            .and_then(|c| c.decrypt(&txt(w, "secret")))
                            .ok_or("rahasia workflow tidak bisa dibaca")?,
                    };
                    let value = as_type(value, typ);
                    params.push(ParamValue {
                        name,
                        value,
                        xsd_type: typ.into(),
                    });
                }
                (
                    AcsRequest::SetParameterValues {
                        params,
                        parameter_key,
                    },
                    note,
                )
            }
        };
        let key = txt(w, "device_key");
        let new = NewTask {
            device_key: key.clone(),
            request,
            priority: 0,
            expires_in_secs: Some(1800),
            max_attempts: None,
            idempotency_key: Some(format!("wf{id}-{steps}")),
            created_by: Some(BY.into()),
        };
        let task = match self.tasks.create(new).await {
            Ok((v, _)) => v["id"].as_i64().unwrap_or(0),
            Err(e) => {
                return self
                    .finish_workflow(id, false, &format!("ditolak: {e}"))
                    .await;
            }
        };
        sqlx::query(self.sql(
            "UPDATE acs_workflows SET last_task_id = $1, steps = $2, memo = $3, note = $4, updated_at = {now} WHERE id = $5",
        ))
        .bind(task)
        .bind((steps + 1) as i32)
        .bind(serde_json::to_string(&memo).map_err(|e| e.to_string())?)
        .bind(note)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn run_workflows(&self) -> Res<()> {
        self.step_workflows("1 = 1", None).await.map(|_| ())
    }

    /// Antrean modem habis di tengah sesi: buat langkah berikutnya sekarang. `true` = ada workflow
    /// yang melangkah, jadi antrean perlu diperiksa lagi.
    pub async fn continue_workflow(&self, device_key: &str) -> Res<bool> {
        let row = sqlx::query(self.sql(
            "SELECT w.device_id FROM acs_workflows w JOIN acs_devices d ON d.id = w.device_id \
             WHERE w.status = 'running' AND d.device_key = $1 LIMIT 1",
        ))
        .bind(device_key.to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| e.to_string())?;
        match row {
            Some(r) => self
                .step_workflows("w.device_id = $1", Some(num(&r, "device_id")))
                .await
                .map(|n| n > 0),
            None => Ok(false),
        }
    }

    /// Satu langkah per modem. `only` potongan SQL tetap; nilainya lewat bind.
    async fn step_workflows(&self, only: &'static str, device: Option<i64>) -> Res<usize> {
        // Putaran berkala dan sesi modem tidak boleh memajukan workflow yang sama bersamaan.
        static STEP: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        let _turn = STEP.lock().await;
        let sql = format!(
            "SELECT w.id, w.device_id, w.kind, w.args, w.secret, w.memo, w.steps, w.last_task_id, d.device_key, d.manufacturer, \
             CASE WHEN w.created_at <= {} THEN 1 ELSE 0 END AS old \
             FROM acs_workflows w JOIN acs_devices d ON d.id = w.device_id WHERE w.status = 'running' AND {only} ORDER BY w.updated_at, w.id LIMIT {CYCLE_LIMIT}",
            self.d.secs_ago(MAX_AGE_SECS)
        );
        let sql = self.sql(&sql);
        let query = match device {
            Some(id) => sqlx::query(sql).bind(id),
            None => sqlx::query(sql),
        };
        let found = query
            .fetch_all(&self.pool)
            .await
            .map_err(|e| e.to_string())?;
        let mut seen = BTreeSet::new();
        for w in &found {
            // Satu langkah per modem per putaran, agar dua workflow tidak menulis bersamaan.
            if seen.insert(num(w, "device_id"))
                && let Err(e) = self.advance(w).await
            {
                tracing::warn!(workflow = num(w, "id"), error = %e, "langkah workflow gagal");
            }
        }
        Ok(seen.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Jalankan planner dengan modem tiruan sampai selesai.
    fn drive(
        kind: &str,
        maker: &str,
        mut p: Params,
        args: &Args,
        defaults: &[(&str, &str)],
    ) -> (Step, usize, Params) {
        let mut memo = Memo::default();
        for n in 0..20 {
            match plan(kind, maker, &p, args, &mut memo) {
                Step::Set(items, _) => {
                    for (path, v, _) in items {
                        p.insert(path, (v.unwrap_or_default(), false));
                    }
                }
                Step::Add(table, _) => {
                    let next = 1 + p
                        .keys()
                        .filter_map(|k| {
                            k.strip_prefix(&table)?
                                .split('.')
                                .next()?
                                .parse::<u32>()
                                .ok()
                        })
                        .max()
                        .unwrap_or(0);
                    for (leaf, v) in defaults {
                        p.insert(format!("{table}{next}.{leaf}"), (v.to_string(), false));
                    }
                }
                Step::Refresh(..) => {}
                end => return (end, n, p),
            }
        }
        panic!("tidak selesai");
    }

    fn params(items: &[(&str, &str)]) -> Params {
        items
            .iter()
            .map(|(k, v)| (k.to_string(), (v.to_string(), false)))
            .collect()
    }

    #[test]
    fn fiberhome_acl_reaches_done() {
        let start = params(&[("InternetGatewayDevice.X_FH_ACL.Enable", "1")]);
        let (end, _, p) = drive(
            "fh_acl_rules",
            "FiberHome",
            start,
            &Args::default(),
            &[("Direction", ""), ("Enable", "0"), ("Protocol", "")],
        );
        assert!(matches!(end, Step::Done(_)), "{end:?}");
        assert_eq!(rows(&p, FH_RULES, "Direction").len(), 2);
    }

    #[test]
    fn zte_rule_and_nokia_pppoe_reach_done() {
        let (end, _, _) = drive(
            "zte_http_wan",
            "ZTE",
            Params::new(),
            &Args::default(),
            &[("ServiceType", ""), ("Ingress", "")],
        );
        assert!(matches!(end, Step::Done(_)), "{end:?}");

        let start = params(&[(
            "InternetGatewayDevice.WANDevice.1.WANConnectionDevice.1.X_CT-COM_WANGponLinkConfig.VLANIDMark",
            "100",
        )]);
        let pppoe = ["uji", "pppoe"].join("-");
        let (args, password) =
            validate("nokia_pppoe", "ALCL", Some(200), Some("budi"), Some(&pppoe)).unwrap();
        assert_eq!(password, Some(pppoe));
        let mut p = start;
        // WCD baru muncul tanpa VLAN; koneksi PPP baru muncul kosong.
        let mut memo = Memo::default();
        assert!(matches!(
            plan("nokia_pppoe", "ALCL", &p, &args, &mut memo),
            Step::Add(..)
        ));
        p.insert(
            format!("{WCD}2.X_CT-COM_WANGponLinkConfig.VLANIDMark"),
            ("0".into(), false),
        );
        p.insert(
            format!("{WCD}2.WANPPPConnectionNumberOfEntries"),
            ("0".into(), false),
        );
        p.insert(
            format!("{WCD}2.WANIPConnectionNumberOfEntries"),
            ("0".into(), false),
        );
        let (end, _, p) = drive("nokia_pppoe", "ALCL", p, &args, &[("Enable", "0")]);
        assert!(matches!(end, Step::Done(_)), "{end:?}");
        assert_eq!(
            value(&p, &format!("{WCD}2.WANPPPConnection.1.Username")),
            Some("budi")
        );
    }

    #[test]
    fn port_forward_adds_one_entry_and_fills_it() {
        let base = "InternetGatewayDevice.WANDevice.1.WANConnectionDevice.1.WANPPPConnection.1.";
        let args = Args {
            base: Some(base.into()),
            external_port: Some(8080),
            internal_port: Some(80),
            client: Some("192.168.1.10".into()),
            protocol: Some("TCP".into()),
            ..Args::default()
        };
        let blank = [
            ("InternalClient", ""),
            ("ExternalPort", "0"),
            ("InternalPort", "0"),
            ("PortMappingProtocol", ""),
            ("PortMappingEnabled", "0"),
        ];
        let (end, _, p) = drive("port_forward", "ZTE", Params::new(), &args, &blank);
        assert!(matches!(end, Step::Done(_)), "{end:?}");
        let table = format!("{base}PortMapping.");
        assert_eq!(rows(&p, &table, "InternalClient").len(), 1);
        // Diulang pada modem yang sudah benar: tidak menambah apa pun.
        let (end, steps, p) = drive("port_forward", "ZTE", p, &args, &blank);
        assert!(
            matches!(end, Step::Done(_)) && steps == 0,
            "{end:?} {steps}"
        );
        assert_eq!(rows(&p, &table, "InternalClient").len(), 1);
    }

    #[test]
    fn web_access_closes_only_pure_wan_rules_and_opens_again() {
        let sc = |i: u32, leaf: &str| format!("{ZTE_SC}{i}.{leaf}");
        let mut start = Params::new();
        for (i, service, from) in [
            (1, "HTTP", "WAN_ALL"),
            (2, "TR069", "WAN_ALL"),
            (3, "HTTP", "LAN"),
        ] {
            for (leaf, v) in [
                ("ServiceType", service),
                ("Ingress", from),
                ("Enable", "1"),
                ("Mode", "Accept"),
            ] {
                start.insert(sc(i, leaf), (v.into(), false));
            }
        }
        let args = Args::default();
        let (end, _, p) = drive("web_wan_close", "ZTE", start, &args, &[]);
        assert!(matches!(end, Step::Done(_)), "{end:?}");
        let on = |p: &Params, i| truthy(value(p, &sc(i, "Enable")));
        assert_eq!((on(&p, 1), on(&p, 2), on(&p, 3)), (false, true, true));
        let (end, _, p) = drive("web_wan_open", "ZTE", p, &args, &[]);
        assert!(matches!(end, Step::Done(_)) && on(&p, 1), "{end:?}");

        // Aturan campuran LAN+WAN tidak dimatikan.
        let mut mixed = p.clone();
        mixed.insert(sc(1, "Ingress"), ("LAN,WAN".into(), false));
        let (end, _, mixed) = drive("web_wan_close", "ZTE", mixed, &args, &[]);
        assert!(matches!(end, Step::Fail(_)) && on(&mixed, 1), "{end:?}");

        let path = format!("{FH_WEB}webloginenable");
        let fh = params(&[(path.as_str(), "49")]);
        let (_, _, p) = drive("web_wan_close", "FiberHome", fh, &args, &[]);
        assert_eq!(value(&p, &path), Some("48"));
        let (_, _, p) = drive("web_wan_open", "FiberHome", p, &args, &[]);
        assert_eq!(value(&p, &path), Some("49"));
    }

    #[test]
    fn other_vendors_are_skipped() {
        let mut memo = Memo::default();
        // port_forward dan add_wan tidak tergantung produsen.
        for kind in KINDS
            .iter()
            .filter(|k| ![crate::portmap::KIND, crate::wan::KIND].contains(k))
        {
            assert!(matches!(
                plan(kind, "Huawei", &Params::new(), &Args::default(), &mut memo),
                Step::Done(_)
            ));
        }
        assert!(validate("nokia_pppoe", "ZTE", Some(1), Some("a"), None).is_err());
    }
}
