//! Port forwarding (objek `PortMapping`). Menambah dilakukan lewat workflow (tambah objek → isi →
//! verifikasi); menghapus = satu tugas DeleteObject. Hanya koneksi WAN yang dilaporkan modem.

use std::collections::BTreeMap;
use std::net::Ipv4Addr;
use std::sync::LazyLock;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::app::Shared;
use crate::auth::Principal;
use crate::automation_api::{context, load};
use crate::cwmp::model::AcsRequest;
use crate::devconfig::Params;
use crate::tasks::NewTask;
use crate::workflows::Args;

pub const KIND: &str = "port_forward";

#[derive(Debug, Serialize)]
pub struct Connection {
    pub base: String,
    pub label: String,
}

#[derive(Debug, Serialize)]
pub struct Mapping {
    /// Nama objek (berakhiran titik), dipakai untuk menghapus.
    pub object: String,
    pub base: String,
    pub external_port: String,
    pub internal_port: String,
    pub protocol: String,
    pub client: String,
    pub description: String,
    pub enabled: bool,
}

/// Nama parameter dalam satu entri: (aktif, protokol, keterangan).
pub fn leaves(base: &str) -> (&'static str, &'static str, &'static str) {
    if base.starts_with("Device.") {
        ("Enable", "Protocol", "Description")
    } else {
        (
            "PortMappingEnabled",
            "PortMappingProtocol",
            "PortMappingDescription",
        )
    }
}

pub fn connections(data_model: &str, ps: &Params) -> Vec<Connection> {
    if data_model == "tr181" {
        let has_nat = ps.keys().any(|p| p.starts_with("Device.NAT."));
        return has_nat
            .then(|| Connection {
                base: "Device.NAT.".into(),
                label: "NAT".into(),
            })
            .into_iter()
            .collect();
    }
    static WAN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(InternetGatewayDevice\.WANDevice\.\d+\.WANConnectionDevice\.\d+\.WAN(?:PPP|IP)Connection\.\d+\.)")
            .expect("regex tetap")
    });
    let mut bases: Vec<&str> = ps
        .keys()
        .filter_map(|p| WAN.captures(p).and_then(|c| c.get(1)).map(|m| m.as_str()))
        .collect();
    bases.sort_unstable();
    bases.dedup();
    bases
        .into_iter()
        .map(|base| {
            let of = |leaf: &str| {
                ps.get(&format!("{base}{leaf}"))
                    .map(|p| p.value.as_str())
                    .filter(|v| !v.is_empty())
            };
            Connection {
                base: base.to_string(),
                label: of("Name")
                    .or_else(|| of("ConnectionType"))
                    .map_or_else(|| short_name(base), str::to_string),
            }
        })
        .collect()
}

/// `…WANConnectionDevice.2.WANPPPConnection.1.` → `WAN 2 PPPoE 1`.
fn short_name(base: &str) -> String {
    let parts: Vec<&str> = base.trim_end_matches('.').split('.').collect();
    match parts.as_slice() {
        [.., device, kind, n] => {
            let kind = if *kind == "WANPPPConnection" {
                "PPPoE"
            } else {
                "IP"
            };
            format!("WAN {device} {kind} {n}")
        }
        _ => base.to_string(),
    }
}

/// Entri `{base}PortMapping.{n}.` → {parameter: nilai}.
fn entries<'a>(
    values: impl Iterator<Item = (&'a str, &'a str)>,
    base: &str,
) -> BTreeMap<u32, BTreeMap<&'a str, &'a str>> {
    let table = format!("{base}PortMapping.");
    let mut out: BTreeMap<u32, BTreeMap<&str, &str>> = BTreeMap::new();
    for (path, value) in values {
        if let Some((index, leaf)) = path
            .strip_prefix(table.as_str())
            .and_then(|r| r.split_once('.'))
            && let Ok(index) = index.parse()
        {
            out.entry(index).or_default().insert(leaf, value);
        }
    }
    out
}

pub fn mappings(data_model: &str, ps: &Params) -> Vec<Mapping> {
    let mut out = Vec::new();
    for c in connections(data_model, ps) {
        let (enable, protocol, description) = leaves(&c.base);
        let values = ps.iter().map(|(k, p)| (k.as_str(), p.value.as_str()));
        for (index, leaf) in entries(values, &c.base) {
            let get = |name: &str| leaf.get(name).copied().unwrap_or("").to_string();
            let client = get("InternalClient");
            if client.is_empty() {
                continue;
            }
            out.push(Mapping {
                object: format!("{}PortMapping.{index}.", c.base),
                base: c.base.clone(),
                external_port: get("ExternalPort"),
                internal_port: get("InternalPort"),
                protocol: get(protocol),
                client,
                description: get(description),
                enabled: matches!(get(enable).to_ascii_lowercase().as_str(), "1" | "true"),
            });
        }
    }
    out
}

#[derive(Debug, Deserialize)]
pub struct Request {
    pub base: String,
    pub external_port: u32,
    pub internal_port: u32,
    pub client: String,
    pub protocol: String,
    #[serde(default)]
    pub description: String,
}

pub fn validate(data_model: &str, ps: &Params, r: &Request) -> Result<Args, String> {
    if !connections(data_model, ps).iter().any(|c| c.base == r.base) {
        return Err("koneksi WAN tidak dilaporkan modem".into());
    }
    let port = |v: u32, what: &str| {
        u16::try_from(v)
            .ok()
            .filter(|p| *p > 0)
            .ok_or_else(|| format!("port {what} harus 1–65535"))
    };
    let client: Ipv4Addr = r
        .client
        .trim()
        .parse()
        .map_err(|_| "IP tujuan tidak valid")?;
    if !client.is_private() {
        return Err("IP tujuan harus alamat LAN (privat)".into());
    }
    let protocol = r.protocol.to_ascii_uppercase();
    if protocol != "TCP" && protocol != "UDP" {
        return Err("protokol harus TCP atau UDP".into());
    }
    let description = r.description.trim();
    if description.len() > 32
        || !description
            .chars()
            .all(|c| c.is_ascii_graphic() || c == ' ')
    {
        return Err("keterangan maks 32 karakter ASCII".into());
    }
    Ok(Args {
        base: Some(r.base.clone()),
        external_port: Some(port(r.external_port, "luar")?),
        internal_port: Some(port(r.internal_port, "dalam")?),
        client: Some(client.to_string()),
        protocol: Some(protocol),
        description: Some(description.to_string()),
        ..Args::default()
    })
}

fn bad(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}

fn fail(e: String) -> Response {
    tracing::error!(error = %e, "port forwarding: query gagal");
    StatusCode::SERVICE_UNAVAILABLE.into_response()
}

async fn list(State(s): State<Shared>, Path(key): Path<String>) -> Response {
    let Some(a) = context(&s) else {
        return bad(
            StatusCode::SERVICE_UNAVAILABLE,
            "hanya tersedia di mode mandiri",
        );
    };
    match load(&a, &key).await {
        Ok(Some(d)) => Json(json!({
            "connections": connections(&d.data_model, &d.params),
            "mappings": mappings(&d.data_model, &d.params),
        }))
        .into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => fail(e),
    }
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
    let args = match validate(&d.data_model, &d.params, &b) {
        Ok(v) => v,
        Err(e) => return bad(StatusCode::BAD_REQUEST, &e),
    };
    let id = match a.device_maker(&key).await {
        Ok(Some((id, _))) => id,
        Ok(None) => return StatusCode::NOT_FOUND.into_response(),
        Err(e) => return fail(e),
    };
    match a
        .create_workflow(id, KIND, &args, None, &who.username, false)
        .await
    {
        Ok(Some(w)) => {
            tracing::info!(workflow = w, device = %key, by = %who.username, "port forwarding diminta");
            crate::nbi::kick(&s, &a, &key).await;
            Json(json!({ "id": w })).into_response()
        }
        Ok(None) => bad(
            StatusCode::CONFLICT,
            "port forwarding sebelumnya masih diproses",
        ),
        Err(e) => fail(e),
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
    if !mappings(&d.data_model, &d.params)
        .iter()
        .any(|m| m.object == b.object)
    {
        return bad(StatusCode::NOT_FOUND, "entri tidak ditemukan");
    }
    let new = NewTask {
        device_key: key.clone(),
        request: AcsRequest::DeleteObject {
            object: b.object,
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
        .route("/devices/{key}/port-forwards", get(list).post(create))
        .route("/devices/{key}/port-forwards/delete", post(remove))
}
