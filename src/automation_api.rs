//! Rute API otomasi & konfigurasi perangkat (hanya mode mandiri). Peran: baca = viewer,
//! tag & konfigurasi satu modem = operator, aturan/preset/pengaturan = admin.

use std::collections::BTreeMap;

use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::app::Shared;
use crate::auth::Principal;
use crate::automation::{
    Action, Automation, EVENT_CODES, Preset, PresetDef, Rule, ServerVars, clean_tags, valid_tag,
};
use crate::cwmp::model::{AcsRequest, ParamValue};
use crate::devconfig;
use crate::persist::Dialect;
use crate::provision::{self, Item, RuleDef};
use crate::tasks::NewTask;

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/settings", get(settings_get).put(settings_put))
        .route("/settings/cwmp", put(cwmp_put))
        .route("/settings/nbi", post(nbi_enable).delete(nbi_disable))
        .route("/settings/nbi/reveal", post(nbi_reveal))
        .route("/settings/nbi/allow", get(nbi_allow_get).put(nbi_allow_put))
        .route("/settings/virtual-parameters", get(vp_get).put(vp_put))
        .route(
            "/devices/{key}/workflows",
            get(workflows_list).post(workflow_create),
        )
        .route("/tags", get(tags_list).post(tags_change))
        .route("/devices/{key}/tags", put(tags_set))
        .route("/devices/{key}/config", get(config_get).post(config_set))
        .route("/automation/rules", get(rules_list).post(rule_create))
        .route(
            "/automation/rules/{id}",
            put(rule_update).delete(rule_delete),
        )
        .route("/automation/rules/{id}/preview", post(rule_preview))
        .route("/automation/presets", get(presets_list).post(preset_create))
        .route(
            "/automation/presets/{id}",
            put(preset_update).delete(preset_delete),
        )
        .route("/automation/seed", post(seed))
}

/// Konteks otomasi dari state server; `None` di mode terpadu (tabelnya milik NMS).
pub fn context(s: &crate::app::AppState) -> Option<Automation> {
    if !s.cfg.auto_schema {
        return None;
    }
    Some(Automation {
        pool: s.pool.clone(),
        d: Dialect::from_url(&s.cfg.database_url),
        cipher: s.cfg.field_cipher.clone(),
        tasks: s.tasks.clone()?,
        server: ServerVars {
            cwmp: s.cfg.cwmp.as_ref().and_then(|c| c.credentials.clone()),
            connreq: s
                .cfg
                .connreq
                .as_ref()
                .map(|c| (c.username.clone(), c.password.clone())),
        },
    })
}

#[allow(clippy::result_large_err)]
fn ctx(s: &Shared) -> Result<Automation, Response> {
    context(s).ok_or_else(|| {
        bad(
            StatusCode::SERVICE_UNAVAILABLE,
            "hanya tersedia di mode mandiri (ACS_AUTO_SCHEMA=1)",
        )
    })
}

fn bad(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}
fn invalid(message: &str) -> Response {
    bad(StatusCode::BAD_REQUEST, message)
}
fn fail(e: String) -> Response {
    tracing::error!(error = %e, "otomasi: query gagal");
    StatusCode::SERVICE_UNAVAILABLE.into_response()
}

macro_rules! tryr {
    ($e:expr, $map:expr) => {
        match $e {
            Ok(v) => v,
            Err(e) => return $map(e),
        }
    };
}

// ---------------------------------------------------------------- pengaturan

pub const NAT_SETTING: &str = "connreq_behind_nat";

async fn settings_get(State(s): State<Shared>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let url = tryr!(a.setting("acs_url").await, fail).unwrap_or_default();
    let hours = tryr!(a.refresh_hours().await, fail);
    Json(json!({
        "acs_url": url, "autorefresh_hours": hours,
        "cwmp_user": s.cwmp.as_ref().and_then(|c| c.credentials()).map(|c| c.0),
        "cwmp_enabled": s.cwmp.is_some(),
        "connreq_user": a.server.connreq.as_ref().map(|c| &c.0),
        "connreq_behind_nat": s.connreq.behind_nat(),
        "secret_encryption": a.cipher.is_some(),
        "nbi_revealable": !tryr!(a.setting(crate::nbi::ENC_SETTING).await, fail).unwrap_or_default().is_empty(),
        "nbi_enabled": !tryr!(a.setting(crate::nbi::HASH_SETTING).await, fail).unwrap_or_default().is_empty(),
    }))
    .into_response()
}

#[derive(Deserialize)]
struct CwmpBody {
    username: String,
    /// Kosong = kata sandi lama tetap dipakai.
    #[serde(default)]
    password: String,
}

/// Ganti akun CWMP (modem ke ACS) dan langsung berlakukan.
async fn cwmp_put(
    State(s): State<Shared>,
    Extension(p): Extension<Principal>,
    Json(b): Json<CwmpBody>,
) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let Some(cwmp) = &s.cwmp else {
        return bad(
            StatusCode::SERVICE_UNAVAILABLE,
            "endpoint CWMP nonaktif (ACS_CWMP_BIND tidak diset)",
        );
    };
    if a.cipher.is_none() {
        return bad(
            StatusCode::SERVICE_UNAVAILABLE,
            "kunci enkripsi (CREDENTIAL_ENCRYPTION_KEY) belum diatur di server",
        );
    }
    let user = b.username.trim();
    if user.is_empty()
        || user.chars().count() > 64
        || user.contains(':')
        || user.chars().any(char::is_control)
    {
        return invalid("nama pengguna 1–64 karakter, tanpa titik dua");
    }
    let password = match b.password.is_empty() {
        false => b.password.clone(),
        true => match cwmp.credentials() {
            Some((_, old)) => old,
            None => return invalid("kata sandi wajib diisi"),
        },
    };
    if password.chars().count() > 128 || password.chars().any(char::is_control) {
        return invalid("kata sandi maksimal 128 karakter");
    }
    tryr!(a.save_cwmp(user, &password).await, fail);
    cwmp.set_credentials(Some((user.to_string(), password)));
    tracing::info!(by = %p.username, user, "akun CWMP diganti dari web");
    settings_get(State(s)).await
}

#[derive(Deserialize)]
struct SettingsBody {
    acs_url: Option<String>,
    autorefresh_hours: Option<i64>,
    connreq_behind_nat: Option<bool>,
}

async fn settings_put(State(s): State<Shared>, Json(b): Json<SettingsBody>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    if let Some(url) = b.acs_url.as_deref().map(str::trim) {
        if !url.is_empty() && !crate::bulk_set::valid_acs_url(url) {
            return invalid("URL ACS harus http(s)://host[:port]");
        }
        tryr!(a.set_setting("acs_url", url).await, fail);
    }
    if let Some(h) = b.autorefresh_hours {
        if !(0..=168).contains(&h) {
            return invalid("jeda ambil parameter 0–168 jam (0 = mati)");
        }
        tryr!(
            a.set_setting("autorefresh_hours", &h.to_string()).await,
            fail
        );
    }
    if let Some(on) = b.connreq_behind_nat {
        tryr!(
            a.set_setting(NAT_SETTING, if on { "1" } else { "0" }).await,
            fail
        );
        s.connreq.set_behind_nat(on);
    }
    settings_get(State(s)).await
}

/// Buat kata sandi NBI baru. Ditampilkan sekali; yang disimpan hanya hash-nya.
async fn nbi_enable(State(s): State<Shared>, Extension(who): Extension<Principal>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let password = crate::auth::random_secret();
    tryr!(
        a.set_setting(crate::nbi::HASH_SETTING, &crate::nbi::hash(&password))
            .await,
        fail
    );
    // Tanpa kunci enkripsi, salinan lama dikosongkan: sandi hanya tampil sekali.
    let enc = a.cipher.as_ref().map(|c| c.encrypt(&password));
    tryr!(
        a.set_setting(crate::nbi::ENC_SETTING, enc.as_deref().unwrap_or(""))
            .await,
        fail
    );
    tracing::info!(by = %who.username, "NBI diaktifkan / kata sandi diganti");
    Json(json!({ "password": password })).into_response()
}

async fn nbi_disable(State(s): State<Shared>, Extension(who): Extension<Principal>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    tryr!(a.set_setting(crate::nbi::HASH_SETTING, "").await, fail);
    tryr!(a.set_setting(crate::nbi::ENC_SETTING, "").await, fail);
    tracing::info!(by = %who.username, "NBI dinonaktifkan");
    Json(json!({ "nbi_enabled": false })).into_response()
}

#[derive(Deserialize)]
struct RevealBody {
    password: String,
}

/// Tampilkan lagi kata sandi NBI. Selain peran admin, wajib mengetik sandi login sendiri.
async fn nbi_reveal(
    State(s): State<Shared>,
    Extension(who): Extension<Principal>,
    Json(b): Json<RevealBody>,
) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let refuse = |code: StatusCode, m: &str| (code, Json(json!({ "error": m }))).into_response();
    let Some(uid) = who.user_id else {
        return refuse(
            StatusCode::BAD_REQUEST,
            "hanya bisa dari akun yang login di web",
        );
    };
    match crate::auth::confirm_password(&s.pool, a.d, uid, &who.username, &b.password).await {
        Ok(()) => {}
        // Bukan 401: sesi masih sah, hanya sandi konfirmasi yang salah.
        Err(crate::auth::AuthError::Invalid) => {
            tracing::warn!(by = %who.username, "konfirmasi sandi untuk melihat sandi NBI gagal");
            return refuse(StatusCode::BAD_REQUEST, "kata sandi login salah");
        }
        Err(crate::auth::AuthError::Locked(n)) => {
            return refuse(
                StatusCode::TOO_MANY_REQUESTS,
                &format!("terlalu banyak percobaan; coba lagi dalam {n} detik"),
            );
        }
        Err(_) => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
    let stored = tryr!(a.setting(crate::nbi::ENC_SETTING).await, fail).unwrap_or_default();
    let hash = tryr!(a.setting(crate::nbi::HASH_SETTING).await, fail).unwrap_or_default();
    let password = a
        .cipher
        .as_ref()
        .and_then(|c| c.decrypt(&stored))
        .filter(|p| crate::nbi::hash(p) == hash);
    match password {
        Some(password) => {
            tracing::info!(by = %who.username, "sandi NBI ditampilkan");
            (
                [(header::CACHE_CONTROL, "no-store")],
                Json(json!({ "password": password })),
            )
                .into_response()
        }
        None => refuse(
            StatusCode::CONFLICT,
            "kata sandi ini tidak bisa ditampilkan lagi; ganti kata sandi NBI sekali",
        ),
    }
}

pub(crate) fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

async fn nbi_allow_get(State(s): State<Shared>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let stored = tryr!(a.setting(crate::nbi_allow::SETTING).await, fail).unwrap_or_default();
    let allow = crate::nbi_allow::AllowList::from_setting(&stored);
    // "allowed" dihitung seolah pembatasan aktif, supaya terlihat apa yang akan tertolak.
    let strict = crate::nbi_allow::AllowList {
        enabled: true,
        ..allow.clone()
    };
    let now = unix_now();
    let sources: Vec<Value> = s
        .metrics
        .nbi_sources
        .list()
        .into_iter()
        .map(|(ip, count, last)| {
            json!({ "ip": ip.to_string(), "count": count, "seconds_ago": (now - last).max(0), "allowed": strict.allows(Some(ip)) })
        })
        .collect();
    Json(json!({ "enabled": allow.enabled, "entries": allow.entries, "sources": sources }))
        .into_response()
}

async fn nbi_allow_put(
    State(s): State<Shared>,
    Extension(who): Extension<Principal>,
    Json(b): Json<crate::nbi_allow::AllowList>,
) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let allow = tryr!(b.validated(), |e: String| invalid(&e));
    let value = tryr!(serde_json::to_string(&allow), |e: serde_json::Error| fail(
        e.to_string()
    ));
    tryr!(a.set_setting(crate::nbi_allow::SETTING, &value).await, fail);
    tracing::info!(by = %who.username, enabled = allow.enabled, entries = allow.entries.len(), "daftar IP NBI diubah");
    nbi_allow_get(State(s)).await
}

async fn vp_get(State(s): State<Shared>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let params = tryr!(crate::vparams::load(&a).await, fail);
    Json(json!({ "params": params })).into_response()
}

#[derive(Deserialize)]
struct VpBody {
    /// `null` = kembalikan bawaan.
    params: Option<Vec<crate::vparams::VirtualParam>>,
}

async fn vp_put(State(s): State<Shared>, Json(b): Json<VpBody>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let list = b.params.unwrap_or_else(crate::vparams::builtins);
    if let Err(e) = crate::vparams::validate(&list) {
        return invalid(&e);
    }
    tryr!(crate::vparams::save(&a, &list).await, fail);
    Json(json!({ "params": list })).into_response()
}

// ---------------------------------------------------------------- tag

async fn tags_list(State(s): State<Shared>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    Json(json!({ "tags": tryr!(a.tag_counts().await, fail) })).into_response()
}

#[derive(Deserialize)]
struct TagsBody {
    tags: Vec<String>,
}

async fn tags_set(
    State(s): State<Shared>,
    Path(key): Path<String>,
    Json(b): Json<TagsBody>,
) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let Some(id) = tryr!(a.device_id(&key).await, fail) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match a.set_tags(id, &b.tags).await {
        Ok(tags) => Json(json!({ "tags": tags })).into_response(),
        Err(e) => invalid(&e),
    }
}

/// Tambah/hapus tag pada modem terpilih (`devices`) atau semua hasil saringan (`filter`).
#[derive(Deserialize)]
struct TagsChange {
    #[serde(default)]
    add: Vec<String>,
    #[serde(default)]
    remove: Vec<String>,
    devices: Option<Vec<String>>,
    filter: Option<crate::device_filter::DeviceFilter>,
    /// Jumlah modem yang dilihat pengguna; bila sudah berubah, tidak ada yang diubah.
    expect: Option<usize>,
}

async fn tags_change(
    State(s): State<Shared>,
    Extension(who): Extension<Principal>,
    Json(b): Json<TagsChange>,
) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let add = tryr!(clean_tags(&b.add), |e: String| invalid(&e));
    let remove = tryr!(clean_tags(&b.remove), |e: String| invalid(&e));
    if add.is_empty() && remove.is_empty() {
        return invalid("isi tag yang ditambah atau pilih tag yang dihapus");
    }
    let ids = match (&b.devices, &b.filter) {
        (Some(keys), None) => tryr!(a.ids_of(keys).await, fail),
        (None, Some(f)) => tryr!(a.ids_matching(&f.sql(a.d, true)).await, fail),
        _ => return invalid("pilih modem atau saringan"),
    };
    if b.expect.is_some_and(|n| n != ids.len()) {
        return (
            StatusCode::CONFLICT,
            Json(json!({ "error": format!("jumlah modem berubah menjadi {}; periksa lagi lalu ulangi", ids.len()) })),
        )
            .into_response();
    }
    let full = tryr!(a.change_tags(&ids, &add, &remove).await, fail);
    tracing::info!(by = %who.username, devices = ids.len(), ?add, ?remove, "tag diubah");
    Json(json!({ "devices": ids.len(), "full": full })).into_response()
}

// ---------------------------------------------------------------- konfigurasi modem

pub(crate) struct Loaded {
    pub data_model: String,
    pub params: devconfig::Params,
    tags: Vec<String>,
}

pub(crate) async fn load(a: &Automation, key: &str) -> Result<Option<Loaded>, String> {
    use sqlx::Row;
    let sql = |q: &str| sqlx::AssertSqlSafe(a.d.sql(q));
    let Some(row) = sqlx::query(sql(
        "SELECT id, data_model FROM acs_devices WHERE device_key = $1",
    ))
    .bind(key.to_string())
    .fetch_optional(&a.pool)
    .await
    .map_err(|e| e.to_string())?
    else {
        return Ok(None);
    };
    let id: i64 = row
        .try_get::<i64, _>("id")
        .or_else(|_| row.try_get::<i32, _>("id").map(i64::from))
        .map_err(|e| e.to_string())?;
    let rows = sqlx::query(sql(
        "SELECT path, value, xsd_type, CASE WHEN writable IS NULL THEN 2 WHEN writable THEN 1 ELSE 0 END AS w, \
         CASE WHEN secret THEN 1 ELSE 0 END AS secret FROM acs_parameters WHERE device_id = $1",
    ))
    .bind(id)
    .fetch_all(&a.pool)
    .await
    .map_err(|e| e.to_string())?;
    let flag = |r: &sqlx::any::AnyRow, c: &str| {
        r.try_get::<i64, _>(c)
            .or_else(|_| r.try_get::<i32, _>(c).map(i64::from))
            .unwrap_or(0)
    };
    let params = rows
        .iter()
        .map(|r| {
            let w = flag(r, "w");
            let p = devconfig::Param {
                value: r.try_get("value").unwrap_or_default(),
                xsd_type: r.try_get("xsd_type").unwrap_or_default(),
                writable: (w != 2).then_some(w == 1),
                secret: flag(r, "secret") == 1,
            };
            (r.try_get("path").unwrap_or_default(), p)
        })
        .collect();
    Ok(Some(Loaded {
        data_model: row
            .try_get::<Option<String>, _>("data_model")
            .ok()
            .flatten()
            .unwrap_or_default(),
        params,
        tags: a.tags(id).await?,
    }))
}

async fn config_get(State(s): State<Shared>, Path(key): Path<String>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let Some(d) = tryr!(load(&a, &key).await, fail) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    Json(json!({
        "sections": devconfig::build(&d.data_model, &d.params),
        "hosts": devconfig::hosts(&d.params),
        "wifi_clients": devconfig::wifi_clients(&d.params),
        "clients": devconfig::clients(&d.params),
        "tags": d.tags,
    }))
    .into_response()
}

#[derive(Deserialize)]
struct ConfigChange {
    name: String,
    value: String,
}
#[derive(Deserialize)]
struct ConfigBody {
    changes: Vec<ConfigChange>,
}

async fn config_set(
    State(s): State<Shared>,
    Extension(who): Extension<Principal>,
    Path(key): Path<String>,
    Json(b): Json<ConfigBody>,
) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    if b.changes.is_empty() || b.changes.len() > 40 {
        return invalid("isi 1–40 perubahan");
    }
    let Some(d) = tryr!(load(&a, &key).await, fail) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let sections = devconfig::build(&d.data_model, &d.params);
    let fields: BTreeMap<&str, &devconfig::Field> = sections
        .iter()
        .flat_map(|s| &s.fields)
        .filter(|f| f.editable)
        .map(|f| (f.name.as_str(), f))
        .collect();
    let (mut params, mut names) = (Vec::new(), Vec::new());
    for c in &b.changes {
        let Some(f) = fields.get(c.name.as_str()) else {
            return invalid(&format!("parameter tidak boleh diubah: {}", c.name));
        };
        let value = match devconfig::validate(f, &c.value) {
            Ok(v) => v,
            Err(e) => return invalid(&e),
        };
        for name in std::iter::once(&f.name).chain(&f.also) {
            params.push(ParamValue {
                name: name.clone(),
                value: value.clone(),
                xsd_type: f.xsd.into(),
            });
            names.push(name.clone());
        }
    }
    let new = |request| NewTask {
        device_key: key.clone(),
        request,
        priority: 0,
        expires_in_secs: Some(3600),
        max_attempts: None,
        idempotency_key: None,
        created_by: Some(who.username.clone()),
    };
    let set = AcsRequest::SetParameterValues {
        params,
        parameter_key: "web-config".into(),
    };
    let task = match a.tasks.create(new(set)).await {
        Ok((v, _)) => v["id"].clone(),
        Err(e) => return invalid(&e.to_string()),
    };
    // Baca ulang agar halaman menampilkan nilai dari modem, bukan nilai lama.
    if let Err(e) = a
        .tasks
        .create(new(AcsRequest::GetParameterValues { names }))
        .await
    {
        tracing::warn!(device = %key, error = %e, "baca ulang konfigurasi tidak diantrekan");
    }
    Json(json!({ "task_id": task })).into_response()
}

// ---------------------------------------------------------------- workflow

async fn workflows_list(State(s): State<Shared>, Path(key): Path<String>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let Some(id) = tryr!(a.device_id(&key).await, fail) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    Json(json!({ "workflows": tryr!(a.workflows_of(id).await, fail) })).into_response()
}

#[derive(Deserialize)]
struct WorkflowBody {
    kind: String,
    vlan: Option<i64>,
    username: Option<String>,
    password: Option<String>,
}

async fn workflow_create(
    State(s): State<Shared>,
    Extension(who): Extension<Principal>,
    Path(key): Path<String>,
    Json(b): Json<WorkflowBody>,
) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let Some((id, maker)) = tryr!(a.device_maker(&key).await, fail) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let (args, password) = match crate::workflows::validate(
        &b.kind,
        &maker,
        b.vlan,
        b.username.as_deref(),
        b.password.as_deref(),
    ) {
        Ok(v) => v,
        Err(e) => return invalid(&e),
    };
    match a
        .create_workflow(
            id,
            &b.kind,
            &args,
            password.as_deref(),
            &who.username,
            false,
        )
        .await
    {
        Ok(Some(w)) => {
            tracing::info!(workflow = w, kind = %b.kind, device = %key, by = %who.username, "workflow dibuat");
            Json(json!({ "id": w })).into_response()
        }
        Ok(None) => bad(
            StatusCode::CONFLICT,
            "workflow jenis ini masih berjalan pada modem tersebut",
        ),
        Err(e) => invalid(&e),
    }
}

// ---------------------------------------------------------------- aturan

fn rule_json(r: &Rule, counts: Option<&BTreeMap<String, i64>>) -> Value {
    let desc = r.builtin_key.as_deref().and_then(|k| {
        provision::builtins()
            .into_iter()
            .find(|b| b.key == k)
            .map(|b| b.desc)
    });
    let vars: BTreeMap<&String, Value> = r
        .def
        .vars
        .iter()
        .map(|(k, v)| {
            let shown = if v.secret { "" } else { v.value.as_str() };
            (
                k,
                json!({ "secret": v.secret, "has_value": !v.value.is_empty(), "value": shown }),
            )
        })
        .collect();
    json!({
        "id": r.id, "builtin_key": r.builtin_key, "name": r.name, "description": desc.unwrap_or(""),
        "enabled": r.enabled, "mode": r.mode, "data_model": r.def.filter.data_model,
        "manufacturers": r.def.filter.manufacturers, "products": r.def.filter.products,
        "skip_products": r.def.filter.skip_products, "params": r.def.params, "vars": vars,
        "counts": counts.cloned().unwrap_or_default(),
    })
}

async fn rules_list(State(s): State<Shared>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let rules = tryr!(a.rules().await, fail);
    let counts = tryr!(a.rule_counts().await, fail);
    Json(json!({ "rules": rules.iter().map(|r| rule_json(r, counts.get(&r.id))).collect::<Vec<_>>() })).into_response()
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RuleBody {
    name: Option<String>,
    enabled: Option<bool>,
    mode: Option<String>,
    data_model: Option<String>,
    manufacturers: Option<String>,
    products: Option<String>,
    skip_products: Option<String>,
    params: Option<Vec<Item>>,
    vars: Option<BTreeMap<String, String>>,
    confirm: bool,
}

fn clean(s: &str, max: usize) -> bool {
    s.len() <= max && !s.chars().any(char::is_control)
}

fn valid_path(p: &str) -> bool {
    p.len() <= 256
        && ["{root}.", "InternetGatewayDevice.", "Device."]
            .iter()
            .any(|r| p.starts_with(r))
        && p.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-*{}[]:".contains(c))
}

fn valid_mode(m: &str) -> bool {
    matches!(m, "dry_run" | "apply")
}

fn apply_rule_body(a: &Automation, rule: &mut Rule, b: RuleBody) -> Result<(), String> {
    let was_live = rule.enabled && rule.mode == "apply";
    if let Some(n) = b.name {
        rule.name = n.trim().to_string();
    }
    if rule.name.is_empty() || !clean(&rule.name, 120) {
        return Err("nama 1–120 karakter".into());
    }
    rule.enabled = b.enabled.unwrap_or(rule.enabled);
    if let Some(m) = b.mode {
        rule.mode = m;
    }
    if !valid_mode(&rule.mode) {
        return Err("mode harus dry_run atau apply".into());
    }
    if let Some(v) = b.data_model {
        if !matches!(v.as_str(), "" | "tr098" | "tr181") {
            return Err("data model harus kosong, tr098, atau tr181".into());
        }
        rule.def.filter.data_model = v;
    }
    let f = &mut rule.def.filter;
    for (target, value) in [
        (&mut f.manufacturers, b.manufacturers),
        (&mut f.products, b.products),
        (&mut f.skip_products, b.skip_products),
    ] {
        if let Some(v) = value {
            if !clean(&v, 200) {
                return Err("saringan modem maksimal 200 karakter".into());
            }
            *target = v.trim().to_string();
        }
    }
    if let Some(params) = b.params {
        if params.len() > 200 {
            return Err("maksimal 200 parameter".into());
        }
        for it in &params {
            if !valid_path(&it.path)
                || !clean(&it.value, 256)
                || !provision::XSD.contains(&it.typ.as_str())
            {
                return Err(format!(
                    "parameter tidak valid: {}",
                    it.path.chars().take(60).collect::<String>()
                ));
            }
            let is_var = it.value.starts_with('{') && it.value.ends_with('}');
            if (it.secret || crate::persist::is_secret_path(&it.path))
                && !it.value.is_empty()
                && !is_var
            {
                return Err("nilai rahasia harus memakai variabel, mis. {admin_pass}".into());
            }
        }
        // Variabel baru yang dipakai parameter otomatis terdaftar (rahasia bila dipakai di path rahasia).
        for it in &params {
            if let Some(name) = it.value.strip_prefix('{').and_then(|v| v.strip_suffix('}'))
                && !provision::SYSTEM_VARS.contains(&name)
            {
                let secret = it.secret || crate::persist::is_secret_path(&it.path);
                rule.def
                    .vars
                    .entry(name.to_string())
                    .or_insert_with(|| provision::Var {
                        value: String::new(),
                        secret,
                    });
            }
        }
        rule.def.params = params;
    }
    for (name, value) in b.vars.unwrap_or_default() {
        let Some(old) = rule.def.vars.get(&name) else {
            return Err(format!("variabel tidak dikenal: {name}"));
        };
        if !clean(&value, 128) {
            return Err(format!("nilai {name} maksimal 128 karakter"));
        }
        if old.secret && value.is_empty() {
            continue; // rahasia kosong = pertahankan yang lama
        }
        let var = a.store_var(&value, old.secret)?;
        rule.def.vars.insert(name, var);
    }
    if rule.enabled && rule.mode == "apply" && !was_live && !b.confirm {
        return Err("menerapkan aturan ke modem butuh konfirmasi".into());
    }
    Ok(())
}

async fn rule_create(
    State(s): State<Shared>,
    Extension(who): Extension<Principal>,
    Json(b): Json<RuleBody>,
) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let mut rule = Rule {
        id: 0,
        builtin_key: None,
        name: String::new(),
        enabled: false,
        mode: "dry_run".into(),
        def: RuleDef::default(),
    };
    if let Err(e) = apply_rule_body(&a, &mut rule, b) {
        return invalid(&e);
    }
    rule.id = tryr!(a.insert_rule(&rule, &who.username).await, fail);
    tracing::info!(rule = rule.id, by = %who.username, "aturan provision dibuat");
    Json(rule_json(&rule, None)).into_response()
}

async fn rule_update(
    State(s): State<Shared>,
    Extension(who): Extension<Principal>,
    Path(id): Path<i64>,
    Json(b): Json<RuleBody>,
) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let Some(mut rule) = tryr!(a.rule(id).await, fail) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if let Err(e) = apply_rule_body(&a, &mut rule, b) {
        return invalid(&e);
    }
    tryr!(a.save_rule(&rule, &who.username).await, fail);
    tracing::info!(rule = id, enabled = rule.enabled, mode = %rule.mode, by = %who.username, "aturan provision diubah");
    Json(rule_json(&rule, None)).into_response()
}

async fn rule_delete(State(s): State<Shared>, Path(id): Path<i64>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    match tryr!(a.delete("acs_prov_rules", id).await, fail) {
        true => Json(json!({ "deleted": true })).into_response(),
        false => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn rule_preview(State(s): State<Shared>, Path(id): Path<i64>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let Some(rule) = tryr!(a.rule(id).await, fail) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    Json(tryr!(a.preview(&rule).await, fail)).into_response()
}

// ---------------------------------------------------------------- preset

fn preset_json(p: &Preset) -> Value {
    json!({
        "id": p.id, "builtin_key": p.builtin_key, "name": p.name, "enabled": p.enabled, "mode": p.mode,
        "events": p.def.events, "require_tag": p.def.require_tag, "data_model": p.def.filter.data_model,
        "manufacturers": p.def.filter.manufacturers, "products": p.def.filter.products,
        "skip_products": p.def.filter.skip_products, "actions": p.def.actions,
        "matched": p.matched, "executed": p.executed,
    })
}

async fn presets_list(State(s): State<Shared>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let presets = tryr!(a.presets().await, fail);
    Json(json!({ "presets": presets.iter().map(preset_json).collect::<Vec<_>>(), "event_codes": EVENT_CODES })).into_response()
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct PresetBody {
    name: Option<String>,
    enabled: Option<bool>,
    mode: Option<String>,
    events: Option<String>,
    require_tag: Option<String>,
    data_model: Option<String>,
    manufacturers: Option<String>,
    products: Option<String>,
    skip_products: Option<String>,
    actions: Option<Vec<Action>>,
}

async fn apply_preset_body(a: &Automation, p: &mut Preset, b: PresetBody) -> Result<(), String> {
    if let Some(n) = b.name {
        p.name = n.trim().to_string();
    }
    if p.name.is_empty() || !clean(&p.name, 120) {
        return Err("nama 1–120 karakter".into());
    }
    p.enabled = b.enabled.unwrap_or(p.enabled);
    if let Some(m) = b.mode {
        p.mode = m;
    }
    if !valid_mode(&p.mode) {
        return Err("mode harus dry_run atau apply".into());
    }
    let d: &mut PresetDef = &mut p.def;
    if let Some(events) = b.events {
        let known: Vec<String> = EVENT_CODES.iter().map(|c| c.to_lowercase()).collect();
        if provision::split(&events).iter().any(|e| !known.contains(e)) {
            return Err("kode event tidak dikenal".into());
        }
        d.events = events;
    }
    if let Some(t) = b.require_tag {
        let t = t.trim().to_lowercase();
        if !t.is_empty() && !valid_tag(&t) {
            return Err("tag wajib tidak valid".into());
        }
        d.require_tag = t;
    }
    if let Some(v) = b.data_model {
        if !matches!(v.as_str(), "" | "tr098" | "tr181") {
            return Err("data model harus kosong, tr098, atau tr181".into());
        }
        d.filter.data_model = v;
    }
    for (target, value) in [
        (&mut d.filter.manufacturers, b.manufacturers),
        (&mut d.filter.products, b.products),
        (&mut d.filter.skip_products, b.skip_products),
    ] {
        if let Some(v) = value {
            if !clean(&v, 200) {
                return Err("saringan modem maksimal 200 karakter".into());
            }
            *target = v.trim().to_string();
        }
    }
    if let Some(actions) = b.actions {
        d.actions = actions;
    }
    if d.actions.is_empty() || d.actions.len() > 6 {
        return Err("isi 1–6 aksi".into());
    }
    for x in &d.actions {
        match x.kind.as_str() {
            "add_tag" | "remove_tag" if x.tag.as_deref().is_some_and(valid_tag) => {}
            "refresh_params" => {}
            "run_workflow"
                if x.workflow
                    .as_deref()
                    .is_some_and(|k| crate::workflows::PRESET_KINDS.contains(&k)) => {}
            "run_provision" if x.rule_id.is_some() => {
                if a.rule(x.rule_id.unwrap_or_default()).await?.is_none() {
                    return Err("aturan provision tidak ditemukan".into());
                }
            }
            _ => return Err("aksi tidak valid".into()),
        }
    }
    Ok(())
}

async fn preset_create(
    State(s): State<Shared>,
    Extension(who): Extension<Principal>,
    Json(b): Json<PresetBody>,
) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let mut p = Preset {
        id: 0,
        builtin_key: None,
        name: String::new(),
        enabled: false,
        mode: "dry_run".into(),
        def: PresetDef::default(),
        last_event_id: 0,
        matched: 0,
        executed: 0,
    };
    if let Err(e) = apply_preset_body(&a, &mut p, b).await {
        return invalid(&e);
    }
    p.id = tryr!(a.save_preset(&p, false, &who.username).await, fail);
    Json(preset_json(&p)).into_response()
}

async fn preset_update(
    State(s): State<Shared>,
    Extension(who): Extension<Principal>,
    Path(id): Path<i64>,
    Json(b): Json<PresetBody>,
) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let Some(mut p) = tryr!(a.presets().await, fail)
        .into_iter()
        .find(|p| p.id == id)
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let was = p.enabled;
    if let Err(e) = apply_preset_body(&a, &mut p, b).await {
        return invalid(&e);
    }
    tryr!(
        a.save_preset(&p, p.enabled && !was, &who.username).await,
        fail
    );
    tracing::info!(preset = id, enabled = p.enabled, mode = %p.mode, by = %who.username, "preset diubah");
    Json(preset_json(&p)).into_response()
}

async fn preset_delete(State(s): State<Shared>, Path(id): Path<i64>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    match tryr!(a.delete("acs_presets", id).await, fail) {
        true => Json(json!({ "deleted": true })).into_response(),
        false => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn seed(State(s): State<Shared>, Extension(who): Extension<Principal>) -> Response {
    let a = tryr!(ctx(&s), |r| r);
    let n = tryr!(a.seed_presets(&who.username).await, fail);
    Json(json!({ "created": n })).into_response()
}
