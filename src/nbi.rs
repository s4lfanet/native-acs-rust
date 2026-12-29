//! Lapisan kompatibel NBI GenieACS (`/nbi/*`), dipindahkan dari `routes_nbi_compat.py` Salfanet NMS agar
//! Salfanet Radius dan aplikasi GenieACS lain bisa diarahkan ke ACS ini. NONAKTIF sampai admin membuat
//! kata sandi NBI di halaman Pengaturan. Autentikasi: HTTP Basic (nama pengguna bebas) atau Bearer.
//! Parameter yang boleh ditulis dibatasi daftar `devconfig`; nilai rahasia tidak pernah dikembalikan.

use std::collections::{BTreeMap, BTreeSet};

use axum::body::Bytes;
use axum::extract::{Path, Query, Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use base64::Engine;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use sqlx::{AssertSqlSafe, Row, any::AnyRow};

use crate::app::Shared;
use crate::automation::{Automation, valid_tag};
use crate::cwmp::model::{AcsRequest, ParamValue};
use crate::devconfig;
use crate::tasks::NewTask;
use crate::vparams::{self, VirtualParam};

pub const HASH_SETTING: &str = "nbi_password_hash";
/// Salinan terenkripsi, hanya untuk ditampilkan lagi kepada admin. Autentikasi tetap memakai hash.
pub const ENC_SETTING: &str = "nbi_password_enc";
const DEFAULT_LIMIT: usize = 1000;
const MAX_NAMES: usize = 64;
const BY: &str = "nbi";

pub fn hash(password: &str) -> String {
    format!("{:x}", Sha256::digest(password.as_bytes()))
}

pub fn routes(state: Shared) -> Router<Shared> {
    Router::new()
        .route("/devices", get(devices))
        .route("/devices/", get(devices))
        .route("/devices/{id}", delete(unsupported))
        .route("/devices/{id}/tasks", post(post_task))
        .route("/devices/{id}/tags/{tag}", post(add_tag).delete(remove_tag))
        .route("/tasks", get(tasks))
        .route("/tasks/{id}", delete(task_delete))
        .route("/faults", get(faults))
        .route("/faults/{id}", delete(unsupported))
        .route("/virtual_parameters", get(virtual_list))
        .route("/presets", get(empty))
        .route("/provisions", get(empty))
        .route("/files", get(empty))
        .route("/config", get(empty))
        .route("/presets/{id}", put(unsupported).delete(unsupported))
        .route("/provisions/{id}", put(unsupported).delete(unsupported))
        .route(
            "/virtual_parameters/{id}",
            put(unsupported).delete(unsupported),
        )
        .route("/files/{id}", put(unsupported).delete(unsupported))
        .route_layer(middleware::from_fn_with_state(state, auth))
}

fn fail(code: StatusCode, message: &str) -> Response {
    (code, Json(json!({ "success": false, "message": message }))).into_response()
}
fn bad(message: &str) -> Response {
    fail(StatusCode::BAD_REQUEST, message)
}
fn db_fail<E: std::fmt::Display>(e: E) -> Response {
    tracing::error!(error = %e, "nbi: query gagal");
    StatusCode::SERVICE_UNAVAILABLE.into_response()
}

async fn auth(State(s): State<Shared>, req: Request, next: Next) -> Response {
    let Some(a) = crate::automation_api::context(&s) else {
        return fail(StatusCode::NOT_FOUND, "NBI hanya tersedia di mode mandiri");
    };
    let want = match a.setting(HASH_SETTING).await {
        Ok(v) => v.unwrap_or_default(),
        Err(e) => return db_fail(e),
    };
    if want.is_empty() {
        return fail(
            StatusCode::NOT_FOUND,
            "NBI nonaktif. Aktifkan di halaman Pengaturan.",
        );
    }
    // Alamat asli pengirim; lewat Cloudflare Tunnel diambil dari header yang dipasang tunnel.
    let ip = crate::app::forwarded_ip(crate::app::client_ip(req.extensions()), req.headers())
        .parse::<std::net::IpAddr>()
        .ok();
    if let Some(ip) = ip {
        s.metrics
            .nbi_sources
            .record(ip, crate::automation_api::unix_now());
    }
    let allow = match a.setting(crate::nbi_allow::SETTING).await {
        Ok(v) => crate::nbi_allow::AllowList::from_setting(&v.unwrap_or_default()),
        Err(e) => return db_fail(e),
    };
    if !allow.allows(ip) {
        return fail(
            StatusCode::FORBIDDEN,
            "alamat IP ini belum diizinkan mengakses NBI (Pengaturan > NBI)",
        );
    }
    let header = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let given = if let Some(t) = header.strip_prefix("Bearer ") {
        Some(t.to_string())
    } else {
        header
            .strip_prefix("Basic ")
            .and_then(|b| {
                base64::engine::general_purpose::STANDARD
                    .decode(b.trim())
                    .ok()
            })
            .and_then(|b| String::from_utf8(b).ok())
            .and_then(|s| s.split_once(':').map(|(_, p)| p.to_string()))
    };
    if !given.is_some_and(|g| crate::app::constant_time_eq(hash(&g).as_bytes(), want.as_bytes())) {
        return (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, "Basic realm=\"nbi\"")],
        )
            .into_response();
    }
    next.run(req).await
}

async fn empty() -> Json<Value> {
    Json(json!([]))
}

async fn unsupported() -> Response {
    fail(
        StatusCode::NOT_IMPLEMENTED,
        "tidak didukung oleh Native ACS; atur di halaman web Native ACS",
    )
}

fn int(r: &AnyRow, c: &str) -> i64 {
    r.try_get::<i64, _>(c)
        .or_else(|_| r.try_get::<i32, _>(c).map(i64::from))
        .unwrap_or(0)
}
fn text(r: &AnyRow, c: &str) -> String {
    r.try_get::<Option<String>, _>(c)
        .ok()
        .flatten()
        .unwrap_or_default()
}
/// "YYYY-MM-DD HH:MM:SS" (UTC) → ISO 8601.
fn iso(s: &str) -> Value {
    if s.is_empty() {
        Value::Null
    } else {
        Value::String(format!("{}Z", s.replacen(' ', "T", 1)))
    }
}

async fn fetch(a: &Automation, sql: &str) -> Result<Vec<AnyRow>, sqlx::Error> {
    sqlx::query(AssertSqlSafe(a.d.sql(sql)))
        .fetch_all(&a.pool)
        .await
}

fn id_list(ids: &[i64]) -> String {
    ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

struct Dev {
    id: i64,
    key: String,
    doc: Map<String, Value>,
}

struct Param {
    value: String,
    xsd: String,
    writable: bool,
    secret: bool,
    updated: String,
}

#[derive(Default)]
struct Data {
    params: BTreeMap<String, Param>,
    state: BTreeMap<String, String>,
}

/// Parameter + nilai normal untuk sekumpulan perangkat.
async fn data_for(a: &Automation, ids: &[i64]) -> Result<BTreeMap<i64, Data>, sqlx::Error> {
    let mut out: BTreeMap<i64, Data> = BTreeMap::new();
    for chunk in ids.chunks(500) {
        let list = id_list(chunk);
        let sql = format!(
            "SELECT device_id, path, value, xsd_type, CASE WHEN writable THEN 1 ELSE 0 END AS w, \
             CASE WHEN secret THEN 1 ELSE 0 END AS s, {} AS updated FROM acs_parameters WHERE device_id IN ({list})",
            a.d.ts("updated_at")
        );
        for r in fetch(a, &sql).await? {
            let secret = int(&r, "s") == 1 || crate::persist::is_secret_path(&text(&r, "path"));
            let p = Param {
                value: if secret {
                    String::new()
                } else {
                    text(&r, "value")
                },
                xsd: text(&r, "xsd_type"),
                writable: int(&r, "w") == 1,
                secret,
                updated: text(&r, "updated"),
            };
            out.entry(int(&r, "device_id"))
                .or_default()
                .params
                .insert(text(&r, "path"), p);
        }
        let sql = format!(
            "SELECT device_id, domain, value FROM acs_device_state WHERE device_id IN ({list}) AND valid"
        );
        for r in fetch(a, &sql).await? {
            out.entry(int(&r, "device_id"))
                .or_default()
                .state
                .insert(text(&r, "domain"), text(&r, "value"));
        }
    }
    Ok(out)
}

fn typed(p: &Param) -> Value {
    let t = p.xsd.rsplit(':').next().unwrap_or("").to_ascii_lowercase();
    match t.as_str() {
        "int" | "unsignedint" | "long" | "unsignedlong" => p
            .value
            .parse::<i64>()
            .map(Value::from)
            .unwrap_or_else(|_| p.value.clone().into()),
        "boolean" => Value::Bool(p.value == "1" || p.value.eq_ignore_ascii_case("true")),
        _ => p.value.clone().into(),
    }
}

fn keep(path: &str, projection: &[String]) -> bool {
    let under = |a: &str, b: &str| {
        a.strip_prefix(b)
            .is_some_and(|r| r.is_empty() || r.starts_with('.'))
    };
    projection.is_empty() || projection.iter().any(|p| under(path, p) || under(p, path))
}

fn insert_param(doc: &mut Map<String, Value>, path: &str, p: &Param) {
    let mut node = doc;
    let mut parts = path.split('.').peekable();
    while let Some(part) = parts.next() {
        let entry = node.entry(part.to_string()).or_insert_with(|| json!({}));
        let Some(next) = entry.as_object_mut() else {
            return;
        };
        if parts.peek().is_some() {
            next.insert("_object".into(), true.into());
        } else {
            next.insert("_value".into(), if p.secret { "".into() } else { typed(p) });
            next.insert(
                "_type".into(),
                if p.xsd.is_empty() {
                    "xsd:string".into()
                } else {
                    p.xsd.clone().into()
                },
            );
            next.insert("_writable".into(), p.writable.into());
            next.insert("_timestamp".into(), iso(&p.updated));
        }
        node = next;
    }
}

fn virtual_values(list: &[VirtualParam], d: &Dev, data: &Data) -> BTreeMap<String, String> {
    let mut params: BTreeMap<String, String> = data
        .params
        .iter()
        .filter(|(_, p)| !p.secret)
        .map(|(k, p)| (k.clone(), p.value.clone()))
        .collect();
    if let Some(sn) = d
        .doc
        .get("_deviceId")
        .and_then(|i| i["_SerialNumber"].as_str())
    {
        params.insert("DeviceID.SerialNumber".into(), sn.into());
    }
    list.iter()
        .filter_map(|v| vparams::resolve(v, &params, &data.state).map(|x| (v.name.clone(), x)))
        .collect()
}

// ---------------------------------------------------------------- query Mongo (subset)

/// Satu syarat terhadap nilai teks (nilai langsung, $eq, $ne, $in, $nin, $regex, $gt, $gte, $lt, $lte).
fn test(value: Option<&str>, spec: &Value) -> Result<bool, String> {
    let text = |v: &Value| {
        v.as_str()
            .map(str::to_string)
            .unwrap_or_else(|| v.to_string())
    };
    let Some(ops) = spec.as_object() else {
        return Ok(value == Some(text(spec).as_str()));
    };
    let mut ok = true;
    for (op, arg) in ops {
        let many = || {
            arg.as_array()
                .map(|a| a.iter().map(text).collect::<Vec<_>>())
                .ok_or("$in/$nin butuh daftar")
        };
        // Waktu ISO dibandingkan sebagai teks: format di dokumen dan di query sama-sama UTC.
        let time = || {
            text(arg)
                .replace("+00:00", "")
                .trim_end_matches('Z')
                .chars()
                .take(19)
                .collect::<String>()
        };
        let now = value.map(|v| v.trim_end_matches('Z'));
        ok &= match op.as_str() {
            "$eq" => value == Some(text(arg).as_str()),
            "$ne" => value != Some(text(arg).as_str()),
            "$in" => value.is_some_and(|v| many().is_ok_and(|m| m.iter().any(|x| x == v))),
            "$nin" => !value.is_some_and(|v| many().is_ok_and(|m| m.iter().any(|x| x == v))),
            "$gt" => now.is_some_and(|v| v > time().as_str()),
            "$gte" => now.is_some_and(|v| v >= time().as_str()),
            "$lt" => now.is_some_and(|v| v < time().as_str()),
            "$lte" => now.is_some_and(|v| v <= time().as_str()),
            "$regex" => {
                let insensitive = ops
                    .get("$options")
                    .and_then(Value::as_str)
                    .is_some_and(|o| o.contains('i'));
                let re = regex::RegexBuilder::new(&text(arg))
                    .case_insensitive(insensitive)
                    .size_limit(1 << 20)
                    .build()
                    .map_err(|_| "regex tidak valid")?;
                value.is_some_and(|v| re.is_match(v))
            }
            "$options" => true,
            other => {
                return Err(format!(
                    "operator tidak didukung: {}",
                    other.chars().take(20).collect::<String>()
                ));
            }
        };
    }
    Ok(ok)
}

/// Path parameter/virtual yang dirujuk query (perlu dimuat sebelum menyaring).
fn referenced(q: &Value, out: &mut BTreeSet<String>, depth: u8) -> Result<(), String> {
    let obj = q.as_object().ok_or("query harus objek")?;
    for (k, v) in obj {
        if k == "$or" || k == "$and" {
            if depth > 3 {
                return Err("query terlalu dalam".into());
            }
            for x in v.as_array().ok_or("$or/$and butuh daftar")? {
                referenced(x, out, depth + 1)?;
            }
        } else if !k.starts_with('_') {
            out.insert(k.clone());
        }
    }
    Ok(())
}

fn filter(
    q: &Value,
    dev: &Dev,
    data: &Data,
    virt: &BTreeMap<String, String>,
) -> Result<bool, String> {
    for (key, spec) in q.as_object().ok_or("query harus objek")? {
        let ok = match key.as_str() {
            "$or" | "$and" => {
                let mut results = Vec::new();
                for x in spec.as_array().ok_or("$or/$and butuh daftar")? {
                    results.push(filter(x, dev, data, virt)?);
                }
                if key == "$or" {
                    results.contains(&true)
                } else {
                    !results.contains(&false)
                }
            }
            "_id" => test(Some(&dev.key), spec)?,
            "_tags" => {
                let tags = dev
                    .doc
                    .get("_tags")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let mut any = false;
                for t in &tags {
                    any |= test(t.as_str(), spec)?;
                }
                any
            }
            k if k.starts_with('_') => {
                let value = k
                    .split('.')
                    .try_fold(None::<&Value>, |node, part| match node {
                        None => Some(dev.doc.get(part)),
                        Some(n) => Some(n.get(part)),
                    });
                test(value.flatten().and_then(Value::as_str), spec)?
            }
            k => {
                let path = k.strip_suffix("._value").unwrap_or(k);
                let value = match path.strip_prefix("VirtualParameters.") {
                    Some(name) => virt.get(name).map(String::as_str),
                    None => data
                        .params
                        .get(path)
                        .filter(|p| !p.secret)
                        .map(|p| p.value.as_str()),
                };
                test(value, spec)?
            }
        };
        if !ok {
            return Ok(false);
        }
    }
    Ok(true)
}

#[derive(serde::Deserialize, Default)]
struct DevQuery {
    query: Option<String>,
    projection: Option<String>,
    limit: Option<usize>,
    skip: Option<usize>,
}

async fn devices(State(s): State<Shared>, Query(q): Query<DevQuery>) -> Response {
    let Some(a) = crate::automation_api::context(&s) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let query: Value = match serde_json::from_str(q.query.as_deref().unwrap_or("{}")) {
        Ok(v) => v,
        Err(_) => return bad("query bukan JSON"),
    };
    let mut refs = BTreeSet::new();
    if let Err(e) = referenced(&query, &mut refs, 0) {
        return bad(&e);
    }
    let sql = format!(
        "SELECT id, device_key, serial_number, manufacturer, oui, product_class, {} AS reg, {} AS inform, {} AS boot \
         FROM acs_devices ORDER BY id",
        a.d.ts("first_seen_at"),
        a.d.ts("last_inform_at"),
        a.d.ts("last_boot_at")
    );
    let rows = match fetch(&a, &sql).await {
        Ok(r) => r,
        Err(e) => return db_fail(e),
    };
    let tag_rows = match fetch(
        &a,
        "SELECT device_id, tag FROM acs_device_tags ORDER BY tag",
    )
    .await
    {
        Ok(r) => r,
        Err(e) => return db_fail(e),
    };
    let mut tags: BTreeMap<i64, Vec<Value>> = BTreeMap::new();
    for r in tag_rows {
        tags.entry(int(&r, "device_id"))
            .or_default()
            .push(text(&r, "tag").into());
    }
    let mut list: Vec<Dev> = rows
        .iter()
        .map(|r| {
            let (id, key) = (int(r, "id"), text(r, "device_key"));
            let doc = json!({
                "_id": key,
                "_registered": iso(&text(r, "reg")), "_lastInform": iso(&text(r, "inform")), "_lastBoot": iso(&text(r, "boot")),
                "_deviceId": { "_Manufacturer": text(r, "manufacturer"), "_OUI": text(r, "oui"),
                    "_ProductClass": text(r, "product_class"), "_SerialNumber": text(r, "serial_number") },
                "_tags": tags.remove(&id).unwrap_or_default(),
            });
            Dev { id, key, doc: doc.as_object().cloned().unwrap_or_default() }
        })
        .collect();
    let virtuals = match vparams::load(&a).await {
        Ok(v) => v,
        Err(e) => return db_fail(e),
    };
    // Saring dulu (memuat parameter hanya bila query merujuknya), baru halaman.
    let loaded = if refs.is_empty() {
        BTreeMap::new()
    } else {
        match data_for(&a, &list.iter().map(|d| d.id).collect::<Vec<_>>()).await {
            Ok(v) => v,
            Err(e) => return db_fail(e),
        }
    };
    let none = Data::default();
    let mut kept = Vec::new();
    for d in list.drain(..) {
        let data = loaded.get(&d.id).unwrap_or(&none);
        match filter(&query, &d, data, &virtual_values(&virtuals, &d, data)) {
            Ok(true) => kept.push(d),
            Ok(false) => {}
            Err(e) => return bad(&e),
        }
    }
    let limit = q.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, 5000);
    let page: Vec<Dev> = kept
        .into_iter()
        .skip(q.skip.unwrap_or(0))
        .take(limit)
        .collect();
    let projection: Vec<String> = q
        .projection
        .unwrap_or_default()
        .split(',')
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect();
    let needs = projection.is_empty() || projection.iter().any(|p| !p.starts_with('_'));
    let data = if needs {
        match data_for(&a, &page.iter().map(|d| d.id).collect::<Vec<_>>()).await {
            Ok(v) => v,
            Err(e) => return db_fail(e),
        }
    } else {
        BTreeMap::new()
    };
    let docs: Vec<Value> = page
        .into_iter()
        .map(|d| {
            let virtual_now = data
                .get(&d.id)
                .map(|x| virtual_values(&virtuals, &d, x))
                .unwrap_or_default();
            let mut doc: Map<String, Value> = d
                .doc
                .into_iter()
                .filter(|(k, _)| k == "_id" || keep(k, &projection))
                .collect();
            if let Some(data) = data.get(&d.id) {
                for (path, p) in data
                    .params
                    .iter()
                    .filter(|(path, _)| keep(path, &projection))
                {
                    insert_param(&mut doc, path, p);
                }
                let mut virt = Map::new();
                for (name, value) in virtual_now {
                    if keep(&format!("VirtualParameters.{name}"), &projection) {
                        virt.insert(
                            name,
                            json!({ "_value": value, "_type": "xsd:string", "_writable": false }),
                        );
                    }
                }
                if !virt.is_empty() {
                    doc.insert("VirtualParameters".into(), virt.into());
                }
            }
            Value::Object(doc)
        })
        .collect();
    Json(docs).into_response()
}

async fn virtual_list(State(s): State<Shared>) -> Response {
    let Some(a) = crate::automation_api::context(&s) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match vparams::load(&a).await {
        Ok(v) => Json(
            v.iter()
                .map(|p| json!({ "_id": p.name, "script": "" }))
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Err(e) => db_fail(e),
    }
}

// ---------------------------------------------------------------- tag

async fn tag_op(s: Shared, key: String, tag: String, add: bool) -> Response {
    let Some(a) = crate::automation_api::context(&s) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let id = match a.device_id(&key).await {
        Ok(Some(id)) => id,
        Ok(None) => return fail(StatusCode::NOT_FOUND, "perangkat tidak ditemukan"),
        Err(e) => return db_fail(e),
    };
    let tag = tag.to_lowercase();
    if !valid_tag(&tag) {
        return bad("tag tidak valid");
    }
    let mut tags = match a.tags(id).await {
        Ok(t) => t,
        Err(e) => return db_fail(e),
    };
    tags.retain(|t| *t != tag);
    if add {
        tags.push(tag);
    }
    match a.set_tags(id, &tags).await {
        Ok(_) => StatusCode::OK.into_response(),
        Err(e) => bad(&e),
    }
}
async fn add_tag(State(s): State<Shared>, Path((key, tag)): Path<(String, String)>) -> Response {
    tag_op(s, key, tag, true).await
}
async fn remove_tag(State(s): State<Shared>, Path((key, tag)): Path<(String, String)>) -> Response {
    tag_op(s, key, tag, false).await
}

// ---------------------------------------------------------------- tugas

fn rpc_name(rpc: &str) -> String {
    let mut c = rpc.chars();
    c.next()
        .map(|f| f.to_ascii_lowercase().to_string() + c.as_str())
        .unwrap_or_default()
}

fn object_name(raw: &str) -> String {
    format!("{}.", raw.trim_end_matches('.'))
}

/// Objek yang boleh ditambah / instans yang boleh dihapus lewat NBI.
fn object_allowed(obj: &str, delete: bool) -> bool {
    const TABLES: &[&str] = &[
        r"^InternetGatewayDevice\.WANDevice\.\d+\.WANConnectionDevice\.\d+\.WAN(?:PPP|IP)Connection\.",
        r"^InternetGatewayDevice\.WANDevice\.\d+\.WANConnectionDevice\.",
        r"^Device\.PPP\.Interface\.",
    ];
    TABLES.iter().enumerate().any(|(i, t)| {
        // WANConnectionDevice boleh ditambah, tetapi tidak dihapus.
        if delete && i == 1 {
            return false;
        }
        let pattern = format!("{t}{}$", if delete { r"\d+\." } else { "" });
        regex::Regex::new(&pattern).is_ok_and(|r| r.is_match(obj))
    })
}

struct Built {
    request: AcsRequest,
    /// Dibaca ulang setelah menulis.
    verify: Vec<String>,
}

async fn build_request(a: &Automation, key: &str, body: &Value) -> Result<Built, Response> {
    let name = body.get("name").and_then(Value::as_str).unwrap_or_default();
    let done = |request| {
        Ok(Built {
            request,
            verify: Vec::new(),
        })
    };
    let stamp = format!(
        "nbi-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    );
    let loaded = match crate::automation_api::load(a, key).await {
        Ok(Some(l)) => l,
        Ok(None) => return Err(fail(StatusCode::NOT_FOUND, "perangkat tidak ditemukan")),
        Err(e) => return Err(db_fail(e)),
    };
    match name {
        "getParameterValues" | "refreshObject" => {
            let names: Vec<String> = if name == "getParameterValues" {
                body.get("parameterNames")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default()
            } else {
                let obj = body
                    .get("objectName")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if obj.is_empty() {
                    // GenieACS: kosong = segarkan semua.
                    vec![format!("{}.", provision_root(&loaded.data_model))]
                } else {
                    vec![object_name(obj)]
                }
            };
            let ok = (1..=MAX_NAMES).contains(&names.len())
                && names.iter().all(|n| {
                    n.len() <= 256
                        && (n.starts_with("InternetGatewayDevice.") || n.starts_with("Device."))
                        && n.chars()
                            .all(|c| c.is_ascii_alphanumeric() || "._-{}".contains(c))
                });
            if !ok {
                return Err(bad("parameterNames/objectName tidak valid"));
            }
            done(AcsRequest::GetParameterValues { names })
        }
        "reboot" => done(AcsRequest::Reboot { command_key: stamp }),
        "factoryReset" => Err(fail(
            StatusCode::FORBIDDEN,
            "factory reset lewat NBI tidak diizinkan",
        )),
        "setParameterValues" => {
            let items = body
                .get("parameterValues")
                .and_then(Value::as_array)
                .filter(|i| (1..=20).contains(&i.len()));
            let Some(items) = items else {
                return Err(bad(
                    "parameterValues harus daftar 1-20 pasang [path, nilai, tipe]",
                ));
            };
            let sections = devconfig::build(&loaded.data_model, &loaded.params);
            let fields: BTreeMap<&str, &devconfig::Field> = sections
                .iter()
                .flat_map(|s| &s.fields)
                .filter(|f| f.editable)
                .map(|f| (f.name.as_str(), f))
                .collect();
            let (mut params, mut verify) = (Vec::new(), Vec::new());
            for item in items {
                let pair = item.as_array().filter(|i| i.len() >= 2);
                let Some((path, raw)) = pair.and_then(|i| Some((i[0].as_str()?, &i[1]))) else {
                    return Err(bad("tiap item harus berbentuk [path, nilai, tipe]"));
                };
                let Some(f) = fields.get(path) else {
                    return Err(bad(&format!(
                        "parameter tidak boleh diubah lewat Native ACS: {}",
                        path.chars().take(120).collect::<String>()
                    )));
                };
                let raw = raw
                    .as_str()
                    .map(str::to_string)
                    .unwrap_or_else(|| raw.to_string());
                let value = devconfig::validate(f, &raw).map_err(|e| bad(&e))?;
                for n in std::iter::once(&f.name).chain(&f.also) {
                    params.push(ParamValue {
                        name: n.clone(),
                        value: value.clone(),
                        xsd_type: f.xsd.into(),
                    });
                    if !f.secret {
                        verify.push(n.clone());
                    }
                }
            }
            Ok(Built {
                request: AcsRequest::SetParameterValues {
                    params,
                    parameter_key: stamp,
                },
                verify,
            })
        }
        "addObject" | "deleteObject" => {
            let object = object_name(
                body.get("objectName")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            );
            let delete = name == "deleteObject";
            if !object_allowed(&object, delete)
                || (delete && !loaded.params.keys().any(|k| k.starts_with(&object)))
            {
                return Err(bad("objek tidak boleh ditambah/dihapus"));
            }
            done(if delete {
                AcsRequest::DeleteObject {
                    object,
                    parameter_key: stamp,
                }
            } else {
                AcsRequest::AddObject {
                    object,
                    parameter_key: stamp,
                }
            })
        }
        "download" => Err(fail(
            StatusCode::NOT_IMPLEMENTED,
            "download firmware belum didukung",
        )),
        _ => Err(bad("name tidak dikenal")),
    }
}

fn provision_root(data_model: &str) -> &'static str {
    crate::provision::root_of(data_model)
}

async fn post_task(
    State(s): State<Shared>,
    Path(key): Path<String>,
    Query(q): Query<BTreeMap<String, String>>,
    body: Bytes,
) -> Response {
    let Some(a) = crate::automation_api::context(&s) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(body) = serde_json::from_slice::<Value>(&body) else {
        return bad("body bukan JSON");
    };
    let built = match build_request(&a, &key, &body).await {
        Ok(b) => b,
        Err(r) => return r,
    };
    let new = |request| NewTask {
        device_key: key.clone(),
        request,
        priority: 0,
        expires_in_secs: Some(3600),
        max_attempts: None,
        idempotency_key: None,
        created_by: Some(BY.into()),
    };
    let name = rpc_name(built.request.name());
    let id = match a.tasks.create(new(built.request)).await {
        Ok((v, _)) => v["id"].as_i64().unwrap_or(0),
        Err(e) => return bad(&e.to_string()),
    };
    if !built.verify.is_empty()
        && let Err(e) = a
            .tasks
            .create(new(AcsRequest::GetParameterValues {
                names: built.verify,
            }))
            .await
    {
        tracing::warn!(device = %key, error = %e, "nbi: baca ulang tidak diantrekan");
    }
    tracing::info!(device = %key, task = id, rpc = %name, "nbi: tugas dibuat");
    if q.contains_key("connection_request") {
        a.tasks.wake(&key);
    }
    // Seperti GenieACS saat belum dieksekusi: 202.
    (
        StatusCode::ACCEPTED,
        Json(json!({ "_id": id.to_string(), "device": key, "name": name, "status": "queued" })),
    )
        .into_response()
}

async fn tasks(State(s): State<Shared>, Query(q): Query<BTreeMap<String, String>>) -> Response {
    let Some(a) = crate::automation_api::context(&s) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let query: Value =
        match serde_json::from_str(q.get("query").map(String::as_str).unwrap_or("{}")) {
            Ok(v) => v,
            Err(_) => return bad("query bukan JSON"),
        };
    let sql = format!(
        "SELECT id, device_key, rpc, status, fault_code, fault_string, {} AS created FROM acs_tasks \
         WHERE status IN ('queued','running','unknown','failed') ORDER BY id DESC LIMIT 1000",
        a.d.ts("created_at")
    );
    let rows = match fetch(&a, &sql).await {
        Ok(r) => r,
        Err(e) => return db_fail(e),
    };
    let want = |k: &str| {
        query.get(k).map(|v| {
            v.as_str()
                .map(str::to_string)
                .unwrap_or_else(|| v.to_string())
        })
    };
    let (device, id, name) = (want("device"), want("_id"), want("name"));
    let docs: Vec<Value> = rows
        .iter()
        .rev()
        .filter(|r| {
            device.as_ref().is_none_or(|d| *d == text(r, "device_key"))
                && id.as_ref().is_none_or(|i| *i == int(r, "id").to_string())
                && name.as_ref().is_none_or(|n| *n == rpc_name(&text(r, "rpc")))
        })
        .map(|r| {
            let mut doc = json!({ "_id": int(r, "id").to_string(), "device": text(r, "device_key"),
                "name": rpc_name(&text(r, "rpc")), "timestamp": iso(&text(r, "created")), "status": text(r, "status") });
            if text(r, "status") == "failed" {
                doc["fault"] = json!({ "code": int(r, "fault_code").to_string(), "message": text(r, "fault_string") });
            }
            doc
        })
        .collect();
    Json(docs).into_response()
}

async fn task_delete(State(s): State<Shared>, Path(id): Path<String>) -> Response {
    let Some(a) = crate::automation_api::context(&s) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(id) = id.parse::<i64>() else {
        return fail(StatusCode::NOT_FOUND, "tugas tidak ditemukan");
    };
    match a.tasks.cancel(id, Some(BY)).await {
        Ok(_) => Json(json!({ "success": true })).into_response(),
        Err(crate::tasks::TaskError::NotFound) => {
            fail(StatusCode::NOT_FOUND, "tugas tidak ditemukan")
        }
        Err(e) => fail(StatusCode::CONFLICT, &e.to_string()),
    }
}

async fn faults(State(s): State<Shared>) -> Response {
    let Some(a) = crate::automation_api::context(&s) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let sql = format!(
        "SELECT id, device_key, fault_code, fault_string, attempts, {} AS at FROM acs_tasks WHERE status = 'failed' ORDER BY id DESC LIMIT 500",
        a.d.ts("COALESCE(finished_at, created_at)")
    );
    match fetch(&a, &sql).await {
        Ok(rows) => Json(
            rows.iter()
                .map(|r| {
                    let channel = format!("task_{}", int(r, "id"));
                    json!({ "_id": format!("{}:{channel}", text(r, "device_key")), "device": text(r, "device_key"), "channel": channel,
                        "code": int(r, "fault_code").to_string(), "message": text(r, "fault_string"), "detail": {},
                        "timestamp": iso(&text(r, "at")), "retries": int(r, "attempts") })
                })
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Err(e) => db_fail(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mongo_subset() {
        assert!(test(Some("budi"), &json!("budi")).unwrap());
        assert!(test(Some("Budi"), &json!({ "$regex": "^bu", "$options": "i" })).unwrap());
        assert!(!test(None, &json!({ "$regex": "x" })).unwrap());
        assert!(
            test(
                Some("2026-01-02T00:00:00Z"),
                &json!({ "$gt": "2026-01-01T00:00:00.000Z" })
            )
            .unwrap()
        );
        assert!(test(Some("a"), &json!({ "$where": 1 })).is_err());
        assert!(object_allowed("Device.PPP.Interface.", false));
        assert!(object_allowed("Device.PPP.Interface.1.", true));
        assert!(!object_allowed(
            "InternetGatewayDevice.WANDevice.1.WANConnectionDevice.2.",
            true
        ));
        assert!(!object_allowed(
            "InternetGatewayDevice.ManagementServer.",
            false
        ));
    }
}
