//! Tambah dan hapus koneksi WAN (TR-098). Menambah lewat workflow `add_wan` (WANConnectionDevice →
//! WANPPPConnection/WANIPConnection → isi → verifikasi); menghapus = satu tugas DeleteObject.
//! Hanya parameter yang benar-benar DILAPORKAN modem yang ditulis, dan WAN pembawa TR-069 tidak bisa
//! dihapus.

use std::collections::BTreeSet;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::Row;

use crate::app::Shared;
use crate::auth::Principal;
use crate::automation_api::{context, load};
use crate::cwmp::model::AcsRequest;
use crate::provision::same;
use crate::tasks::NewTask;
use crate::workflows::{Args, Memo, Params, Step};

pub const KIND: &str = "add_wan";
const WCD: &str = "InternetGatewayDevice.WANDevice.1.WANConnectionDevice.";
const PPP: &str = "WANPPPConnection";
const IPC: &str = "WANIPConnection";

#[derive(Debug, Serialize, PartialEq)]
pub struct Wan {
    /// Objek koneksi (berakhiran titik).
    pub object: String,
    pub name: String,
    pub kind: &'static str,
    pub connection_type: String,
    pub vlan: String,
    /// `tag`, `untag`, atau kosong bila modem tidak melaporkannya.
    pub tag: &'static str,
    pub priority: String,
    pub nat: Option<bool>,
    pub ip_mode: String,
    /// Port LAN dan SSID yang diikat ke WAN ini.
    pub bind: Vec<String>,
    pub service: String,
    pub status: String,
    pub ip: String,
    pub enabled: bool,
    /// Alasan koneksi ini tidak boleh dihapus; kosong = boleh.
    pub locked: String,
}

/// (nomor WCD, jenis, nomor koneksi) dari seluruh parameter yang dilaporkan.
fn connections(p: &Params) -> BTreeSet<(u32, &'static str, u32)> {
    p.keys()
        .filter_map(|k| {
            let mut parts = k.strip_prefix(WCD)?.split('.');
            let device = parts.next()?.parse().ok()?;
            let kind = match parts.next()? {
                PPP => PPP,
                IPC => IPC,
                _ => return None,
            };
            let n = parts.next()?.parse().ok()?;
            parts.next()?;
            Some((device, kind, n))
        })
        .collect()
}

fn object(device: u32, kind: &str, n: u32) -> String {
    format!("{WCD}{device}.{kind}.{n}.")
}

fn value<'a>(p: &'a Params, path: &str) -> &'a str {
    p.get(path).map_or("", |v| v.0.as_str())
}

/// Parameter pertama di bawah `prefix` yang namanya memenuhi syarat.
fn leaf<'a>(p: &'a Params, prefix: &str, wanted: impl Fn(&str) -> bool) -> Option<&'a str> {
    p.keys()
        .find(|k| k.strip_prefix(prefix).is_some_and(&wanted))
        .map(String::as_str)
}

fn service_leaf<'a>(p: &'a Params, c: &str) -> Option<&'a str> {
    leaf(p, c, |l| {
        !l.contains('.') && l.to_ascii_lowercase().ends_with("servicelist")
    })
}

/// VLAN pada objek koneksi: `VLANID`, atau bentuk vendor (`X_HW_VLAN`, `X_ZTE-COM_VLANID`, …).
fn vlan_leaf<'a>(p: &'a Params, c: &str) -> Option<&'a str> {
    let vendor = |l: &str| {
        let l = l.to_ascii_uppercase();
        !l.contains('.')
            && ["_VLANID", "_VLAN", "_VLANIDMARK"]
                .iter()
                .any(|e| l.ends_with(e))
    };
    leaf(p, c, |l| l == "VLANID").or_else(|| leaf(p, c, vendor))
}

/// VLAN pada link config milik WANConnectionDevice (CT-COM, CMCC, FiberHome).
fn link_vlan_leaf(p: &Params, device: u32) -> Option<&str> {
    let prefix = format!("{WCD}{device}.");
    let gpon = |end: &'static str| {
        move |l: &str| l.starts_with("X_") && l.contains("GponLinkConfig.") && l.ends_with(end)
    };
    leaf(p, &prefix, gpon(".VLANIDMark")).or_else(|| leaf(p, &prefix, gpon(".VLANID")))
}

/// Bagian terakhir path tanpa tanda baca dan huruf besar, agar ejaan vendor bisa dibandingkan
/// (`X_ZTE-COM_8021P`, `802-1pMark`, `X_HW_VlanMux8021p`).
pub(crate) fn plain_leaf(l: &str) -> String {
    l.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn own_leaf<'a>(p: &'a Params, c: &str, ends: &[&str]) -> Option<&'a str> {
    leaf(p, c, |l| {
        !l.contains('.') && ends.iter().any(|e| plain_leaf(l).ends_with(e))
    })
}

fn link_leaf<'a>(p: &'a Params, device: u32, ends: &[&str]) -> Option<&'a str> {
    leaf(p, &format!("{WCD}{device}."), |l| {
        l.split_once('.').is_some_and(|(o, l)| {
            o.starts_with("X_") && o.contains("ponLinkConfig") && ends.contains(&&*plain_leaf(l))
        })
    })
}

const VLAN_ENABLE: &[&str] = &["vlanenable"];
const VLAN_MODE: &[&str] = &["vlanmode"];

fn priority_leaf<'a>(p: &'a Params, device: u32, c: &str) -> Option<&'a str> {
    own_leaf(p, c, &["8021p", "8021pmark", "hwpri"])
        .or_else(|| link_leaf(p, device, &["8021pmark", "8021p"]))
}

fn ip_mode_leaf<'a>(p: &'a Params, c: &str) -> Option<&'a str> {
    own_leaf(p, c, &["ipmode"])
}

fn on(v: &str) -> bool {
    matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true")
}

#[derive(Debug, Serialize, PartialEq, Clone)]
pub struct Port {
    /// `lan1`, `ssid5`.
    pub id: String,
    pub label: String,
    #[serde(skip)]
    path: String,
}

/// Port LAN dan SSID yang bisa diikat ke WAN.
pub fn ports(p: &Params) -> Vec<Port> {
    const ETH: &str = "InternetGatewayDevice.LANDevice.1.LANEthernetInterfaceConfig.";
    const WLAN: &str = "InternetGatewayDevice.LANDevice.1.WLANConfiguration.";
    let numbers = |table: &str| -> BTreeSet<u32> {
        p.keys()
            .filter_map(|k| k.strip_prefix(table)?.split_once('.')?.0.parse().ok())
            .collect()
    };
    let lan = numbers(ETH).into_iter().map(|n| Port {
        id: format!("lan{n}"),
        label: format!("LAN {n}"),
        path: format!("{ETH}{n}"),
    });
    let wifi = numbers(WLAN).into_iter().map(|n| {
        let name = value(p, &format!("{WLAN}{n}.SSID"));
        Port {
            id: format!("ssid{n}"),
            label: if name.is_empty() {
                format!("WiFi {n}")
            } else {
                format!("WiFi {n} ({name})")
            },
            path: format!("{WLAN}{n}"),
        }
    });
    lan.chain(wifi).collect()
}

/// Parameter ikatan port: satu saklar per port (Huawei) atau satu daftar path (vendor lain).
enum Bind<'a> {
    Switches(Vec<(&'a str, String)>),
    List(&'a str),
}

fn bind_leaf<'a>(p: &'a Params, c: &str) -> Option<Bind<'a>> {
    let switches: Vec<_> = p
        .keys()
        .filter_map(|k| {
            let l = k.strip_prefix(c)?.strip_prefix("X_HW_LANBIND.")?;
            let id = l.strip_suffix("Enable")?.to_ascii_lowercase();
            Some((k.as_str(), id))
        })
        .collect();
    if !switches.is_empty() {
        return Some(Bind::Switches(switches));
    }
    own_leaf(p, c, &["laninterface"]).map(Bind::List)
}

/// Isi daftar path dipecah; sebagian vendor menulis titik di akhir tiap path.
fn listed(v: &str) -> BTreeSet<&str> {
    v.split([',', ' '])
        .map(|x| x.trim().trim_end_matches('.'))
        .filter(|x| !x.is_empty())
        .collect()
}

fn bound(p: &Params, c: &str) -> Vec<String> {
    let all = ports(p);
    match bind_leaf(p, c) {
        Some(Bind::Switches(s)) => s
            .iter()
            .filter(|(k, _)| on(value(p, k)))
            .map(|(_, id)| {
                all.iter()
                    .find(|x| x.id == *id)
                    .map_or_else(|| id.to_uppercase(), |x| x.label.clone())
            })
            .collect(),
        Some(Bind::List(k)) => {
            let have = listed(value(p, k));
            all.iter()
                .filter(|x| have.contains(x.path.as_str()))
                .map(|x| x.label.clone())
                .collect()
        }
        None => vec![],
    }
}

/// TDTC menaruh VLAN pada WANConnectionDevice. Hanya untuk ditampilkan; cara menulis WAN tetap.
fn tdtc_vlan_leaf(p: &Params, device: u32) -> Option<&str> {
    leaf(p, &format!("{WCD}{device}."), |l| l == "X_TDTC_VLAN")
}

fn vlan_of(p: &Params, device: u32, c: &str) -> String {
    [
        vlan_leaf(p, c),
        link_vlan_leaf(p, device),
        tdtc_vlan_leaf(p, device),
    ]
    .into_iter()
    .flatten()
    .map(|k| value(p, k))
    .find(|v| !v.is_empty() && *v != "0")
    .unwrap_or_default()
    .to_string()
}

fn is_management(p: &Params, c: &str) -> bool {
    let service = service_leaf(p, c).map_or("", |k| value(p, k));
    let name = value(p, &format!("{c}Name"));
    [service, name]
        .iter()
        .any(|v| v.to_ascii_uppercase().contains("TR069"))
}

/// `management_ips` = alamat yang dipakai modem berbicara dengan ACS.
pub fn list(p: &Params, management_ips: &[String]) -> Vec<Wan> {
    let all = connections(p);
    all.iter()
        .map(|&(device, kind, n)| {
            let c = object(device, kind, n);
            let at = |l: &str| value(p, &format!("{c}{l}")).to_string();
            let ip = at("ExternalIPAddress");
            let locked = if is_management(p, &c) {
                "membawa layanan TR-069 (jalur ke ACS)"
            } else if !ip.is_empty() && management_ips.contains(&ip) {
                "alamatnya dipakai modem untuk berbicara dengan ACS"
            } else if all.len() == 1 {
                "satu-satunya koneksi WAN"
            } else {
                ""
            };
            let vlan = vlan_of(p, device, &c);
            let enable = own_leaf(p, &c, VLAN_ENABLE).map(|k| on(value(p, k)));
            Wan {
                tag: match enable {
                    Some(false) => "untag",
                    _ if !vlan.is_empty() => "tag",
                    _ => "",
                },
                priority: priority_leaf(p, device, &c)
                    .map_or("", |k| value(p, k))
                    .into(),
                nat: Some(at("NATEnabled"))
                    .filter(|v| !v.is_empty())
                    .map(|v| on(&v)),
                ip_mode: ip_mode_leaf(p, &c)
                    .map_or("", |k| ip_mode_name(value(p, k)))
                    .into(),
                bind: bound(p, &c),
                name: at("Name"),
                kind: if kind == PPP { "PPPoE" } else { "IP" },
                connection_type: at("ConnectionType"),
                vlan,
                service: service_leaf(p, &c).map_or("", |k| value(p, k)).to_string(),
                status: at("ConnectionStatus"),
                enabled: matches!(at("Enable").to_ascii_lowercase().as_str(), "1" | "true"),
                locked: locked.to_string(),
                ip,
                object: c,
            }
        })
        .collect()
}

/// Objek yang harus dihapus untuk membuang koneksi `c`: seluruh WANConnectionDevice bila hanya itu
/// isinya, selain itu koneksinya saja.
pub fn delete_target(p: &Params, c: &str) -> String {
    let all = connections(p);
    let found = all.iter().find(|(d, k, n)| object(*d, k, *n) == c);
    match found {
        Some(&(device, _, _)) if all.iter().filter(|x| x.0 == device).count() == 1 => {
            format!("{WCD}{device}.")
        }
        _ => c.to_string(),
    }
}

fn ip_mode_name(v: &str) -> &str {
    match v {
        "1" => "IPv4",
        "2" => "IPv6",
        "3" => "IPv4 dan IPv6",
        other => other,
    }
}

pub const MODES: &[&str] = &["pppoe", "dhcp", "static", "bridge", "bridge_ip"];
/// TR069 sengaja tidak ada: WAN kedua untuk TR-069 bisa memindahkan jalur modem ke ACS.
pub const SERVICES: &[&str] = &["INTERNET", "IPTV", "VOIP", "OTHER"];

/// Pengaturan `add_wan` di luar VLAN dan akun. Disimpan bersama workflow.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Options {
    pub untagged: bool,
    pub service: String,
    pub no_nat: bool,
    pub priority: Option<u8>,
    /// `ipv4`, `ipv6`, `dual`; kosong = bawaan modem.
    pub ip_mode: String,
    pub mtu: Option<u16>,
    /// Port yang diikat (`lan1`, `ssid2`); kosong = tidak diubah.
    pub bind: Vec<String>,
    pub ip: String,
    pub mask: String,
    pub gateway: String,
    pub dns: String,
}

#[derive(Debug, Deserialize)]
pub struct Request {
    /// Salah satu `MODES`.
    pub mode: String,
    #[serde(default)]
    pub vlan: u32,
    #[serde(flatten)]
    pub options: Options,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
}

fn check_options(p: &Params, mode: &str, o: &mut Options) -> Result<(), String> {
    if o.service.is_empty() {
        o.service = "INTERNET".into();
    }
    if !SERVICES.contains(&o.service.as_str()) {
        return Err(format!(
            "layanan harus salah satu dari {}",
            SERVICES.join(", ")
        ));
    }
    if o.priority.is_some_and(|v| v > 7) {
        return Err("prioritas 802.1p harus 0–7".into());
    }
    if o.priority.is_some() && o.untagged {
        return Err("prioritas 802.1p hanya berlaku untuk VLAN tag".into());
    }
    if !["", "ipv4", "ipv6", "dual"].contains(&o.ip_mode.as_str()) {
        return Err("mode IP harus ipv4, ipv6, atau dual".into());
    }
    if o.mtu.is_some_and(|v| !(576..=1500).contains(&v)) {
        return Err("MTU harus 576–1500".into());
    }
    let known = ports(p);
    if let Some(b) = o.bind.iter().find(|b| !known.iter().any(|x| x.id == **b)) {
        return Err(format!("port {b} tidak ada di modem ini"));
    }
    if mode == "static" {
        let v4 = |v: &str| v.parse::<std::net::Ipv4Addr>();
        let ip = v4(&o.ip).map_err(|_| "alamat IP tidak valid")?;
        let mask = u32::from(v4(&o.mask).map_err(|_| "subnet mask tidak valid")?);
        let gateway = v4(&o.gateway).map_err(|_| "gateway tidak valid")?;
        if mask == 0 || mask.leading_ones() + mask.trailing_zeros() != 32 {
            return Err("subnet mask tidak valid".into());
        }
        if u32::from(ip) & mask != u32::from(gateway) & mask {
            return Err("gateway harus satu subnet dengan alamat IP".into());
        }
        let dns: Vec<&str> = o.dns.split([',', ' ']).filter(|x| !x.is_empty()).collect();
        if dns.len() > 3 || dns.iter().any(|d| v4(d).is_err()) {
            return Err("DNS berisi alamat IP, pisahkan dengan koma (maks 3)".into());
        }
        o.dns = dns.join(",");
    } else {
        (o.ip, o.mask, o.gateway, o.dns) = Default::default();
    }
    Ok(())
}

/// Permintaan pengguna → (args tersimpan, kata sandi).
pub fn validate(
    data_model: &str,
    p: &Params,
    r: &Request,
) -> Result<(Args, Option<String>), String> {
    if data_model == "tr181" {
        return Err("tambah WAN belum didukung untuk modem TR-181".into());
    }
    if !p.keys().any(|k| k.starts_with(WCD)) {
        return Err("data WAN belum dilaporkan modem, segarkan parameter dulu".into());
    }
    if !MODES.contains(&r.mode.as_str()) {
        return Err(format!("mode harus salah satu dari {}", MODES.join(", ")));
    }
    let mut o = r.options.clone();
    let vlan = if o.untagged {
        None
    } else {
        let v = u16::try_from(r.vlan)
            .ok()
            .filter(|v| (1..=4094).contains(v))
            .ok_or("VLAN harus 1–4094")?;
        if let Some(w) = list(p, &[]).iter().find(|w| w.vlan == v.to_string()) {
            return Err(format!("VLAN {v} sudah dipakai WAN {}", w.name));
        }
        Some(v)
    };
    check_options(p, &r.mode, &mut o)?;
    let (mut username, mut password) = (None, None);
    if r.mode == "pppoe" {
        let user = r.username.trim();
        if user.is_empty() || user.len() > 64 || user.chars().any(char::is_control) {
            return Err("nama pengguna PPPoE wajib (maks 64 karakter)".into());
        }
        if r.password.is_empty()
            || r.password.len() > 64
            || r.password.chars().any(char::is_control)
        {
            return Err("kata sandi PPPoE wajib (maks 64 karakter)".into());
        }
        username = Some(user.to_string());
        password = Some(r.password.clone());
    }
    let args = Args {
        vlan,
        username,
        has_password: password.is_some(),
        mode: Some(r.mode.clone()),
        wan: Some(o),
        ..Args::default()
    };
    Ok((args, password))
}

/// Tipe koneksi ter-routing: ikuti yang sudah dipakai modem ini, selain itu standar `IP_Routed`.
fn routed_type(p: &Params, kind: &str) -> String {
    connections(p)
        .iter()
        .filter(|x| x.1 == kind)
        .map(|&(d, k, n)| value(p, &format!("{}ConnectionType", object(d, k, n))))
        .find(|v| v.ends_with("Routed"))
        .unwrap_or("IP_Routed")
        .to_string()
}

pub fn plan(p: &Params, args: &Args, memo: &mut Memo) -> Step {
    let Some(mode) = args.mode.as_deref() else {
        return Step::Fail("mode kosong".into());
    };
    let fallback = Options {
        service: "INTERNET".into(),
        ..Options::default()
    };
    let o = args.wan.as_ref().unwrap_or(&fallback);
    if args.vlan.is_none() && !o.untagged {
        return Step::Fail("VLAN kosong".into());
    }
    let kind = match mode {
        "dhcp" | "static" | "bridge_ip" => IPC,
        _ => PPP,
    };
    if !p.keys().any(|k| k.starts_with(WCD)) {
        if memo.probed {
            return Step::Fail("data WAN tidak dilaporkan modem".into());
        }
        memo.probed = true;
        return Step::Refresh(vec![WCD.into()], "ambil data WAN".into());
    }
    let all = connections(p);
    // WCD yang diisi = yang muncul setelah workflow ini menambah; dipilih sekali lalu diingat, agar
    // objek lama (termasuk yang kosong) tidak tersentuh.
    let reported: BTreeSet<u32> = p
        .keys()
        .filter_map(|k| k.strip_prefix(WCD)?.split_once('.')?.0.parse().ok())
        .collect();
    let device = match memo.device {
        Some(d) => d,
        None if memo.adds == 0 => {
            memo.adds += 1;
            memo.before = reported.into_iter().collect();
            return Step::Add(WCD.into(), "tambah WANConnectionDevice".into());
        }
        None => {
            let Some(d) = reported.into_iter().find(|d| !memo.before.contains(d)) else {
                return Step::Fail("WANConnectionDevice baru tidak muncul".into());
            };
            memo.device = Some(d);
            d
        }
    };
    let table = format!("{WCD}{device}.{kind}.");
    let Some(n) = all
        .iter()
        .filter(|x| x.0 == device && x.1 == kind)
        .map(|x| x.2)
        .min()
    else {
        if memo.adds_ppp >= 1 {
            return Step::Fail(format!("{kind} baru tidak muncul setelah ditambah"));
        }
        memo.adds_ppp += 1;
        return Step::Add(table, format!("tambah {kind}"));
    };
    let c = format!("{table}{n}.");
    let connection_type = match mode {
        "bridge" => "PPPoE_Bridged".to_string(),
        "bridge_ip" => "IP_Bridged".to_string(),
        _ => routed_type(p, kind),
    };
    let mut want: Vec<(String, String, &'static str)> = vec![
        (format!("{c}Enable"), "true".into(), "boolean"),
        (format!("{c}ConnectionType"), connection_type, "string"),
    ];
    match vlan_items(p, device, &c, args.vlan) {
        Some(items) => want.extend(items),
        None => {
            return Step::Fail("modem tidak melaporkan parameter VLAN; isi VLAN manual".into());
        }
    }
    if !mode.starts_with("bridge") {
        want.push((format!("{c}NATEnabled"), (!o.no_nat).to_string(), "boolean"));
    }
    if let Some(path) = service_leaf(p, &c) {
        want.push((path.to_string(), o.service.clone(), "string"));
    }
    let addressing = format!("{c}AddressingType");
    match mode {
        "dhcp" if p.contains_key(&addressing) => {
            want.push((addressing, "DHCP".into(), "string"));
        }
        "static" => {
            want.push((addressing, "Static".into(), "string"));
            for (l, v) in [
                ("ExternalIPAddress", &o.ip),
                ("SubnetMask", &o.mask),
                ("DefaultGateway", &o.gateway),
                ("DNSServers", &o.dns),
            ] {
                if !v.is_empty() {
                    want.push((format!("{c}{l}"), v.clone(), "string"));
                }
            }
        }
        _ => {}
    }
    if let Some(user) = args.username.as_deref() {
        want.push((format!("{c}Username"), user.into(), "string"));
    }
    let todo: Vec<_> = want
        .into_iter()
        .filter(|(path, v, typ)| !p.get(path.as_str()).is_some_and(|cur| same(&cur.0, v, typ)))
        .map(|(path, v, typ)| (path, Some(v), typ))
        .collect();
    if !todo.is_empty() {
        if memo.sets >= 2 {
            return Step::Fail("modem tidak menerapkan pengaturan WAN".into());
        }
        memo.sets += 1;
        return Step::Set(todo, "isi parameter WAN".into());
    }
    if args.has_password && !memo.pw_set {
        memo.pw_set = true;
        return Step::Set(
            vec![(format!("{c}Password"), None, "string")],
            "set kata sandi PPPoE".into(),
        );
    }
    // Pelengkap satu per satu: yang ditolak modem dilewati dan disebut, WAN-nya tetap jadi.
    if let Some(label) = memo.trying.take()
        && EXTRAS
            .get(memo.extra.wrapping_sub(1))
            .and_then(|x| extra_items(p, device, &c, kind, o, x))
            .is_some_and(|items| !items.is_empty())
    {
        memo.skipped.push(format!("{label} tidak diterapkan modem"));
    }
    while let Some(x) = EXTRAS.get(memo.extra) {
        memo.extra += 1;
        if !x.wanted(o) {
            continue;
        }
        match extra_items(p, device, &c, kind, o, x) {
            None => memo
                .skipped
                .push(format!("{} tidak didukung modem", x.label())),
            Some(items) if items.is_empty() => {}
            Some(items) => {
                memo.trying = Some(x.label().into());
                return Step::Set(items, format!("atur {}", x.label()));
            }
        }
    }
    let tag = match args.vlan {
        Some(v) => format!("VLAN {v}"),
        None => "tanpa tag".into(),
    };
    let mut note = format!("WAN {mode} {tag} siap (WAN {device})");
    if !memo.skipped.is_empty() {
        note.push_str(&format!(". Dilewati: {}", memo.skipped.join("; ")));
    }
    Step::Done(note)
}

type Item = (String, String, &'static str);

/// Nilai mode VLAN vendor yang dipakai WAN lain di modem ini; arti angkanya berbeda per vendor.
fn mode_like(
    p: &Params,
    skip: u32,
    tagged: bool,
    find: impl Fn(u32, &str) -> Option<String>,
) -> String {
    connections(p)
        .iter()
        // WAN yang sedang dibuat belum bisa jadi contoh.
        .filter(|x| x.0 != skip)
        .filter_map(|&(d, k, n)| {
            let c = object(d, k, n);
            (vlan_of(p, d, &c).is_empty() != tagged).then(|| find(d, &c))?
        })
        .find(|v| !v.is_empty())
        .unwrap_or_else(|| if tagged { "2" } else { "1" }.into())
}

/// `None` = VLAN diminta tetapi modem tidak punya tempatnya.
fn vlan_items(p: &Params, device: u32, c: &str, vlan: Option<u16>) -> Option<Vec<Item>> {
    let tagged = vlan.is_some();
    let id = vlan.unwrap_or(0).to_string();
    let mut out: Vec<Item> = vec![];
    let get = |k: Option<&str>| k.map(|k| value(p, k).to_string());
    let has_own = vlan_leaf(p, c).is_some();
    if let Some(k) = own_leaf(p, c, VLAN_ENABLE) {
        out.push((k.into(), tagged.to_string(), "boolean"));
    }
    if let Some(k) = own_leaf(p, c, VLAN_MODE) {
        let v = mode_like(p, device, tagged, |_, c| get(own_leaf(p, c, VLAN_MODE)));
        out.push((k.into(), v, "unsignedInt"));
    }
    if let Some(k) = vlan_leaf(p, c) {
        // Tanpa tag dan ada saklarnya: nomor VLAN dibiarkan, sebagian modem menolak 0.
        if tagged || out.is_empty() {
            out.push((k.into(), id, "unsignedInt"));
        }
    } else if let Some(k) = link_vlan_leaf(p, device) {
        let link = &k[..k.rfind('.').map_or(0, |i| i + 1)];
        if p.contains_key(&format!("{link}Enable")) {
            out.push((format!("{link}Enable"), "true".into(), "boolean"));
        }
        let has_mode = p.contains_key(&format!("{link}Mode"));
        if has_mode {
            let v = mode_like(p, device, tagged, |d, _| get(link_leaf(p, d, &["mode"])));
            out.push((format!("{link}Mode"), v, "unsignedInt"));
        }
        if tagged || !has_mode {
            out.push((k.into(), id, "unsignedInt"));
        }
    }
    let placed = has_own || link_vlan_leaf(p, device).is_some();
    (placed || !tagged).then_some(out)
}

enum Extra {
    Priority,
    IpMode,
    Mtu,
    Bind,
}
const EXTRAS: &[Extra] = &[Extra::Priority, Extra::IpMode, Extra::Mtu, Extra::Bind];

impl Extra {
    fn label(&self) -> &'static str {
        match self {
            Self::Priority => "prioritas 802.1p",
            Self::IpMode => "mode IP",
            Self::Mtu => "MTU",
            Self::Bind => "ikatan port",
        }
    }
    fn wanted(&self, o: &Options) -> bool {
        match self {
            Self::Priority => o.priority.is_some(),
            Self::IpMode => !o.ip_mode.is_empty(),
            Self::Mtu => o.mtu.is_some(),
            Self::Bind => !o.bind.is_empty(),
        }
    }
}

/// Yang belum sesuai untuk satu pelengkap; `None` = modem tidak punya parameternya.
#[allow(clippy::type_complexity)]
fn extra_items(
    p: &Params,
    device: u32,
    c: &str,
    kind: &str,
    o: &Options,
    x: &Extra,
) -> Option<Vec<(String, Option<String>, &'static str)>> {
    let items: Vec<Item> = match x {
        Extra::Priority => vec![(
            priority_leaf(p, device, c)?.into(),
            o.priority?.to_string(),
            "unsignedInt",
        )],
        Extra::Mtu => {
            let k = format!(
                "{c}{}",
                if kind == PPP {
                    "MaxMRUSize"
                } else {
                    "MaxMTUSize"
                }
            );
            p.contains_key(&k).then_some(())?;
            vec![(k, o.mtu?.to_string(), "unsignedInt")]
        }
        Extra::IpMode => ip_mode_items(p, c, &o.ip_mode)?,
        Extra::Bind => match bind_leaf(p, c)? {
            Bind::Switches(s) => s
                .into_iter()
                .map(|(k, id)| (k.into(), o.bind.contains(&id).to_string(), "boolean"))
                .collect(),
            Bind::List(k) => {
                let all = ports(p);
                let want: Vec<&str> = all
                    .iter()
                    .filter(|x| o.bind.contains(&x.id))
                    .map(|x| x.path.as_str())
                    .collect();
                if listed(value(p, k)) == want.iter().copied().collect() {
                    return Some(vec![]);
                }
                // Ikuti cara modem ini menulis path (dengan atau tanpa titik akhir).
                let dotted = connections(p).iter().any(|&(d, kd, n)| {
                    own_leaf(p, &object(d, kd, n), &["laninterface"])
                        .is_some_and(|k| value(p, k).ends_with('.'))
                });
                let end = if dotted { "." } else { "" };
                let v: Vec<String> = want.iter().map(|w| format!("{w}{end}")).collect();
                vec![(k.into(), v.join(","), "string")]
            }
        },
    };
    Some(
        items
            .into_iter()
            .filter(|(k, v, t)| !p.get(k).is_some_and(|cur| same(&cur.0, v, t)))
            .map(|(k, v, t)| (k, Some(v), t))
            .collect(),
    )
}

fn ip_mode_items(p: &Params, c: &str, mode: &str) -> Option<Vec<Item>> {
    if let Some(k) = ip_mode_leaf(p, c) {
        let sample = std::iter::once(value(p, k).to_string())
            .chain(connections(p).iter().map(|&(d, kd, n)| {
                ip_mode_leaf(p, &object(d, kd, n)).map_or(String::new(), |k| value(p, k).into())
            }))
            .find(|v| !v.is_empty());
        let words = match &sample {
            Some(v) => v.parse::<i64>().is_err(),
            None => k.contains("X_ZTE"),
        };
        let v = match (mode, words) {
            ("ipv4", true) => "IPv4",
            ("ipv6", true) => "IPv6",
            (_, true) => "Both",
            ("ipv4", false) => "1",
            ("ipv6", false) => "2",
            _ => "3",
        };
        return Some(vec![(
            k.into(),
            v.into(),
            if words { "string" } else { "unsignedInt" },
        )]);
    }
    let v6 = own_leaf(p, c, &["ipv6enable"])?;
    let mut out = vec![(v6.to_string(), (mode != "ipv4").to_string(), "boolean")];
    if let Some(v4) = own_leaf(p, c, &["ipv4enable"]) {
        out.push((v4.into(), (mode != "ipv6").to_string(), "boolean"));
    }
    Some(out)
}

/// Pelengkap yang parameternya terlihat pada WAN yang sudah ada. Petunjuk untuk form, bukan larangan.
fn support(p: &Params) -> serde_json::Value {
    let all: Vec<_> = connections(p)
        .into_iter()
        .map(|(d, k, n)| (d, object(d, k, n)))
        .collect();
    let any = |f: &dyn Fn(u32, &str) -> bool| all.iter().any(|(d, c)| f(*d, c));
    json!({
        "priority": any(&|d, c| priority_leaf(p, d, c).is_some()),
        "ip_mode": any(&|_, c| ip_mode_leaf(p, c).or(own_leaf(p, c, &["ipv6enable"])).is_some()),
        "bind": any(&|_, c| bind_leaf(p, c).is_some()),
        "service": any(&|_, c| service_leaf(p, c).is_some()),
    })
}

fn bad(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}

fn fail(e: String) -> Response {
    tracing::error!(error = %e, "wan: query gagal");
    StatusCode::SERVICE_UNAVAILABLE.into_response()
}

/// Alamat yang dipakai modem menuju ACS: IP Inform terakhir dan host URL Connection Request.
async fn management_ips(s: &Shared, key: &str, p: &Params) -> Result<Vec<String>, String> {
    let row = sqlx::query("SELECT last_ip FROM acs_devices WHERE device_key = $1")
        .bind(key.to_string())
        .fetch_optional(&s.pool)
        .await
        .map_err(|e| e.to_string())?;
    let mut out: Vec<String> = row
        .and_then(|r| r.try_get::<Option<String>, _>("last_ip").ok().flatten())
        .into_iter()
        .collect();
    let url = value(
        p,
        "InternetGatewayDevice.ManagementServer.ConnectionRequestURL",
    );
    if let Some(host) = url
        .split_once("://")
        .and_then(|(_, rest)| rest.split(['/', ':']).next())
    {
        out.push(host.to_string());
    }
    Ok(out)
}

fn plain(p: &crate::devconfig::Params) -> Params {
    p.iter()
        .map(|(k, v)| (k.clone(), (v.value.clone(), v.secret)))
        .collect()
}

async fn index(State(s): State<Shared>, Path(key): Path<String>) -> Response {
    let Some(a) = context(&s) else {
        return bad(
            StatusCode::SERVICE_UNAVAILABLE,
            "hanya tersedia di mode mandiri",
        );
    };
    let d = match load(&a, &key).await {
        Ok(Some(d)) => d,
        Ok(None) => return StatusCode::NOT_FOUND.into_response(),
        Err(e) => return fail(e),
    };
    let p = plain(&d.params);
    let ips = match management_ips(&s, &key, &p).await {
        Ok(v) => v,
        Err(e) => return fail(e),
    };
    Json(json!({
        "can_add": d.data_model != "tr181" && p.keys().any(|k| k.starts_with(WCD)),
        "wans": list(&p, &ips),
        "ports": ports(&p),
        "services": SERVICES,
        "support": support(&p),
    }))
    .into_response()
}

async fn create(
    State(s): State<Shared>,
    Extension(who): Extension<Principal>,
    Path(key): Path<String>,
    Json(b): Json<Request>,
) -> Response {
    let Some(a) = context(&s) else {
        return bad(
            StatusCode::SERVICE_UNAVAILABLE,
            "hanya tersedia di mode mandiri",
        );
    };
    let d = match load(&a, &key).await {
        Ok(Some(d)) => d,
        Ok(None) => return StatusCode::NOT_FOUND.into_response(),
        Err(e) => return fail(e),
    };
    let (args, password) = match validate(&d.data_model, &plain(&d.params), &b) {
        Ok(v) => v,
        Err(e) => return bad(StatusCode::BAD_REQUEST, &e),
    };
    let id = match a.device_maker(&key).await {
        Ok(Some((id, _))) => id,
        Ok(None) => return StatusCode::NOT_FOUND.into_response(),
        Err(e) => return fail(e),
    };
    match a
        .create_workflow(id, KIND, &args, password.as_deref(), &who.username, false)
        .await
    {
        Ok(Some(w)) => {
            tracing::info!(workflow = w, device = %key, by = %who.username, "tambah WAN diminta");
            Json(json!({ "id": w })).into_response()
        }
        Ok(None) => bad(StatusCode::CONFLICT, "tambah WAN sebelumnya masih diproses"),
        Err(e) => bad(StatusCode::BAD_REQUEST, &e),
    }
}

#[derive(Deserialize)]
struct Remove {
    object: String,
}

async fn remove(
    State(s): State<Shared>,
    Extension(who): Extension<Principal>,
    Path(key): Path<String>,
    Json(b): Json<Remove>,
) -> Response {
    let Some(a) = context(&s) else {
        return bad(
            StatusCode::SERVICE_UNAVAILABLE,
            "hanya tersedia di mode mandiri",
        );
    };
    let d = match load(&a, &key).await {
        Ok(Some(d)) => d,
        Ok(None) => return StatusCode::NOT_FOUND.into_response(),
        Err(e) => return fail(e),
    };
    let p = plain(&d.params);
    let ips = match management_ips(&s, &key, &p).await {
        Ok(v) => v,
        Err(e) => return fail(e),
    };
    let Some(wan) = list(&p, &ips).into_iter().find(|w| w.object == b.object) else {
        return bad(StatusCode::NOT_FOUND, "koneksi WAN tidak ditemukan");
    };
    if !wan.locked.is_empty() {
        return bad(
            StatusCode::CONFLICT,
            &format!("WAN ini tidak boleh dihapus: {}", wan.locked),
        );
    }
    let target = delete_target(&p, &wan.object);
    tracing::info!(device = %key, object = %target, by = %who.username, "hapus WAN diminta");
    let new = NewTask {
        device_key: key.clone(),
        request: AcsRequest::DeleteObject {
            object: target,
            parameter_key: String::new(),
        },
        priority: 0,
        expires_in_secs: Some(3600),
        max_attempts: None,
        idempotency_key: None,
        created_by: Some(who.username.clone()),
    };
    match a.tasks.create(new).await {
        Ok((v, _)) => Json(v).into_response(),
        Err(e) => bad(StatusCode::BAD_REQUEST, &e.to_string()),
    }
}

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/devices/{key}/wans", get(index).post(create))
        .route("/devices/{key}/wans/delete", post(remove))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(items: &[(&str, &str)]) -> Params {
        items
            .iter()
            .map(|(k, v)| (format!("{WCD}{k}"), (v.to_string(), false)))
            .collect()
    }

    /// Bentuk yang dilaporkan FiberHome HG6045F3.
    fn fiberhome() -> Params {
        params(&[
            ("1.WANIPConnection.1.Name", "1_TR069_VOIP_R_VID_1010"),
            ("1.WANIPConnection.1.X_FH_ServiceList", "TR069,VOIP"),
            ("1.WANIPConnection.1.VLANID", "1010"),
            ("2.WANPPPConnection.1.Name", "2_INTERNET_R_VID_30"),
            ("2.WANPPPConnection.1.ConnectionType", "PPPoE_Routed"),
            ("2.WANPPPConnection.1.X_FH_ServiceList", "INTERNET"),
            ("2.WANPPPConnection.1.VLANID", "30"),
        ])
    }

    fn request(mode: &str, vlan: u32) -> Request {
        Request {
            mode: mode.into(),
            vlan,
            options: Options::default(),
            username: "pelanggan".into(),
            password: "rahasia".into(),
        }
    }

    /// Jalankan rencana sampai selesai pada modem tiruan yang mengisi koneksi baru dengan `leaves`.
    fn drive(mut p: Params, r: &Request, kind: &str, leaves: &[(&str, &str)]) -> (Params, String) {
        let (args, _) = validate("tr098", &p, r).unwrap();
        let mut memo = Memo::default();
        for _ in 0..20 {
            match plan(&p, &args, &mut memo) {
                Step::Add(t, _) if t == WCD => {
                    p.extend(params(&[("9.WANPPPConnectionNumberOfEntries", "0")]));
                }
                Step::Add(t, _) => {
                    assert_eq!(t, format!("{WCD}9.{kind}."));
                    for (l, v) in leaves {
                        let k = if l.contains("LinkConfig") {
                            format!("{WCD}9.{l}")
                        } else {
                            format!("{t}1.{l}")
                        };
                        p.insert(k, (v.to_string(), false));
                    }
                }
                Step::Set(items, _) => {
                    for (k, v, _) in items {
                        p.insert(k, (v.unwrap_or_default(), false));
                    }
                }
                Step::Done(note) => return (p, note),
                other => panic!("{other:?}"),
            }
        }
        panic!("tidak selesai");
    }

    fn with_ports(mut p: Params) -> Params {
        for k in [
            "LANEthernetInterfaceConfig.1.Enable",
            "LANEthernetInterfaceConfig.2.Enable",
            "WLANConfiguration.1.SSID",
        ] {
            p.insert(
                format!("InternetGatewayDevice.LANDevice.1.{k}"),
                ("1".into(), false),
            );
        }
        p
    }

    #[test]
    fn huawei_tag_priority_and_port_switches() {
        let mut r = request("pppoe", 30);
        r.options.priority = Some(3);
        r.options.ip_mode = "dual".into();
        r.options.bind = vec!["lan2".into(), "ssid1".into()];
        let (p, note) = drive(
            with_ports(fiberhome().into_iter().take(3).collect()),
            &r,
            PPP,
            &[
                ("Enable", "0"),
                ("X_HW_VLAN", "0"),
                ("X_HW_VlanEnable", "0"),
                ("X_HW_VlanMux8021p", "0"),
                ("X_HW_SERVICELIST", ""),
                ("X_HW_IPv6Enable", "0"),
                ("X_HW_LANBIND.Lan1Enable", "1"),
                ("X_HW_LANBIND.Lan2Enable", "0"),
                ("X_HW_LANBIND.SSID1Enable", "0"),
            ],
        );
        let at = |l: &str| value(&p, &format!("{WCD}9.{PPP}.1.{l}")).to_string();
        assert_eq!(at("X_HW_VLAN"), "30");
        assert_eq!(at("X_HW_VlanEnable"), "true");
        assert_eq!(at("X_HW_VlanMux8021p"), "3");
        assert_eq!(at("X_HW_IPv6Enable"), "true");
        assert_eq!(at("X_HW_LANBIND.Lan1Enable"), "false");
        assert_eq!(at("X_HW_LANBIND.Lan2Enable"), "true");
        assert_eq!(at("X_HW_LANBIND.SSID1Enable"), "true");
        assert!(!note.contains("Dilewati"), "{note}");
        let w = list(&p, &[]);
        let w = w.last().unwrap();
        assert_eq!(
            (w.tag, w.vlan.as_str(), w.priority.as_str()),
            ("tag", "30", "3")
        );
        assert_eq!(w.bind, ["LAN 2", "WiFi 1 (1)"]);
    }

    #[test]
    fn untagged_bridge_and_path_list_with_unsupported_extras_named() {
        let mut r = request("bridge_ip", 0);
        r.options.untagged = true;
        r.options.service = "IPTV".into();
        r.options.mtu = Some(1500);
        r.options.bind = vec!["lan1".into()];
        let (p, note) = drive(
            with_ports(fiberhome()),
            &r,
            IPC,
            &[
                ("X_CT-COM_ServiceList", ""),
                ("X_CT-COM_LanInterface", ""),
                ("X_CT-COM_WANGponLinkConfig.Mode", "2"),
                ("X_CT-COM_WANGponLinkConfig.VLANIDMark", "0"),
            ],
        );
        let c = format!("{WCD}9.{IPC}.1.");
        assert_eq!(value(&p, &format!("{c}ConnectionType")), "IP_Bridged");
        assert_eq!(value(&p, &format!("{c}X_CT-COM_ServiceList")), "IPTV");
        assert_eq!(
            value(&p, &format!("{WCD}9.X_CT-COM_WANGponLinkConfig.Mode")),
            "1"
        );
        assert_eq!(
            value(&p, &format!("{c}X_CT-COM_LanInterface")),
            "InternetGatewayDevice.LANDevice.1.LANEthernetInterfaceConfig.1"
        );
        assert!(!p.contains_key(&format!("{c}NATEnabled")));
        assert!(note.contains("MTU tidak didukung modem"), "{note}");
    }

    #[test]
    fn zte_words_and_static_address() {
        let mut r = request("static", 40);
        r.options.ip_mode = "dual".into();
        (r.options.ip, r.options.mask) = ("10.1.1.2".into(), "255.255.255.0".into());
        (r.options.gateway, r.options.dns) = ("10.1.1.1".into(), "8.8.8.8, 1.1.1.1".into());
        r.options.no_nat = true;
        let (p, _) = drive(
            fiberhome(),
            &r,
            IPC,
            &[
                ("X_ZTE-COM_VLANEnable", "0"),
                ("X_ZTE-COM_VLANID", "0"),
                ("X_ZTE-COM_IPMode", ""),
            ],
        );
        let at = |l: &str| value(&p, &format!("{WCD}9.{IPC}.1.{l}")).to_string();
        assert_eq!(at("X_ZTE-COM_IPMode"), "Both");
        assert_eq!(at("AddressingType"), "Static");
        assert_eq!(at("DNSServers"), "8.8.8.8,1.1.1.1");
        assert_eq!(at("NATEnabled"), "false");

        r.vlan = 41;
        r.options.gateway = "10.2.1.1".into();
        assert!(validate("tr098", &p, &r).is_err());
        r.options.gateway = "10.1.1.1".into();
        r.options.mask = "255.0.255.0".into();
        assert!(validate("tr098", &p, &r).is_err());
    }

    #[test]
    fn rejects_bad_options() {
        let p = with_ports(fiberhome());
        for f in [
            (|o: &mut Options| o.priority = Some(8)) as fn(&mut Options),
            |o| o.service = "TR069".into(),
            |o| o.bind = vec!["lan9".into()],
            |o| o.mtu = Some(100),
            |o| (o.untagged, o.priority) = (true, Some(1)),
        ] {
            let mut r = request("dhcp", 40);
            f(&mut r.options);
            assert!(validate("tr098", &p, &r).is_err(), "{:?}", r.options);
        }
    }

    #[test]
    fn management_wan_is_locked_and_delete_takes_whole_device() {
        let p = fiberhome();
        let wans = list(&p, &[]);
        assert_eq!(wans.len(), 2);
        assert!(wans[0].locked.contains("TR-069"));
        assert_eq!(wans[0].vlan, "1010");
        assert_eq!(wans[1].locked, "");
        assert_eq!(delete_target(&p, &wans[1].object), format!("{WCD}2."));
    }

    #[test]
    fn rejects_used_vlan_and_missing_password() {
        let p = fiberhome();
        assert!(validate("tr098", &p, &request("pppoe", 30)).is_err());
        assert!(validate("tr181", &p, &request("pppoe", 40)).is_err());
        let mut r = request("pppoe", 40);
        r.password.clear();
        assert!(validate("tr098", &p, &r).is_err());
        assert!(
            validate("tr098", &p, &request("dhcp", 40))
                .unwrap()
                .1
                .is_none()
        );
    }

    #[test]
    fn adds_device_then_connection_then_values() {
        let mut p = fiberhome();
        let (args, _) = validate("tr098", &p, &request("pppoe", 40)).unwrap();
        let mut memo = Memo::default();

        assert!(matches!(plan(&p, &args, &mut memo), Step::Add(t, _) if t == WCD));
        p.extend(params(&[("3.WANPPPConnectionNumberOfEntries", "0")]));
        let table = format!("{WCD}3.WANPPPConnection.");
        assert!(matches!(plan(&p, &args, &mut memo), Step::Add(t, _) if t == table));
        p.extend(params(&[
            ("3.WANPPPConnection.1.Enable", "0"),
            ("3.WANPPPConnection.1.VLANID", "0"),
            ("3.WANPPPConnection.1.VLANEnable", "0"),
            ("3.WANPPPConnection.1.X_FH_ServiceList", ""),
        ]));
        let Step::Set(items, _) = plan(&p, &args, &mut memo) else {
            panic!("harus mengisi parameter");
        };
        let want = |l: &str| {
            items
                .iter()
                .find(|i| i.0 == format!("{table}1.{l}"))
                .and_then(|i| i.1.clone())
        };
        assert_eq!(want("VLANID").as_deref(), Some("40"));
        assert_eq!(want("VLANEnable").as_deref(), Some("true"));
        assert_eq!(want("ConnectionType").as_deref(), Some("PPPoE_Routed"));
        assert_eq!(want("X_FH_ServiceList").as_deref(), Some("INTERNET"));
        for (path, v, _) in items {
            p.insert(path, (v.unwrap(), false));
        }
        assert!(matches!(plan(&p, &args, &mut memo), Step::Set(i, _) if i[0].1.is_none()));
        assert!(matches!(plan(&p, &args, &mut memo), Step::Done(_)));
    }
}
