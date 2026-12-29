//! Router HTTP internal: health, readiness, metrik, dan API internal ber-token.
//! Endpoint CWMP untuk modem dilayani router terpisah (`cwmp::server`) di port sendiri.

use std::sync::Arc;

use axum::extract::{Path, Query};
use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use serde_json::json;
use sqlx::AnyPool;
use tower::limit::ConcurrencyLimitLayer;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::timeout::TimeoutLayer;

use crate::auth::{Principal, Role};
use crate::config::Config;
use crate::cwmp::model::AcsRequest;
use crate::cwmp::server::CwmpState;
use crate::db;
use crate::metrics::Metrics;
use crate::persist::DbEventSink;
use crate::tasks::{NewTask, TaskError, TaskQueue};

pub struct AppState {
    pub cfg: Config,
    pub pool: AnyPool,
    pub metrics: Metrics,
    /// Ada bila endpoint CWMP diaktifkan (`ACS_CWMP_BIND`).
    pub cwmp: Option<Arc<CwmpState>>,
    /// Penyimpan Inform (ada bila CWMP aktif).
    pub sink: Option<Arc<DbEventSink>>,
    /// Antrean tugas persisten.
    pub tasks: Option<Arc<TaskQueue>>,
    pub connreq: Arc<crate::connreq::ConnReq>,
}

pub type Shared = Arc<AppState>;

pub fn router(state: Shared) -> Router {
    let api = Router::new()
        .route("/status", get(status))
        .route("/tasks", get(list_tasks).post(create_task))
        .route("/tasks/{id}", get(get_task))
        .route("/tasks/{id}/cancel", post(cancel_task))
        .route("/profiles", get(list_profiles))
        .route("/profiles/{key}", get(get_profile))
        .route("/devices/{id}/connection-request", post(connection_request))
        .route("/cwmp/rejected", get(list_rejected))
        .route("/enrolment", get(list_enrolment))
        .route("/enrolment/approve", post(approve_enrolment))
        .route("/enrolment/dismiss", post(dismiss_enrolment))
        .route("/overview", get(overview))
        .route("/devices", get(list_devices))
        .route("/device-facets", get(device_facets))
        .route(
            "/devices/{key}",
            get(get_device).delete(crate::removal::remove_one),
        )
        .route("/devices/{key}/events", get(device_events))
        .route("/devices/{key}/state", get(device_state))
        .route("/parameters", get(param_search))
        .route("/faults", get(list_faults))
        .route("/devices/{key}/tasks/clear", post(clear_device_tasks))
        .route("/sync/{table}", get(sync_export).post(sync_import))
        .route("/system/update", get(update_check).post(update_apply))
        .route("/auth/me", get(auth_me))
        .route("/auth/logout", post(auth_logout))
        .route("/auth/password", post(auth_password))
        .route("/users", get(users_list).post(users_create))
        .route(
            "/users/{id}",
            axum::routing::patch(users_update).delete(users_delete),
        )
        .merge(crate::automation_api::routes())
        .merge(crate::bulk::routes())
        .merge(crate::bot::routes())
        .merge(crate::branding::routes())
        .merge(crate::portmap::routes())
        .merge(crate::wan::routes())
        .merge(crate::system::routes())
        .merge(crate::tunnel::routes())
        .merge(crate::removal::routes())
        .route_layer(middleware::from_fn_with_state(state.clone(), require_token))
        // Login publik (tanpa token); dibatasi per IP + nama pengguna.
        .route("/auth/login", post(auth_login));

    let upload = crate::bulk::upload_routes()
        .merge(crate::import::routes())
        .route_layer(middleware::from_fn_with_state(state.clone(), require_token))
        .layer(ConcurrencyLimitLayer::new(2))
        .with_state(state.clone());

    Router::new()
        .route("/", get(ui_index))
        .route("/assets/{name}", get(ui_asset))
        .route("/healthz", get(healthz))
        .route("/readyz", get(readyz))
        .route("/metrics", get(metrics))
        .nest("/api/v1", api)
        .nest("/nbi", crate::nbi::routes(state.clone()))
        .layer(middleware::from_fn_with_state(state.clone(), count))
        .layer(RequestBodyLimitLayer::new(state.cfg.max_body_bytes))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            state.cfg.request_timeout,
        ))
        .layer(ConcurrencyLimitLayer::new(
            state.cfg.max_concurrent_requests,
        ))
        .with_state(state)
        // Ditambahkan setelah lapisan di atas: unggahan punya batas sendiri.
        .merge(upload)
}

/// Front end (React, sumber di `frontend/`) dibangun ke `frontend/dist` lalu ditanam di binary.
/// Back end hanya menyajikan berkas ini; semua data lewat `/api/v1` ber-token.
fn static_file(content_type: &'static str, body: &'static [u8]) -> Response {
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, "no-store"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::X_FRAME_OPTIONS, "DENY"),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'self'; img-src 'self' data:; style-src 'self'; script-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'",
            ),
        ],
        body,
    )
        .into_response()
}

async fn ui_index() -> Response {
    let mut res = static_file(
        "text/html; charset=utf-8",
        include_bytes!("../frontend/dist/index.html"),
    );
    // `no-transform`: proxy seperti Cloudflare tidak menyisipkan skrip inline ke halaman, yang
    // selalu ditolak CSP kita dan muncul sebagai galat di console.
    res.headers_mut().insert(
        header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store, no-transform"),
    );
    res
}

async fn ui_asset(Path(name): Path<String>) -> Response {
    let (content_type, body): (&'static str, &'static [u8]) = match name.as_str() {
        "app.js" => (
            "text/javascript; charset=utf-8",
            include_bytes!("../frontend/dist/assets/app.js"),
        ),
        "index.css" => (
            "text/css; charset=utf-8",
            include_bytes!("../frontend/dist/assets/index.css"),
        ),
        "ibm-plex-mono-latin-400-normal.woff" => (
            "font/woff",
            include_bytes!("../frontend/dist/assets/ibm-plex-mono-latin-400-normal.woff"),
        ),
        "ibm-plex-mono-latin-400-normal.woff2" => (
            "font/woff2",
            include_bytes!("../frontend/dist/assets/ibm-plex-mono-latin-400-normal.woff2"),
        ),
        "ibm-plex-sans-latin-400-normal.woff" => (
            "font/woff",
            include_bytes!("../frontend/dist/assets/ibm-plex-sans-latin-400-normal.woff"),
        ),
        "ibm-plex-sans-latin-400-normal.woff2" => (
            "font/woff2",
            include_bytes!("../frontend/dist/assets/ibm-plex-sans-latin-400-normal.woff2"),
        ),
        "ibm-plex-sans-latin-500-normal.woff" => (
            "font/woff",
            include_bytes!("../frontend/dist/assets/ibm-plex-sans-latin-500-normal.woff"),
        ),
        "ibm-plex-sans-latin-500-normal.woff2" => (
            "font/woff2",
            include_bytes!("../frontend/dist/assets/ibm-plex-sans-latin-500-normal.woff2"),
        ),
        "ibm-plex-sans-latin-600-normal.woff" => (
            "font/woff",
            include_bytes!("../frontend/dist/assets/ibm-plex-sans-latin-600-normal.woff"),
        ),
        "ibm-plex-sans-latin-600-normal.woff2" => (
            "font/woff2",
            include_bytes!("../frontend/dist/assets/ibm-plex-sans-latin-600-normal.woff2"),
        ),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    static_file(content_type, body)
}

fn clip(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn dialect(s: &Shared) -> crate::persist::Dialect {
    crate::persist::Dialect::from_url(&s.cfg.database_url)
}

fn db_fail(e: String) -> Response {
    tracing::error!(error = %e, "query database gagal");
    StatusCode::SERVICE_UNAVAILABLE.into_response()
}

async fn overview(State(s): State<Shared>) -> Response {
    match crate::devices::overview(&s.pool, dialect(&s)).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => db_fail(e),
    }
}

#[derive(serde::Deserialize, Default)]
struct PageQuery {
    sort: Option<String>,
    page: Option<i64>,
    per_page: Option<i64>,
}

async fn list_devices(
    State(s): State<Shared>,
    Query(filter): Query<crate::device_filter::DeviceFilter>,
    Query(q): Query<PageQuery>,
) -> Response {
    let per = q.per_page.unwrap_or(50).clamp(1, 1000);
    let page = q.page.unwrap_or(1).clamp(1, 1_000_000);
    let d = dialect(&s);
    let sql = filter.sql(d, s.cfg.auto_schema);
    let offset = (page - 1) * per;
    match crate::devices::list(&s.pool, d, &sql, q.sort.as_deref(), per, offset).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => db_fail(e),
    }
}

async fn device_facets(State(s): State<Shared>) -> Response {
    match crate::device_filter::facets(&s.pool).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => db_fail(e),
    }
}

#[derive(serde::Deserialize, Default)]
struct DetailQuery {
    prefix: Option<String>,
    limit: Option<i64>,
}

async fn get_device(
    State(s): State<Shared>,
    Path(key): Path<String>,
    Query(q): Query<DetailQuery>,
) -> Response {
    let prefix = q.prefix.as_deref().map(|p| clip(p, 200));
    let prefix = prefix.as_deref();
    match crate::devices::detail(&s.pool, dialect(&s), &key, prefix).await {
        Ok(Some(v)) => Json(v).into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => db_fail(e),
    }
}

async fn device_events(
    State(s): State<Shared>,
    Path(key): Path<String>,
    Query(q): Query<DetailQuery>,
) -> Response {
    match crate::devices::events(
        &s.pool,
        dialect(&s),
        &key,
        q.limit.unwrap_or(50).clamp(1, 200),
    )
    .await
    {
        Ok(Some(v)) => Json(v).into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => db_fail(e),
    }
}

async fn device_state(State(s): State<Shared>, Path(key): Path<String>) -> Response {
    match crate::devices::state(&s.pool, dialect(&s), &key).await {
        Ok(Some(v)) => Json(v).into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => db_fail(e),
    }
}

#[derive(serde::Deserialize, Default)]
struct ParamQuery {
    paths: Option<String>,
    device_keys: Option<String>,
    limit: Option<i64>,
}

/// `GET /parameters?paths=a,b&device_keys=k1,k2` — nilai path tertentu (maks 50 path, 500 perangkat).
async fn param_search(State(s): State<Shared>, Query(q): Query<ParamQuery>) -> Response {
    let split = |v: &Option<String>, max: usize| -> Vec<String> {
        v.as_deref()
            .unwrap_or("")
            .split(',')
            .map(|x| clip(x.trim(), 256))
            .filter(|x| !x.is_empty())
            .take(max)
            .collect()
    };
    let paths = split(&q.paths, 50);
    if paths.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "isi paths (dipisah koma)" })),
        )
            .into_response();
    }
    let keys = split(&q.device_keys, 500);
    match crate::devices::param_search(&s.pool, dialect(&s), &paths, &keys, q.limit.unwrap_or(5000))
        .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => db_fail(e),
    }
}

#[derive(serde::Deserialize, Default)]
struct SyncQuery {
    since: Option<String>,
    after_id: Option<i64>,
    limit: Option<i64>,
    offset: Option<i64>,
}

async fn sync_export(
    State(s): State<Shared>,
    Path(t): Path<String>,
    Query(q): Query<SyncQuery>,
) -> Response {
    let Some(table) = crate::sync::table(&t) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if let Some(since) = q.since.as_deref().filter(|v| !crate::sync::valid_ts(v)) {
        let _ = since;
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "since harus berbentuk YYYY-MM-DD HH:MM:SS (UTC)" })),
        )
            .into_response();
    }
    let d = dialect(&s);
    let time = match crate::sync::server_time(&s.pool, d).await {
        Ok(t) => t,
        Err(e) => return db_fail(e),
    };
    match table
        .export(
            &s.pool,
            d,
            q.since.as_deref(),
            q.after_id.unwrap_or(0).max(0),
            q.limit.unwrap_or(1000),
            q.offset.unwrap_or(0),
        )
        .await
    {
        Ok(mut v) => {
            v["server_time"] = json!(time);
            Json(v).into_response()
        }
        Err(e) => db_fail(e),
    }
}

#[derive(serde::Deserialize)]
struct SyncImport {
    rows: Vec<serde_json::Value>,
}

async fn sync_import(
    State(s): State<Shared>,
    Path(t): Path<String>,
    Json(b): Json<SyncImport>,
) -> Response {
    let Some(table) = crate::sync::table(&t) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if b.rows.len() > crate::sync::MAX_IMPORT_ROWS {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(json!({ "error": format!("maksimal {} baris per permintaan", crate::sync::MAX_IMPORT_ROWS) })),
        )
            .into_response();
    }
    let d = dialect(&s);
    match table.import(&s.pool, d, &b.rows).await {
        Ok(n) => {
            table.fix_sequence(&s.pool, d).await;
            tracing::info!(table = table.name, rows = n, "impor sinkronisasi");
            Json(json!({ "table": table.name, "imported": n })).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))).into_response(),
    }
}

async fn update_check(State(s): State<Shared>) -> Response {
    let Some(script) = s.cfg.update_script.clone() else {
        return Json(json!({
            "enabled": false, "current": env!("CARGO_PKG_VERSION"),
            "message": "pembaruan dari web nonaktif (ACS_UPDATE_SCRIPT tidak diset; pasang lewat install.sh)",
        }))
        .into_response();
    };
    match crate::update::check(&script).await {
        Ok(mut v) => {
            v["enabled"] = json!(true);
            v["progress"] = crate::update::progress();
            Json(v).into_response()
        }
        Err(e) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "enabled": true, "current": env!("CARGO_PKG_VERSION"), "error": e, "progress": crate::update::progress() })),
        )
            .into_response(),
    }
}

async fn update_apply(State(s): State<Shared>) -> Response {
    let Some(script) = s.cfg.update_script.clone() else {
        return (
            StatusCode::CONFLICT,
            Json(json!({ "error": "pembaruan dari web nonaktif" })),
        )
            .into_response();
    };
    match crate::update::start(script) {
        Ok(()) => {
            tracing::warn!("pembaruan dimulai dari web");
            (StatusCode::ACCEPTED, Json(json!({ "started": true }))).into_response()
        }
        Err(m) => (StatusCode::CONFLICT, Json(json!({ "error": m }))).into_response(),
    }
}

async fn healthz() -> &'static str {
    "ok"
}

async fn readyz(State(s): State<Shared>) -> Response {
    if let Err(e) = db::ping(&s.pool).await {
        s.metrics.db_ready_failed();
        tracing::warn!(error = %e, "database belum siap");
        // Pesan error DB tidak dikirim ke klien (bisa memuat path/host).
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "ready": false, "reason": "database" })),
        )
            .into_response();
    }
    if let Err(table) = db::check_schema(&s.pool).await {
        s.metrics.db_ready_failed();
        tracing::warn!(%table, "tabel ACS belum ada — jalankan/perbarui NMS agar db.create_all() membuatnya");
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "ready": false, "reason": "schema", "missing": table })),
        )
            .into_response();
    }
    (StatusCode::OK, Json(json!({ "ready": true }))).into_response()
}

async fn metrics(State(s): State<Shared>, headers: HeaderMap) -> Response {
    if !token_ok(&headers, &s.cfg.internal_token) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let mut body = s.metrics.render();
    if let Some(c) = &s.cwmp {
        body.push_str(&c.metrics.render(c.store.len()));
    }
    if let Some(q) = &s.tasks {
        body.push_str(&q.render_metrics());
    }
    {
        let m = &s.connreq.metrics;
        use std::sync::atomic::Ordering::Relaxed;
        body.push_str(&format!(
            "# HELP acs_connreq_total Connection Request ke CPE menurut hasil.\n# TYPE acs_connreq_total counter\nacs_connreq_total{{result=\"sent\"}} {}\nacs_connreq_total{{result=\"failed\"}} {}\nacs_connreq_total{{result=\"blocked\"}} {}\n",
            m.sent.load(Relaxed), m.failed.load(Relaxed), m.blocked.load(Relaxed)
        ));
    }
    if let Some(k) = &s.sink {
        let n = k.failures.load(std::sync::atomic::Ordering::Relaxed);
        body.push_str(&format!("# HELP acs_db_write_failures_total Penulisan Inform/event ke DB yang gagal.\n# TYPE acs_db_write_failures_total counter\nacs_db_write_failures_total {n}\n"));
    }
    ([(header::CONTENT_TYPE, "text/plain; version=0.0.4")], body).into_response()
}

async fn status(State(s): State<Shared>) -> Json<serde_json::Value> {
    let db_ok = db::ping(&s.pool).await.is_ok();
    let schema_ok = db_ok && db::check_schema(&s.pool).await.is_ok();
    Json(json!({
        "service": "salfanet-acs",
        "version": env!("CARGO_PKG_VERSION"),
        "uptime_seconds": s.metrics.uptime_secs(),
        "database": if db_ok { "ok" } else { "unavailable" },
        "schema": if schema_ok { "ok" } else { "missing" },
        "cwmp": match &s.cwmp {
            None => json!({ "enabled": false }),
            Some(c) => json!({
                "enabled": true,
                "bind": c.cfg.bind.to_string(),
                "active_sessions": c.store.len(),
                "auth": c.credentials().is_some(),
                "enrolment": c.cfg.enrolment.as_str(),
                "pending_enrolment": c.pending.len(),
                "informs_per_min": c.cfg.limits.informs_per_min,
                "auth_fail_max": c.cfg.limits.auth_fail_max,
                "blocked_ips": c.limiter.blocked_count(std::time::Instant::now()),
            }),
        },
        "task_queue": match &s.tasks {
            None => json!({ "enabled": false }),
            Some(_) => json!({
                "enabled": true,
                "secret_encryption": s.cfg.field_cipher.is_some(),
                "delivery": if s.connreq.cfg.is_some() { "connection_request" } else { "next_inform" },
            }),
        },
        "connection_request": match &s.connreq.cfg {
            None => json!({ "enabled": false }),
            Some(c) => json!({
                "enabled": true,
                "require_peer_match": c.require_peer_match,
                "allow_cidrs": c.allow.len(),
                "deny_cidrs": c.deny.len(),
            }),
        },
    }))
}

/// Autentikasi + otorisasi peran. Token admin (`ACS_INTERNAL_TOKEN`) = admin; selain itu token sesi akun.
async fn require_token(State(s): State<Shared>, mut req: Request, next: Next) -> Response {
    let bearer = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::to_string);
    let Some(bearer) = bearer else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let principal = if constant_time_eq(bearer.as_bytes(), s.cfg.internal_token.as_bytes()) {
        Principal {
            username: "token".into(),
            role: Role::Admin,
            user_id: None,
        }
    } else if s.cfg.auto_schema {
        match crate::auth::principal_for(&s.pool, dialect(&s), &bearer).await {
            Ok(Some(p)) => p,
            Ok(None) => return StatusCode::UNAUTHORIZED.into_response(),
            Err(e) => {
                tracing::error!(error = ?e, "sesi web tidak bisa diperiksa");
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
        }
    } else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let path = req
        .uri()
        .path()
        .strip_prefix("/api/v1")
        .unwrap_or(req.uri().path());
    if principal.role < required_role(req.method(), path) {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "peran akun tidak diizinkan untuk aksi ini" })),
        )
            .into_response();
    }
    req.extensions_mut().insert(principal);
    req.extensions_mut().insert(BearerToken(bearer));
    next.run(req).await
}

#[derive(Clone)]
struct BearerToken(String);

/// Peran minimum untuk metode + path (relatif terhadap `/api/v1`).
fn required_role(method: &axum::http::Method, path: &str) -> Role {
    if path.starts_with("/users")
        || path.starts_with("/sync")
        || path.starts_with("/system/update")
        || path.starts_with("/tunnel")
        || path == "/bot"
        || path == "/settings/nbi/allow"
        || path.starts_with("/bot/")
    {
        return Role::Admin; // data mentah, akun, dan pembaruan hanya admin
    }
    let removes_device = *method == axum::http::Method::DELETE && path.starts_with("/devices/");
    if removes_device || path == "/devices/delete" {
        return Role::Admin;
    }
    let write = !matches!(
        *method,
        axum::http::Method::GET | axum::http::Method::HEAD | axum::http::Method::OPTIONS
    );
    // Aturan, preset, dan pengaturan berlaku ke banyak modem: hanya admin yang mengubah.
    if write
        && (path.starts_with("/automation")
            || path.starts_with("/settings")
            || path.starts_with("/firmware")
            || path.starts_with("/import")
            || path.starts_with("/bulk")
            || path.ends_with("/factory-reset")
            || path.ends_with("/wans")
            || path.ends_with("/wans/delete"))
    {
        return Role::Admin;
    }
    if path.starts_with("/auth/") {
        return Role::Viewer;
    }
    match *method {
        axum::http::Method::GET | axum::http::Method::HEAD | axum::http::Method::OPTIONS => {
            Role::Viewer
        }
        _ => Role::Operator,
    }
}

pub(crate) fn client_ip(req_ext: &axum::http::Extensions) -> String {
    req_ext
        .get::<axum::extract::ConnectInfo<std::net::SocketAddr>>()
        .map(|c| c.0.ip().to_string())
        .unwrap_or_else(|| "-".into())
}

fn accounts_unavailable(s: &Shared) -> Option<Response> {
    (!s.cfg.auto_schema).then(|| {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "error": "akun web hanya tersedia di mode mandiri (ACS_AUTO_SCHEMA=1)" })),
        )
            .into_response()
    })
}

fn auth_error(e: crate::auth::AuthError) -> Response {
    use crate::auth::AuthError as E;
    match e {
        E::Invalid => (StatusCode::UNAUTHORIZED, Json(json!({ "error": "nama pengguna atau kata sandi salah" }))).into_response(),
        E::Locked(secs) => (
            StatusCode::TOO_MANY_REQUESTS,
            [(header::RETRY_AFTER, secs.to_string())],
            Json(json!({ "error": format!("terlalu banyak percobaan gagal; coba lagi dalam {} menit", secs.div_ceil(60)) })),
        )
            .into_response(),
        E::Bad(m) => (StatusCode::BAD_REQUEST, Json(json!({ "error": m }))).into_response(),
        E::Conflict(m) => (StatusCode::CONFLICT, Json(json!({ "error": m }))).into_response(),
        E::NotFound => StatusCode::NOT_FOUND.into_response(),
        E::Db(m) => {
            tracing::error!(error = %m, "kesalahan database (akun)");
            (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": "kesalahan database" }))).into_response()
        }
    }
}

#[derive(serde::Deserialize)]
struct LoginBody {
    username: String,
    password: String,
}

/// Lewat Cloudflare Tunnel semua koneksi datang dari loopback; pakai IP asli agar satu penebak
/// sandi tidak mengunci semua orang. Header hanya dipercaya dari loopback.
pub(crate) fn forwarded_ip(peer: String, h: &HeaderMap) -> String {
    let loopback = peer
        .parse::<std::net::IpAddr>()
        .is_ok_and(|ip| ip.is_loopback());
    h.get("cf-connecting-ip")
        .and_then(|v| v.to_str().ok())
        .filter(|v| loopback && v.parse::<std::net::IpAddr>().is_ok())
        .map(str::to_string)
        .unwrap_or(peer)
}

async fn auth_login(State(s): State<Shared>, req: Request) -> Response {
    if let Some(r) = accounts_unavailable(&s) {
        return r;
    }
    let ip = forwarded_ip(client_ip(req.extensions()), req.headers());
    let body = match axum::body::to_bytes(req.into_body(), 4096).await {
        Ok(b) => b,
        Err(_) => return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
    };
    let Ok(b) = serde_json::from_slice::<LoginBody>(&body) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "username dan password wajib" })),
        )
            .into_response();
    };
    match crate::auth::login(&s.pool, dialect(&s), b.username.trim(), &b.password, &ip).await {
        Ok(sess) => Json(json!({
            "token": sess.token, "username": sess.username, "role": sess.role.as_str(), "expires_in": sess.expires_in,
        }))
        .into_response(),
        Err(e) => auth_error(e),
    }
}

async fn auth_me(State(s): State<Shared>, Extension(p): Extension<Principal>) -> Response {
    let default_password = match p.user_id {
        Some(id) => crate::auth::uses_default_password(&s.pool, dialect(&s), id).await,
        None => false,
    };
    Json(json!({ "username": p.username, "role": p.role.as_str(), "machine_token": p.user_id.is_none(), "default_password": default_password })).into_response()
}

async fn auth_logout(State(s): State<Shared>, Extension(t): Extension<BearerToken>) -> Response {
    if s.cfg.auto_schema {
        crate::auth::logout(&s.pool, dialect(&s), &t.0).await;
    }
    Json(json!({ "ok": true })).into_response()
}

#[derive(serde::Deserialize)]
struct PasswordBody {
    old_password: String,
    new_password: String,
}

async fn auth_password(
    State(s): State<Shared>,
    Extension(p): Extension<Principal>,
    Json(b): Json<PasswordBody>,
) -> Response {
    let Some(uid) = p.user_id else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "token admin tidak punya kata sandi" })),
        )
            .into_response();
    };
    match crate::auth::change_own_password(
        &s.pool,
        dialect(&s),
        uid,
        &b.old_password,
        &b.new_password,
    )
    .await
    {
        Ok(()) => {
            tracing::info!(user = %p.username, "kata sandi diganti sendiri");
            Json(json!({ "ok": true, "relogin": true })).into_response()
        }
        Err(crate::auth::AuthError::Invalid) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "kata sandi lama salah" })),
        )
            .into_response(),
        Err(e) => auth_error(e),
    }
}

async fn users_list(State(s): State<Shared>) -> Response {
    if let Some(r) = accounts_unavailable(&s) {
        return r;
    }
    match crate::auth::list_users(&s.pool, dialect(&s)).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => auth_error(e),
    }
}

#[derive(serde::Deserialize)]
struct NewUser {
    username: String,
    password: String,
    role: String,
}

async fn users_create(
    State(s): State<Shared>,
    Extension(p): Extension<Principal>,
    Json(b): Json<NewUser>,
) -> Response {
    if let Some(r) = accounts_unavailable(&s) {
        return r;
    }
    let Some(role) = Role::parse(&b.role) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "peran harus admin, operator, atau viewer" })),
        )
            .into_response();
    };
    match crate::auth::create_user(&s.pool, dialect(&s), b.username.trim(), &b.password, role).await
    {
        Ok(id) => {
            tracing::info!(by = %p.username, user = %b.username.trim(), role = role.as_str(), "akun dibuat");
            (
                StatusCode::CREATED,
                Json(json!({ "id": id, "username": b.username.trim(), "role": role.as_str() })),
            )
                .into_response()
        }
        Err(e) => auth_error(e),
    }
}

#[derive(serde::Deserialize)]
struct UserChange {
    role: Option<String>,
    active: Option<bool>,
    password: Option<String>,
}

async fn users_update(
    State(s): State<Shared>,
    Extension(p): Extension<Principal>,
    Path(id): Path<i64>,
    Json(b): Json<UserChange>,
) -> Response {
    if let Some(r) = accounts_unavailable(&s) {
        return r;
    }
    if p.user_id == Some(id) && (b.role.is_some() || b.active.is_some()) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "tidak bisa mengubah peran/status akun sendiri" })),
        )
            .into_response();
    }
    let role = match b.role.as_deref() {
        None => None,
        Some(r) => match Role::parse(r) {
            Some(r) => Some(r),
            None => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "peran tidak dikenal" })),
                )
                    .into_response();
            }
        },
    };
    match crate::auth::update_user(
        &s.pool,
        dialect(&s),
        id,
        crate::auth::UserPatch {
            role,
            active: b.active,
            password: b.password,
        },
    )
    .await
    {
        Ok(()) => {
            tracing::info!(by = %p.username, user_id = id, "akun diubah (sesi akun dicabut)");
            Json(json!({ "ok": true })).into_response()
        }
        Err(e) => auth_error(e),
    }
}

async fn users_delete(
    State(s): State<Shared>,
    Extension(p): Extension<Principal>,
    Path(id): Path<i64>,
) -> Response {
    if let Some(r) = accounts_unavailable(&s) {
        return r;
    }
    if p.user_id == Some(id) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "tidak bisa menghapus akun sendiri" })),
        )
            .into_response();
    }
    match crate::auth::delete_user(&s.pool, dialect(&s), id).await {
        Ok(()) => {
            tracing::info!(by = %p.username, user_id = id, "akun dihapus");
            Json(json!({ "ok": true })).into_response()
        }
        Err(e) => auth_error(e),
    }
}

async fn count(State(s): State<Shared>, req: Request, next: Next) -> Response {
    let path = req.uri().path();
    let route = match path {
        "/healthz" => "healthz",
        "/readyz" => "readyz",
        "/metrics" => "metrics",
        p if p.starts_with("/api/") => "api",
        _ => "",
    };
    let resp = next.run(req).await;
    s.metrics.record(route, resp.status().as_u16());
    resp
}

/// `Authorization: Bearer <token>`, dibandingkan waktu-konstan.
fn token_ok(headers: &HeaderMap, expected: &str) -> bool {
    let Some(got) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
    else {
        return false;
    };
    constant_time_eq(got.as_bytes(), expected.as_bytes())
}

pub(crate) fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn task_error(e: TaskError) -> Response {
    let code = match &e {
        TaskError::Invalid(_) => StatusCode::BAD_REQUEST,
        TaskError::NoKey => StatusCode::UNPROCESSABLE_ENTITY,
        TaskError::NotFound => StatusCode::NOT_FOUND,
        TaskError::Conflict(_) => StatusCode::CONFLICT,
        TaskError::Full(_) => StatusCode::TOO_MANY_REQUESTS,
        TaskError::Db(err) => {
            tracing::error!(error = %err, "galat database pada API tugas");
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({ "error": "database" })),
            )
                .into_response();
        }
    };
    (code, Json(json!({ "error": e.to_string() }))).into_response()
}

fn queue(s: &Shared) -> Result<&Arc<TaskQueue>, Response> {
    s.tasks.as_ref().ok_or_else(|| {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "error": "antrean tugas tidak aktif" })),
        )
            .into_response()
    })
}

async fn create_task(
    State(s): State<Shared>,
    Extension(who): Extension<Principal>,
    Json(t): Json<NewTask>,
) -> Response {
    let destructive = matches!(
        t.request,
        AcsRequest::FactoryReset | AcsRequest::Download(_) | AcsRequest::Upload { .. }
    );
    if destructive && who.role < Role::Admin {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "factory reset dan transfer berkas hanya untuk admin" })),
        )
            .into_response();
    }
    let q = match queue(&s) {
        Ok(q) => q,
        Err(r) => return r,
    };
    match q.create(t).await {
        Ok((v, true)) => (StatusCode::CREATED, Json(v)).into_response(),
        Ok((v, false)) => (StatusCode::OK, Json(v)).into_response(),
        Err(e) => task_error(e),
    }
}

#[derive(serde::Deserialize)]
struct ListQuery {
    device_key: Option<String>,
    status: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
}

async fn list_tasks(State(s): State<Shared>, Query(lq): Query<ListQuery>) -> Response {
    let q = match queue(&s) {
        Ok(q) => q,
        Err(r) => return r,
    };
    match q
        .list(
            lq.device_key.as_deref(),
            lq.status.as_deref(),
            lq.limit.unwrap_or(50),
            lq.offset.unwrap_or(0),
        )
        .await
    {
        Ok((v, total)) => {
            // Untuk satu modem: hasil pemanggilan terakhir, agar web bisa menjelaskan kenapa menunggu.
            let wake = lq.device_key.as_deref().and_then(|k| q.wakes.get(k));
            Json(json!({ "tasks": v, "total": total, "wake": wake })).into_response()
        }
        Err(e) => task_error(e),
    }
}

async fn get_task(State(s): State<Shared>, Path(id): Path<i64>) -> Response {
    let q = match queue(&s) {
        Ok(q) => q,
        Err(r) => return r,
    };
    match q.get(id).await {
        Ok(Some(v)) => Json(v).into_response(),
        Ok(None) => task_error(TaskError::NotFound),
        Err(e) => task_error(e),
    }
}

#[derive(serde::Deserialize, Default)]
struct CancelBody {
    by: Option<String>,
}

#[derive(serde::Deserialize, Default)]
struct FaultQuery {
    device_key: Option<String>,
    code: Option<i64>,
    page: Option<i64>,
    per_page: Option<i64>,
}

async fn list_faults(State(s): State<Shared>, Query(q): Query<FaultQuery>) -> Response {
    let per = q.per_page.unwrap_or(50).clamp(1, 200);
    let page = q.page.unwrap_or(1).max(1);
    match crate::devices::faults(
        &s.pool,
        dialect(&s),
        q.device_key.as_deref().map(|k| clip(k, 200)).as_deref(),
        q.code,
        per,
        (page - 1) * per,
    )
    .await
    {
        Ok(v) => Json(v).into_response(),
        Err(e) => db_fail(e),
    }
}

async fn clear_device_tasks(
    State(s): State<Shared>,
    Path(key): Path<String>,
    body: Option<Json<CancelBody>>,
) -> Response {
    let q = match queue(&s) {
        Ok(q) => q,
        Err(r) => return r,
    };
    let by = body.map(|b| b.0).unwrap_or_default().by;
    match q.cancel_device_queued(&key, by.as_deref()).await {
        Ok(n) => Json(json!({ "device_key": key, "cancelled": n })).into_response(),
        Err(e) => task_error(e),
    }
}

async fn cancel_task(
    State(s): State<Shared>,
    Path(id): Path<i64>,
    body: Option<Json<CancelBody>>,
) -> Response {
    let q = match queue(&s) {
        Ok(q) => q,
        Err(r) => return r,
    };
    let by = body.map(|b| b.0).unwrap_or_default().by;
    match q.cancel(id, by.as_deref()).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => task_error(e),
    }
}

/// Profil vendor bawaan (Phase 3). Isi path tidak rahasia; tetap di balik token.
async fn list_profiles() -> Response {
    match crate::profiles::builtin() {
        Ok(set) => Json(json!({
            "profiles": set.all().map(|p| crate::profiles::summary(set, p)).collect::<Vec<_>>()
        }))
        .into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

async fn get_profile(Path(key): Path<String>) -> Response {
    let Ok(set) = crate::profiles::builtin() else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    match set.get(&key) {
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "profil tidak ditemukan" })),
        )
            .into_response(),
        Some(p) => {
            let mut v = crate::profiles::summary(set, p);
            v["params"] = json!(set.params(&p.key));
            Json(v).into_response()
        }
    }
}

// ------------------------------------------------------------------ pendaftaran (Phase 13)

/// Modem yang login CWMP-nya ditolak (tanpa kata sandi), sejak layanan terakhir dijalankan.
async fn list_rejected(State(s): State<Shared>) -> Response {
    let Some(c) = &s.cwmp else {
        return Json(json!({ "expected_user": null, "rejected": [] })).into_response();
    };
    Json(json!({
        "expected_user": c.credentials().map(|x| x.0),
        "rejected": c.rejected.list(),
    }))
    .into_response()
}

async fn list_enrolment(State(s): State<Shared>) -> Response {
    let Some(c) = &s.cwmp else {
        return Json(json!({ "policy": "disabled", "pending": [] })).into_response();
    };
    Json(json!({
        "policy": c.cfg.enrolment.as_str(),
        "pending": c.pending.list(),
    }))
    .into_response()
}

#[derive(serde::Deserialize, Default)]
struct ApproveBody {
    /// Setujui entri daftar tunggu…
    device_key: Option<String>,
    /// …atau daftarkan lebih dulu dengan identitas lengkap (sebelum modem pertama kali Inform).
    oui: Option<String>,
    product_class: Option<String>,
    serial_number: Option<String>,
    manufacturer: Option<String>,
    by: Option<String>,
}

fn valid_ident(v: &str, max: usize) -> bool {
    !v.is_empty()
        && v.len() <= max
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.:/ ".contains(c))
}

async fn approve_enrolment(State(s): State<Shared>, Json(b): Json<ApproveBody>) -> Response {
    use crate::cwmp::model::DeviceId;
    let bad = |m: &str| (StatusCode::BAD_REQUEST, Json(json!({ "error": m }))).into_response();
    let pending = s.cwmp.as_ref().map(|c| &c.pending);
    let id = match (&b.device_key, &b.oui, &b.serial_number) {
        (Some(k), _, _) => match pending.and_then(|p| p.get(k)) {
            Some(p) => DeviceId {
                manufacturer: p.manufacturer,
                oui: p.oui,
                product_class: p.product_class,
                serial_number: p.serial_number,
            },
            None => {
                return (
                    StatusCode::NOT_FOUND,
                    Json(json!({ "error": "perangkat tidak ada di daftar tunggu" })),
                )
                    .into_response();
            }
        },
        (None, Some(oui), Some(sn)) => {
            let pc = b.product_class.clone().unwrap_or_default();
            if !valid_ident(oui, 16)
                || !valid_ident(sn, 64)
                || (!pc.is_empty() && !valid_ident(&pc, 64))
            {
                return bad("OUI/ProductClass/Serial tidak valid");
            }
            DeviceId {
                manufacturer: b
                    .manufacturer
                    .clone()
                    .unwrap_or_default()
                    .chars()
                    .take(128)
                    .collect(),
                oui: oui.clone(),
                product_class: pc,
                serial_number: sn.clone(),
            }
        }
        _ => return bad("isi device_key, atau oui + serial_number"),
    };
    let d = crate::persist::Dialect::from_url(&s.cfg.database_url);
    match crate::persist::approve_device(&s.pool, d, &id, b.by.as_deref()).await {
        Ok(created) => {
            if let Some(p) = pending {
                p.remove(&id.key());
            }
            tracing::info!(device = %id.key(), by = ?b.by, created = created.is_some(), "perangkat disetujui");
            Json(json!({ "device_key": id.key(), "device_id": created, "created": created.is_some() })).into_response()
        }
        Err(e) => {
            tracing::error!(error = %e, "gagal menyetujui perangkat");
            StatusCode::SERVICE_UNAVAILABLE.into_response()
        }
    }
}

async fn dismiss_enrolment(State(s): State<Shared>, Json(b): Json<ApproveBody>) -> Response {
    let removed = match (&s.cwmp, &b.device_key) {
        (Some(c), Some(k)) => c.pending.remove(k).is_some(),
        _ => false,
    };
    Json(json!({ "removed": removed })).into_response()
}

// ------------------------------------------------------------------ Connection Request (Phase 13)

#[derive(serde::Deserialize, Default)]
struct CrBody {
    by: Option<String>,
    /// Kredensial khusus perangkat (dicoba sebelum kredensial global), maks 4.
    #[serde(default)]
    credentials: Vec<CrCred>,
}

#[derive(serde::Deserialize)]
struct CrCred {
    username: String,
    password: String,
}

fn cred_ok(c: &CrCred) -> bool {
    c.username.len() <= 128
        && c.password.len() <= 128
        && !format!("{}{}", c.username, c.password)
            .chars()
            .any(|ch| ch.is_control() || ch == '"' || ch == '\\')
}

async fn connection_request(
    State(s): State<Shared>,
    Path(id): Path<i64>,
    body: Option<Json<CrBody>>,
) -> Response {
    use sqlx::{AssertSqlSafe, Row};
    let d = crate::persist::Dialect::from_url(&s.cfg.database_url);
    let row = sqlx::query(AssertSqlSafe(
        d.sql("SELECT conn_req_url, last_ip FROM acs_devices WHERE id = $1"),
    ))
    .bind(id)
    .fetch_optional(&s.pool)
    .await;
    let row = match row {
        Ok(Some(r)) => r,
        Ok(None) => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "error": "perangkat tidak ditemukan" })),
            )
                .into_response();
        }
        Err(e) => {
            tracing::error!(error = %e, "gagal membaca perangkat");
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        }
    };
    let url: Option<String> = row.try_get(0).ok().flatten();
    let last_ip: Option<String> = row.try_get(1).ok().flatten();
    let (by, extra): (String, Vec<(String, String)>) = match body {
        Some(Json(b)) => (
            b.by.unwrap_or_default(),
            b.credentials
                .into_iter()
                .filter(cred_ok)
                .take(4)
                .map(|c| (c.username, c.password))
                .collect(),
        ),
        None => (String::new(), Vec::new()),
    };
    let out = s
        .connreq
        .send_with(id, url.as_deref(), last_ip.as_deref(), &extra)
        .await;
    if !matches!(out.status, "throttled" | "not_configured") {
        let detail = format!(
            "{}{}",
            out.status,
            if by.is_empty() {
                String::new()
            } else {
                format!(" oleh {by}")
            }
        );
        if let Err(e) =
            crate::persist::record_event(&s.pool, d, id, "CONNECTION REQUEST", &detail).await
        {
            tracing::warn!(error = %e, "gagal mencatat event connection request");
        }
    }
    tracing::info!(device_id = id, status = out.status, http = ?out.http_status, "connection request");
    Json(out).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_time_compare() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"abcd"));
    }

    #[test]
    fn bearer_parsing() {
        let mut h = HeaderMap::new();
        assert!(!token_ok(&h, "t"));
        h.insert(header::AUTHORIZATION, "Basic t".parse().unwrap());
        assert!(!token_ok(&h, "t"));
        h.insert(header::AUTHORIZATION, "Bearer t".parse().unwrap());
        assert!(token_ok(&h, "t"));
    }
}
