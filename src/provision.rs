//! Aturan provisioning (pengganti preset/provision GenieACS), dipindahkan dari `acs_provision.py`
//! Salfanet NMS. Modul ini murni: definisi aturan + rencana perubahan, tanpa database.
//!
//! - hanya parameter yang DILAPORKAN modem yang disetel (kecuali `optional: false`);
//! - nilai rahasia tidak bisa dibaca ulang, jadi disetel sekali lalu hanya bila aturan berubah
//!   atau modem factory reset;
//! - gagal berulang (nilai tak berubah) berhenti setelah `MAX_ATTEMPTS`.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const MAX_ATTEMPTS: i64 = 3;
pub const XSD: &[&str] = &["string", "boolean", "unsignedInt", "int"];
pub const SYSTEM_VARS: &[&str] = &[
    "root",
    "acs_url",
    "acs_user",
    "acs_pass",
    "cr_user",
    "cr_pass",
    "wan_name",
    "wan_name_2",
];

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub path: String,
    #[serde(default)]
    pub value: String,
    #[serde(default = "string_type", rename = "type")]
    pub typ: String,
    #[serde(default)]
    pub secret: bool,
    #[serde(default = "yes")]
    pub optional: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub manufacturers: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub products: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub skip_products: String,
    /// Item dilewati tanpa catatan bila variabel ini kosong (mis. modem hanya punya satu WAN).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub needs: String,
}
fn string_type() -> String {
    "string".into()
}
fn yes() -> bool {
    true
}

/// Variabel aturan. `value` yang rahasia disimpan terenkripsi.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Var {
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub secret: bool,
}

/// Saringan modem, dipakai aturan dan preset. Daftar dipisah koma, cocok sebagian.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Filter {
    #[serde(default)]
    pub data_model: String,
    #[serde(default)]
    pub manufacturers: String,
    #[serde(default)]
    pub products: String,
    #[serde(default)]
    pub skip_products: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RuleDef {
    #[serde(flatten)]
    pub filter: Filter,
    #[serde(default)]
    pub params: Vec<Item>,
    #[serde(default)]
    pub vars: BTreeMap<String, Var>,
}

#[derive(Debug, Clone, Default)]
pub struct Device {
    pub data_model: String,
    pub manufacturer: String,
    pub product: String,
}

pub fn split(s: &str) -> Vec<String> {
    s.split(',')
        .map(|x| x.trim().to_lowercase())
        .filter(|x| !x.is_empty())
        .collect()
}

fn matches_lists(manufacturers: &str, products: &str, skip: &str, d: &Device) -> bool {
    let maker = d.manufacturer.to_lowercase();
    let product = d.product.to_lowercase();
    let man = split(manufacturers);
    let only = split(products);
    (man.is_empty() || man.iter().any(|m| maker.contains(m.as_str())))
        && (only.is_empty() || only.iter().any(|p| product.contains(p.as_str())))
        && !split(skip).iter().any(|p| product.contains(p.as_str()))
}

impl Filter {
    pub fn matches(&self, d: &Device) -> bool {
        (self.data_model.is_empty() || self.data_model == d.data_model)
            && matches_lists(&self.manufacturers, &self.products, &self.skip_products, d)
    }
}

pub fn root_of(data_model: &str) -> &'static str {
    if data_model == "tr181" {
        "Device"
    } else {
        "InternetGatewayDevice"
    }
}

/// Ganti `{var}`; `Err` berisi variabel yang belum terisi.
fn resolve(text: &str, ctx: &BTreeMap<String, String>) -> Result<String, Vec<String>> {
    let mut out = String::new();
    let mut missing = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let tail = &rest[open + 1..];
        let name_len = tail
            .find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
            .unwrap_or(tail.len());
        if name_len > 0 && tail[name_len..].starts_with('}') {
            let name = &tail[..name_len];
            match ctx.get(name).filter(|v| !v.is_empty()) {
                Some(v) => out.push_str(v),
                None => missing.push(name.to_string()),
            }
            rest = &tail[name_len + 1..];
        } else {
            out.push('{');
            rest = tail;
        }
    }
    out.push_str(rest);
    if missing.is_empty() {
        Ok(out)
    } else {
        Err(missing)
    }
}

pub(crate) fn same(cur: &str, want: &str, typ: &str) -> bool {
    let (c, w) = (cur.trim(), want.trim());
    match typ {
        "boolean" => {
            let norm = |s: &str| match s.to_ascii_lowercase().as_str() {
                "1" | "true" => "true".to_string(),
                "0" | "false" => "false".to_string(),
                _ => s.to_string(),
            };
            norm(c) == norm(w)
        }
        "int" | "unsignedInt" => c.parse::<i64>().ok().is_some_and(|x| w.parse() == Ok(x)),
        _ => c == w,
    }
}

/// `*` cocok satu segmen path.
fn expand<'a>(path: &'a str, params: &'a BTreeMap<String, (String, bool)>) -> Vec<&'a str> {
    if !path.contains('*') {
        return vec![path];
    }
    let pat: Vec<&str> = path.split('.').collect();
    params
        .keys()
        .filter(|p| {
            let seg: Vec<&str> = p.split('.').collect();
            seg.len() == pat.len() && pat.iter().zip(seg).all(|(a, b)| *a == "*" || *a == b)
        })
        .map(String::as_str)
        .collect()
}

/// WAN yang punya IP, berurutan (format Huawei `AclServices.WanAccess`: wan1.<i>.ip1 / ppp1).
fn wan_names(params: &BTreeMap<String, (String, bool)>) -> Vec<String> {
    let prefix = "InternetGatewayDevice.WANDevice.1.WANConnectionDevice.";
    let mut found: Vec<(u32, String)> = params
        .iter()
        .filter_map(|(path, (val, _))| {
            let rest = path.strip_prefix(prefix)?;
            let (index, rest) = rest.split_once('.')?;
            let kind = match rest {
                "WANIPConnection.1.ExternalIPAddress" => "ip1",
                "WANPPPConnection.1.ExternalIPAddress" => "ppp1",
                _ => return None,
            };
            let n: u32 = index.parse().ok()?;
            (!val.is_empty() && val != "0.0.0.0").then(|| (n, format!("wan1.{n}.{kind}")))
        })
        .collect();
    found.sort();
    found.into_iter().map(|x| x.1).collect()
}

/// Cabang (dua segmen pertama) yang dipakai aturan untuk modem ini tetapi tidak ikut dibaca
/// berkala (`covered`). Tanpa dibaca, aturan tidak tahu parameternya ada.
pub fn branches(def: &RuleDef, d: &Device, covered: &[String]) -> BTreeSet<String> {
    let root = root_of(&d.data_model);
    def.params
        .iter()
        .filter(|i| matches_lists(&i.manufacturers, &i.products, &i.skip_products, d))
        .filter_map(|i| {
            let path = i.path.replace("{root}", root);
            let rest = path.strip_prefix(root)?.strip_prefix('.')?;
            let (first, _) = rest.split_once('.')?;
            (!first.contains(['{', '*'])).then(|| format!("{root}.{first}."))
        })
        .filter(|b| !covered.iter().any(|c| b.starts_with(c.as_str())))
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change {
    pub path: String,
    pub value: String,
    #[serde(rename = "type")]
    pub typ: String,
    pub secret: bool,
}

#[derive(Debug, Default)]
pub struct Plan {
    pub changes: Vec<Change>,
    pub ok: usize,
    pub skipped: Vec<String>,
}

/// Rencana satu aturan untuk satu modem. `params`: path → (nilai, rahasia).
/// `vars` = nilai variabel aturan yang sudah didekripsi + variabel sistem.
pub fn plan(
    def: &RuleDef,
    d: &Device,
    params: &BTreeMap<String, (String, bool)>,
    vars: &BTreeMap<String, String>,
) -> Plan {
    let mut ctx = vars.clone();
    ctx.insert("root".into(), root_of(&d.data_model).into());
    for (name, wan) in ["wan_name", "wan_name_2"]
        .into_iter()
        .zip(wan_names(params))
    {
        ctx.insert(name.into(), wan);
    }
    let mut out = Plan::default();
    for item in &def.params {
        if !matches_lists(&item.manufacturers, &item.products, &item.skip_products, d) {
            continue;
        }
        if !item.needs.is_empty() && ctx.get(&item.needs).is_none_or(String::is_empty) {
            continue;
        }
        let path = match resolve(&item.path, &ctx) {
            Ok(p) => p,
            Err(m) => {
                out.skipped.extend(m);
                continue;
            }
        };
        let paths: Vec<&str> = expand(&path, params)
            .into_iter()
            .filter(|p| params.contains_key(*p) || !item.optional)
            .collect();
        if paths.is_empty() {
            continue; // modem tidak melaporkan parameter ini
        }
        let value = match resolve(&item.value, &ctx) {
            Ok(v) => v,
            Err(m) => {
                out.skipped.extend(m);
                continue;
            }
        };
        let typ = if XSD.contains(&item.typ.as_str()) {
            item.typ.as_str()
        } else {
            "string"
        };
        for p in paths {
            let (cur, sec) = params
                .get(p)
                .map(|(v, s)| (Some(v), *s))
                .unwrap_or((None, false));
            let secret = item.secret || sec || crate::persist::is_secret_path(p);
            if !secret && cur.is_some_and(|c| same(c, &value, typ)) {
                out.ok += 1;
            } else {
                out.changes.push(Change {
                    path: p.into(),
                    value: value.clone(),
                    typ: typ.into(),
                    secret,
                });
            }
        }
    }
    out.skipped.sort();
    out.skipped.dedup();
    out
}

/// Sidik definisi + nilai variabel: berubah = rahasia disetel ulang & hitungan percobaan diulang.
pub fn hash(def: &RuleDef, vars: &BTreeMap<String, String>) -> String {
    let body = serde_json::json!({
        "d": [&def.filter.data_model, &def.filter.manufacturers, &def.filter.products, &def.filter.skip_products],
        "p": &def.params, "v": vars,
    });
    Sha256::digest(body.to_string().as_bytes())
        .iter()
        .take(20)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Riwayat penerapan satu aturan pada satu modem.
#[derive(Debug, Clone, Default)]
pub struct History {
    pub rule_hash: String,
    pub attempts: i64,
    pub applied: bool,
    /// Modem factory reset (BOOTSTRAP) sesudah penerapan terakhir.
    pub reset_since: bool,
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Ok(Option<String>),
    Blocked(String),
    Failed(String),
    /// Harus dikirim sekarang (bila aturan mode `apply`).
    Change(Vec<Change>, String),
}

pub fn evaluate(plan: &Plan, hash: &str, history: Option<&History>) -> Outcome {
    let secret_due = history.is_none_or(|h| h.rule_hash != hash || !h.applied || h.reset_since);
    let todo: Vec<Change> = plan
        .changes
        .iter()
        .filter(|c| !c.secret || secret_due)
        .cloned()
        .collect();
    let skipped = plan.skipped.join(", ");
    if todo.is_empty() {
        if !plan.skipped.is_empty() && plan.ok == 0 && plan.changes.is_empty() {
            return Outcome::Blocked(format!("variabel belum diisi: {skipped}"));
        }
        // Tak satu pun parameter aturan ada di modem: jangan dilaporkan "sesuai".
        if plan.ok == 0 && plan.changes.is_empty() {
            return Outcome::Blocked("modem tidak melaporkan parameter aturan ini".into());
        }
        return Outcome::Ok(
            (!plan.skipped.is_empty()).then(|| format!("variabel kosong dilewati: {skipped}")),
        );
    }
    let leaf = |p: &str| p.rsplit('.').next().unwrap_or(p).to_string();
    let names = todo
        .iter()
        .take(4)
        .map(|c| leaf(&c.path))
        .collect::<Vec<_>>()
        .join(", ");
    if history.is_some_and(|h| h.rule_hash == hash && h.attempts >= MAX_ATTEMPTS) {
        return Outcome::Failed(format!(
            "nilai tidak berubah setelah {MAX_ATTEMPTS} percobaan: {names}"
        ));
    }
    let note = format!("{} parameter: {names}", todo.len());
    Outcome::Change(todo, note)
}

// ------------------------------------------------------------------ bawaan

pub struct Builtin {
    pub key: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub def: RuleDef,
}

const IGD: &str = "InternetGatewayDevice.";

fn p(path: impl Into<String>, value: &str, typ: &str) -> Item {
    Item {
        path: path.into(),
        value: value.into(),
        typ: typ.into(),
        optional: true,
        ..Item::default()
    }
}
fn s(path: impl Into<String>, value: &str) -> Item {
    p(path, value, "string")
}
fn secret(path: impl Into<String>, value: &str) -> Item {
    Item {
        secret: true,
        ..s(path, value)
    }
}
fn vars(list: &[(&str, &str, bool)]) -> BTreeMap<String, Var> {
    list.iter()
        .map(|(k, v, secret)| {
            (
                k.to_string(),
                Var {
                    value: v.to_string(),
                    secret: *secret,
                },
            )
        })
        .collect()
}
fn def(params: Vec<Item>, v: &[(&str, &str, bool)]) -> RuleDef {
    RuleDef {
        params,
        vars: vars(v),
        ..RuleDef::default()
    }
}

/// Path akun web per vendor (virtual parameter userAdmin / superAdmin GenieACS asli).
pub(crate) const USER_PATHS: &[(&str, &str)] = &[
    (
        "X_CU_Function.Web.UserName",
        "X_CU_Function.Web.UserPassword",
    ),
    (
        "UserInterface.X_ZTE-COM_WebUserInfo.UserName",
        "UserInterface.X_ZTE-COM_WebUserInfo.UserPassword",
    ),
    (
        "UserInterface.X_HW_WebUserInfo.1.UserName",
        "UserInterface.X_HW_WebUserInfo.1.Password",
    ),
    (
        "DeviceInfo.X_FH_Account.X_FH_WebUserInfo.WebUsername",
        "DeviceInfo.X_FH_Account.X_FH_WebUserInfo.WebPassword",
    ),
    ("User.2.Username", "User.2.Password"),
    (
        "DeviceInfo.X_CT-COM_TeleComAccount.UserAccount.2.UserName",
        "DeviceInfo.X_CT-COM_TeleComAccount.UserAccount.2.Password",
    ),
    (
        "X_ZTE-COM_UserInterface.X_ZTE-COM_WebUserInfo.UserName",
        "X_ZTE-COM_UserInterface.X_ZTE-COM_WebUserInfo.UserPassword",
    ),
    (
        "X_Authentication.Account.UserName",
        "X_Authentication.Account.Password",
    ),
];
pub(crate) const SUPER_PATHS: &[(&str, &str)] = &[
    (
        "X_CU_Function.Web.AdminName",
        "X_CU_Function.Web.AdminPassword",
    ),
    (
        "UserInterface.X_ZTE-COM_WebUserInfo.AdminName",
        "UserInterface.X_ZTE-COM_WebUserInfo.AdminPassword",
    ),
    (
        "UserInterface.X_HW_WebUserInfo.2.UserName",
        "UserInterface.X_HW_WebUserInfo.2.Password",
    ),
    (
        "DeviceInfo.X_CMCC_TeleComAccount.Username",
        "DeviceInfo.X_CMCC_TeleComAccount.Password",
    ),
    (
        "DeviceInfo.X_FH_Account.X_FH_WebUserInfo.WebSuperUsername",
        "DeviceInfo.X_FH_Account.X_FH_WebUserInfo.WebSuperPassword",
    ),
    ("User.1.Username", "User.1.Password"),
    (
        "DeviceInfo.X_CT-COM_TeleComAccount.UserAccount.1.UserName",
        "DeviceInfo.X_CT-COM_TeleComAccount.UserAccount.1.Password",
    ),
    (
        "X_ZTE-COM_UserInterface.X_ZTE-COM_WebUserInfo.AdminName",
        "X_ZTE-COM_UserInterface.X_ZTE-COM_WebUserInfo.AdminPassword",
    ),
    (
        "X_Authentication.WebAccount.UserName",
        "X_Authentication.WebAccount.Password",
    ),
];
const HW_SKIP: &str = "EG8041V5,HS8145C5,EG8141A5,HG8245H5,HG8145V5";

fn admin_params() -> Vec<Item> {
    let mut out = Vec::new();
    for (paths, user, pass) in [
        (USER_PATHS, "{admin_user}", "{admin_pass}"),
        (SUPER_PATHS, "{super_user}", "{super_pass}"),
    ] {
        for (u, pw) in paths {
            out.push(s(format!("{IGD}{u}"), user));
            out.push(secret(format!("{IGD}{pw}"), pass));
        }
    }
    out.push(secret(
        format!("{IGD}DeviceInfo.X_CT-COM_TeleComAccount.Password"),
        "{super_pass}",
    ));
    out
}

fn remote_web_params() -> Vec<Item> {
    let hw = format!("{IGD}X_HW_Security.");
    let fh = format!("{IGD}X_FH_");
    let zte = format!("{IGD}Firewall.");
    let sc = format!("{zte}X_ZTE-COM_ServiceControl.IPV4ServiceControl.1.");
    let skip = |i: Item| Item {
        skip_products: HW_SKIP.into(),
        ..i
    };
    let zte_only = |i: Item| Item {
        manufacturers: "ZTE".into(),
        ..i
    };
    let mut out = vec![
        // Huawei
        p(
            format!("{IGD}UserInterface.X_HW_WebUserInfo.1.Enable"),
            "true",
            "boolean",
        ),
        p(
            format!("{IGD}UserInterface.X_HW_WebUserInfo.2.Enable"),
            "true",
            "boolean",
        ),
        p(format!("{hw}AclServices.SSHWanEnable"), "true", "boolean"),
        p(format!("{hw}AclServices.HTTPWanEnable"), "true", "boolean"),
        p(
            format!("{hw}AclServices.TELNETWanEnable"),
            "true",
            "boolean",
        ),
        Item {
            products: "8245H5".into(),
            ..s(format!("{hw}X_HW_FirewallLevel"), "User-defined")
        },
        Item {
            skip_products: "8245H5".into(),
            ..s(format!("{hw}X_HW_FirewallLevel"), "Disabled")
        },
        s(format!("{hw}Dosfilter.IcmpEchoReplyEn"), "0"),
        skip(s(format!("{hw}AclServices.WanAccess.1.Enable"), "1")),
        skip(s(format!("{hw}AclServices.WanAccess.1.Protocol"), "HTTP")),
        skip(s(
            format!("{hw}AclServices.WanAccess.1.WanName"),
            "{wan_name}",
        )),
        // FiberHome
        p(format!("{fh}FireWall.REMOTEACCEnable"), "true", "boolean"),
        s(format!("{fh}Remoteweblogin.webloginenable"), "1"),
        s(
            format!("{IGD}UserInterface.X_FH_WebUserInfo.RemoteAccess"),
            "1",
        ),
        s(format!("{fh}ACL.Enable"), "1"),
        s(format!("{fh}ACL.Rule.1.Direction"), "1"),
        s(format!("{fh}ACL.Rule.1.Enable"), "1"),
        s(format!("{fh}ACL.Rule.1.Protocol"), "ALL"),
        // CMCC
        s(format!("{IGD}X_CMCC_Security.FirewallEnable"), "FALSE"),
        s(format!("{IGD}X_CMCC_Security.FirewallLevel"), "0"),
        // ZTE
        zte_only(p(format!("{zte}Enable"), "false", "boolean")),
        zte_only(s(format!("{zte}Config"), "Low")),
        zte_only(p(format!("{sc}Enable"), "true", "boolean")),
        zte_only(s(format!("{sc}Mode"), "Accept")),
        zte_only(s(format!("{sc}Ingress"), "WAN_ALL")),
        zte_only(s(format!("{sc}ServiceType"), "HTTP")),
    ];
    // Huawei: WAN kedua (mis. TR069 dan PPPoE terpisah), hanya bila modem punya dua WAN ber-IP.
    for (leaf, value) in [
        ("Enable", "1"),
        ("Protocol", "HTTP"),
        ("WanName", "{wan_name_2}"),
    ] {
        out.push(Item {
            needs: "wan_name_2".into(),
            ..skip(s(format!("{hw}AclServices.WanAccess.2.{leaf}"), value))
        });
    }
    for t in ["WANIPConnection", "WANPPPConnection"] {
        let base = format!("{IGD}WANDevice.1.WANConnectionDevice.*.{t}.*.X_ALU-COM_WanAccessCfg.");
        for leaf in ["HttpDisabled", "HttpsDisabled"] {
            out.push(Item {
                manufacturers: "ALCL,Alcatel,Nokia".into(),
                ..p(format!("{base}{leaf}"), "false", "boolean")
            });
        }
    }
    out
}

pub fn builtins() -> Vec<Builtin> {
    let ms = "{root}.ManagementServer.";
    let cr = || {
        vec![
            s(format!("{ms}ConnectionRequestUsername"), "{cr_user}"),
            secret(format!("{ms}ConnectionRequestPassword"), "{cr_pass}"),
        ]
    };
    let mut core = vec![
        s(format!("{ms}URL"), "{acs_url}"),
        s(format!("{ms}Username"), "{acs_user}"),
        secret(format!("{ms}Password"), "{acs_pass}"),
    ];
    core.extend(cr());
    core.push(p(format!("{ms}PeriodicInformEnable"), "true", "boolean"));
    core.push(p(
        format!("{ms}PeriodicInformInterval"),
        "{inform_interval}",
        "unsignedInt",
    ));
    let b = |key, name, desc, def| Builtin {
        key,
        name,
        desc,
        def,
    };
    vec![
        b(
            "acs_core",
            "ACS & Connection Request",
            "ACS URL, akun ACS, akun Connection Request, dan Inform berkala. Isi URL ACS di Pengaturan.",
            def(core, &[("inform_interval", "300", false)]),
        ),
        b(
            "acs_connreq",
            "Connection Request saja",
            "Hanya akun Connection Request; URL ACS dan interval Inform tidak diubah.",
            def(cr(), &[]),
        ),
        b(
            "acs_inform",
            "Interval lapor (status realtime)",
            "Hanya mengatur Inform berkala agar status Aktif/Offline cepat berubah. URL ACS dan akun tidak diubah. 300 = 5 menit; di bawah itu beban server naik.",
            def(
                vec![
                    p(format!("{ms}PeriodicInformEnable"), "true", "boolean"),
                    p(
                        format!("{ms}PeriodicInformInterval"),
                        "{inform_interval}",
                        "unsignedInt",
                    ),
                ],
                &[("inform_interval", "300", false)],
            ),
        ),
        b(
            "acs_default",
            "Bawaan Huawei (default)",
            "Kosongkan X_HW_VenderClassID pada WAN IP Huawei.",
            def(
                vec![Item {
                    manufacturers: "huawei".into(),
                    ..s(
                        format!(
                            "{IGD}WANDevice.1.WANConnectionDevice.1.WANIPConnection.1.X_HW_VenderClassID"
                        ),
                        "",
                    )
                }],
                &[],
            ),
        ),
        b(
            "acs_admin",
            "User & super admin modem",
            "Akun admin web modem per vendor. Isi variabel dulu.",
            def(
                admin_params(),
                &[
                    ("admin_user", "", false),
                    ("admin_pass", "", true),
                    ("super_user", "", false),
                    ("super_pass", "", true),
                ],
            ),
        ),
        b(
            "acs_ntp",
            "Waktu (NTP)",
            "Aktifkan NTP dan isi server waktu.",
            def(
                vec![
                    p("{root}.Time.Enable", "true", "boolean"),
                    s("{root}.Time.NTPServer1", "{ntp_server}"),
                ],
                &[("ntp_server", "id.pool.ntp.org", false)],
            ),
        ),
        b(
            "acs_remote_web",
            "Akses web remote (WAN)",
            "Buka web modem dari WAN lewat ACL/firewall per vendor. Membuat modem terjangkau dari WAN.",
            def(remote_web_params(), &[]),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(maker: &str) -> Device {
        Device {
            data_model: "tr098".into(),
            manufacturer: maker.into(),
            product: "F660".into(),
        }
    }
    fn params(list: &[(&str, &str)]) -> BTreeMap<String, (String, bool)> {
        list.iter()
            .map(|(k, v)| (k.to_string(), (v.to_string(), false)))
            .collect()
    }

    #[test]
    fn only_reported_and_different_values_change() {
        let core = builtins().remove(0).def;
        let have = params(&[
            (
                "InternetGatewayDevice.ManagementServer.PeriodicInformInterval",
                "43200",
            ),
            (
                "InternetGatewayDevice.ManagementServer.PeriodicInformEnable",
                "1",
            ),
        ]);
        let vars = [("inform_interval".to_string(), "300".to_string())].into();
        let plan = plan(&core, &dev("ZTE"), &have, &vars);
        assert_eq!(plan.ok, 1);
        assert_eq!(plan.changes.len(), 1);
        assert_eq!(plan.changes[0].value, "300");
    }

    #[test]
    fn inform_preset_only_touches_the_interval() {
        let def = builtins()
            .into_iter()
            .find(|b| b.key == "acs_inform")
            .unwrap()
            .def;
        let ms = "InternetGatewayDevice.ManagementServer.";
        let have = params(&[
            (&format!("{ms}URL"), "http://lama"),
            (&format!("{ms}PeriodicInformEnable"), "1"),
            (&format!("{ms}PeriodicInformInterval"), "43200"),
        ]);
        let vars = [("inform_interval".to_string(), "300".to_string())].into();
        let plan = plan(&def, &dev("Huawei"), &have, &vars);
        let changed: Vec<_> = plan.changes.iter().map(|c| c.path.as_str()).collect();
        assert_eq!(changed, [format!("{ms}PeriodicInformInterval")]);
    }

    #[test]
    fn secrets_are_sent_once_and_failures_stop() {
        let change = Change {
            path: "a.Password".into(),
            value: "x".into(),
            typ: "string".into(),
            secret: true,
        };
        let plan = Plan {
            changes: vec![change],
            ..Plan::default()
        };
        assert!(matches!(evaluate(&plan, "h", None), Outcome::Change(..)));
        let mut h = History {
            rule_hash: "h".into(),
            attempts: 1,
            applied: true,
            reset_since: false,
        };
        assert_eq!(evaluate(&plan, "h", Some(&h)), Outcome::Ok(None));
        h.reset_since = true;
        assert!(matches!(
            evaluate(&plan, "h", Some(&h)),
            Outcome::Change(..)
        ));
        h.attempts = MAX_ATTEMPTS;
        assert!(matches!(evaluate(&plan, "h", Some(&h)), Outcome::Failed(_)));
    }

    #[test]
    fn second_huawei_wan_needs_two_addresses() {
        let def = builtins().pop().unwrap().def;
        let acl = "InternetGatewayDevice.X_HW_Security.AclServices.WanAccess.";
        let wan = "InternetGatewayDevice.WANDevice.1.WANConnectionDevice.";
        let mut have = params(&[
            (
                &format!("{wan}1.WANIPConnection.1.ExternalIPAddress"),
                "10.0.0.2",
            ),
            (
                &format!("{wan}2.WANPPPConnection.1.ExternalIPAddress"),
                "0.0.0.0",
            ),
            (&format!("{acl}1.WanName"), ""),
            (&format!("{acl}2.WanName"), ""),
            (&format!("{acl}2.Enable"), "0"),
        ]);
        let names = |have: &BTreeMap<String, (String, bool)>| -> Vec<(String, String)> {
            plan(&def, &dev("Huawei"), have, &BTreeMap::new())
                .changes
                .into_iter()
                .map(|c| (c.path.replace(acl, ""), c.value))
                .collect()
        };
        let one = [("1.WanName".to_string(), "wan1.1.ip1".to_string())];
        assert_eq!(names(&have), one);
        have.insert(
            format!("{wan}2.WANPPPConnection.1.ExternalIPAddress"),
            ("100.64.0.9".into(), false),
        );
        let two = names(&have);
        assert_eq!(two.len(), 3, "{two:?}");
        assert!(two.contains(&("2.WanName".into(), "wan1.2.ppp1".into())));
    }

    #[test]
    fn branches_outside_the_periodic_read() {
        let covered = ["InternetGatewayDevice.WANDevice.".to_string()];
        let rule = |key: &str| builtins().into_iter().find(|b| b.key == key).unwrap().def;
        let web = branches(&rule("acs_remote_web"), &dev("ZTE"), &covered);
        assert!(web.contains("InternetGatewayDevice.Firewall."));
        assert!(web.contains("InternetGatewayDevice.X_HW_Security."));
        assert!(!web.contains("InternetGatewayDevice.WANDevice."));
        let huawei = branches(&rule("acs_remote_web"), &dev("Huawei"), &covered);
        assert!(!huawei.contains("InternetGatewayDevice.Firewall."));
        let all = ["InternetGatewayDevice.".to_string()];
        assert!(branches(&rule("acs_admin"), &dev("ZTE"), &all).is_empty());
    }

    #[test]
    fn wildcard_and_vendor_filter() {
        let def = builtins().pop().unwrap().def;
        let have = params(&[(
            "InternetGatewayDevice.WANDevice.1.WANConnectionDevice.2.WANPPPConnection.1.X_ALU-COM_WanAccessCfg.HttpDisabled",
            "true",
        )]);
        assert_eq!(
            plan(&def, &dev("ALCL"), &have, &BTreeMap::new())
                .changes
                .len(),
            1
        );
        assert!(
            plan(&def, &dev("ZTE"), &have, &BTreeMap::new())
                .changes
                .is_empty()
        );
    }
}
