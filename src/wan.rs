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
        !l.contains('.') && (l.ends_with("_VLANID") || l.ends_with("_VLAN"))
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

fn vlan_of(p: &Params, device: u32, c: &str) -> String {
    [vlan_leaf(p, c), link_vlan_leaf(p, device)]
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
            Wan {
                name: at("Name"),
                kind: if kind == PPP { "PPPoE" } else { "IP" },
                connection_type: at("ConnectionType"),
                vlan: vlan_of(p, device, &c),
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

#[derive(Debug, Deserialize)]
pub struct Request {
    /// `pppoe`, `dhcp`, atau `bridge`.
    pub mode: String,
    pub vlan: u32,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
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
    if !["pppoe", "dhcp", "bridge"].contains(&r.mode.as_str()) {
        return Err("mode harus pppoe, dhcp, atau bridge".into());
    }
    let vlan = u16::try_from(r.vlan)
        .ok()
        .filter(|v| (1..=4094).contains(v))
        .ok_or("VLAN harus 1–4094")?;
    if let Some(w) = list(p, &[]).iter().find(|w| w.vlan == vlan.to_string()) {
        return Err(format!("VLAN {vlan} sudah dipakai WAN {}", w.name));
    }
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
        vlan: Some(vlan),
        username,
        has_password: password.is_some(),
        mode: Some(r.mode.clone()),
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
    let (Some(vlan), Some(mode)) = (args.vlan, args.mode.as_deref()) else {
        return Step::Fail("VLAN atau mode kosong".into());
    };
    let kind = if mode == "dhcp" { IPC } else { PPP };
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
    let vlan = vlan.to_string();
    let connection_type = match mode {
        "bridge" => "PPPoE_Bridged".to_string(),
        _ => routed_type(p, kind),
    };
    let mut want: Vec<(String, String, &'static str)> = vec![
        (format!("{c}Enable"), "true".into(), "boolean"),
        (format!("{c}ConnectionType"), connection_type, "string"),
    ];
    if let Some(path) = vlan_leaf(p, &c) {
        for enable in [format!("{c}VLANEnable"), format!("{path}Enable")] {
            if p.contains_key(&enable) {
                want.push((enable, "true".into(), "boolean"));
            }
        }
        want.push((path.to_string(), vlan.clone(), "unsignedInt"));
    } else if let Some(path) = link_vlan_leaf(p, device) {
        let link = &path[..path.rfind('.').map_or(0, |i| i + 1)];
        if p.contains_key(&format!("{link}Enable")) {
            want.push((format!("{link}Enable"), "true".into(), "boolean"));
        }
        if p.contains_key(&format!("{link}Mode")) {
            want.push((format!("{link}Mode"), "2".into(), "unsignedInt"));
        }
        want.push((path.to_string(), vlan.clone(), "unsignedInt"));
    } else {
        return Step::Fail("modem tidak melaporkan parameter VLAN; isi VLAN manual".into());
    }
    if mode != "bridge" {
        want.push((format!("{c}NATEnabled"), "true".into(), "boolean"));
    }
    if let Some(path) = service_leaf(p, &c) {
        want.push((path.to_string(), "INTERNET".into(), "string"));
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
    Step::Done(format!("WAN {mode} VLAN {vlan} siap (WAN {device})"))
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
            crate::nbi::kick(&s, &a, &key).await;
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
        Ok((v, _)) => {
            crate::nbi::kick(&s, &a, &key).await;
            Json(v).into_response()
        }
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
            username: "pelanggan".into(),
            password: "rahasia".into(),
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
