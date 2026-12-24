//! Mode mandiri: DB dibuat sendiri, API data perangkat, halaman admin, dan pembaruan lewat skrip.
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use salfanet_acs::app::{AppState, router};
use salfanet_acs::config::Config;
use salfanet_acs::metrics::Metrics;
use salfanet_acs::persist::Dialect;
use salfanet_acs::{db, schema};
use tower::ServiceExt;

const TOKEN: &str = "test-token-0123456789abcdef";

async fn standalone(script: Option<String>) -> (tempfile::TempDir, Arc<AppState>) {
    let dir = tempfile::tempdir().unwrap();
    let url = format!("sqlite:///{}/data/acs.db", dir.path().display());
    std::fs::create_dir_all(dir.path().join("data")).unwrap();
    let cfg = Config::from_lookup(|k| match k {
        "ACS_INTERNAL_TOKEN" => Some(TOKEN.into()),
        "DATABASE_URL" => Some(url.clone()),
        "ACS_AUTO_SCHEMA" => Some("1".into()),
        "ACS_UPDATE_SCRIPT" => script.clone(),
        _ => None,
    })
    .unwrap();
    assert!(cfg.auto_schema);
    let pool = db::connect(&cfg).await.unwrap();
    schema::ensure(&pool, Dialect::Sqlite).await.unwrap();
    let s = Arc::new(AppState {
        cfg,
        pool,
        metrics: Metrics::default(),
        cwmp: None,
        sink: None,
        tasks: None,
        connreq: Arc::new(salfanet_acs::connreq::ConnReq::new(None)),
    });
    (dir, s)
}

async fn call(s: &Arc<AppState>, req: Request<Body>) -> (StatusCode, String) {
    let resp = router(s.clone()).oneshot(req).await.unwrap();
    let status = resp.status();
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&body).into_owned())
}

fn get(uri: &str, auth: bool) -> Request<Body> {
    let mut b = Request::get(uri);
    if auth {
        b = b.header(header::AUTHORIZATION, format!("Bearer {TOKEN}"));
    }
    b.body(Body::empty()).unwrap()
}

async fn seed(s: &Arc<AppState>) {
    sqlx::query("INSERT INTO acs_devices (device_key, oui, product_class, serial_number, manufacturer, model_name, last_ip, inform_count, first_seen_at, last_inform_at) VALUES ('AABBCC-F670L-ZTEG0001', 'AABBCC', 'F670L', 'ZTEG0001', 'ZTE', 'F670L', '10.0.0.5', 3, strftime('%Y-%m-%d %H:%M:%S','now'), strftime('%Y-%m-%d %H:%M:%S','now'))")
        .execute(&s.pool).await.unwrap();
    sqlx::query("INSERT INTO acs_devices (device_key, oui, product_class, serial_number, manufacturer, inform_count, first_seen_at, last_inform_at) VALUES ('DDEEFF-X-OLD1', 'DDEEFF', 'X', 'OLD1', 'Lain', 1, '2020-01-01 00:00:00', '2020-01-01 00:00:00')")
        .execute(&s.pool).await.unwrap();
    for (path, val, secret) in [
        ("InternetGatewayDevice.DeviceInfo.UpTime", "99", 0),
        (
            "InternetGatewayDevice.LANDevice.1.WLANConfiguration.1.KeyPassphrase",
            "rahasia-wifi",
            1,
        ),
    ] {
        sqlx::query("INSERT INTO acs_parameters (device_id, path, value, xsd_type, writable, secret, updated_at) VALUES (1, ?1, ?2, 'xsd:string', 0, ?3, strftime('%Y-%m-%d %H:%M:%S','now'))")
            .bind(path).bind(val).bind(secret as i64)
            .execute(&s.pool).await.unwrap();
    }
}

#[tokio::test]
async fn creates_own_database_and_schema_idempotently() {
    let (dir, s) = standalone(None).await;
    assert!(dir.path().join("data/acs.db").exists());
    schema::ensure(&s.pool, Dialect::Sqlite).await.unwrap(); // kedua kali: tidak error, tidak menimpa
    let (st, body) = call(&s, get("/readyz", false)).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let (_, status) = call(&s, get("/api/v1/status", true)).await;
    assert!(status.contains("\"schema\":\"ok\""), "{status}");
}

#[tokio::test]
async fn device_api_filters_and_hides_secrets() {
    let (_d, s) = standalone(None).await;
    seed(&s).await;
    assert_eq!(
        call(&s, get("/api/v1/devices", false)).await.0,
        StatusCode::UNAUTHORIZED
    );

    let (st, body) = call(&s, get("/api/v1/devices", true)).await;
    assert_eq!(st, StatusCode::OK);
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["total"], 2);
    let online = |d: &serde_json::Value| d["online"].as_bool().unwrap();
    let devs = v["devices"].as_array().unwrap();
    assert!(online(&devs[0]) && !online(&devs[1]));

    let (_, b) = call(&s, get("/api/v1/devices?online=true", true)).await;
    let v: serde_json::Value = serde_json::from_str(&b).unwrap();
    assert_eq!(v["total"], 1);
    let (_, b) = call(&s, get("/api/v1/devices?q=zteg", true)).await;
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&b).unwrap()["total"],
        1
    );
    let (_, b) = call(&s, get("/api/v1/devices?q=%25", true)).await; // % tidak jadi wildcard
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&b).unwrap()["total"],
        0
    );

    let (st, b) = call(&s, get("/api/v1/devices/AABBCC-F670L-ZTEG0001", true)).await;
    assert_eq!(st, StatusCode::OK);
    assert!(b.contains("DeviceInfo.UpTime"), "{b}");
    // Nilai rahasia tidak pernah keluar; parameternya hanya disebut namanya di `secret_paths`.
    assert!(!b.contains("rahasia-wifi"), "{b}");
    let v: serde_json::Value = serde_json::from_str(&b).unwrap();
    assert!(
        !v["parameters"].to_string().contains("KeyPassphrase"),
        "{b}"
    );
    assert!(
        v["secret_paths"].to_string().contains("KeyPassphrase"),
        "{b}"
    );
    let (st, _) = call(&s, get("/api/v1/devices/tidak-ada", true)).await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let (_, b) = call(&s, get("/api/v1/overview", true)).await;
    let v: serde_json::Value = serde_json::from_str(&b).unwrap();
    assert_eq!(v["devices"]["total"], 2);
    assert_eq!(v["devices"]["online"], 1);
}

#[tokio::test]
async fn admin_page_is_public_but_has_no_data() {
    let (_d, s) = standalone(None).await;
    let (st, body) = call(&s, get("/", false)).await;
    assert_eq!(st, StatusCode::OK);
    assert!(body.contains("<title>Native ACS</title>"));
    assert!(!body.contains(TOKEN));
    // Semua berkas yang dirujuk hasil build harus benar-benar tertanam (nama tetap).
    let mut refs: Vec<String> = body
        .split('"')
        .filter(|p| p.starts_with("/assets/"))
        .map(str::to_string)
        .collect();
    assert_eq!(refs.len(), 2, "{body}");
    let (st, css) = call(&s, get("/assets/index.css", false)).await;
    assert_eq!(st, StatusCode::OK);
    refs.extend(
        css.split(['(', ')'])
            .filter(|p| p.starts_with("/assets/"))
            .map(str::to_string),
    );
    for path in refs {
        let (st, _) = call(&s, get(&path, false)).await;
        assert_eq!(st, StatusCode::OK, "{path}");
    }
    let (st, _) = call(&s, get("/assets/tidak-ada.js", false)).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn update_disabled_without_script() {
    let (_d, s) = standalone(None).await;
    let (st, b) = call(&s, get("/api/v1/system/update", true)).await;
    assert_eq!(st, StatusCode::OK);
    assert!(b.contains("\"enabled\":false"), "{b}");
    let req = Request::post("/api/v1/system/update")
        .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
        .body(Body::empty())
        .unwrap();
    assert_eq!(call(&s, req).await.0, StatusCode::CONFLICT);
}

#[cfg(unix)]
#[tokio::test]
async fn update_check_runs_configured_script_only() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("upd.sh");
    std::fs::write(
        &script,
        "#!/bin/sh\nif [ \"$1\" = \"--check\" ]; then echo '{\"current\":\"0.1.0\",\"latest\":\"0.2.0\",\"update_available\":true}'; exit 0; fi\nexit 1\n",
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (_d, s) = standalone(Some(script.display().to_string())).await;
    let (st, b) = call(&s, get("/api/v1/system/update", true)).await;
    assert_eq!(st, StatusCode::OK, "{b}");
    let v: serde_json::Value = serde_json::from_str(&b).unwrap();
    assert_eq!(v["enabled"], true);
    assert_eq!(v["latest"], "0.2.0");
    assert_eq!(v["update_available"], true);
}

#[tokio::test]
async fn state_and_bulk_parameter_lookup() {
    let (_d, s) = standalone(None).await;
    seed(&s).await;
    sqlx::query("INSERT INTO acs_device_state (device_id, domain, raw_path, raw_value, value, unit, encoding, valid, updated_at) VALUES (1, 'optical_rx', 'X.RxPower', '-2150', '-21.5', 'dBm', 'scaled', 1, strftime('%Y-%m-%d %H:%M:%S','now'))")
        .execute(&s.pool).await.unwrap();
    let (st, b) = call(&s, get("/api/v1/devices/AABBCC-F670L-ZTEG0001/state", true)).await;
    assert_eq!(st, StatusCode::OK, "{b}");
    assert!(
        b.contains("optical_rx") && b.contains("-21.5") && b.contains("\"valid\":true"),
        "{b}"
    );
    assert_eq!(
        call(&s, get("/api/v1/devices/tidak-ada/state", true))
            .await
            .0,
        StatusCode::NOT_FOUND
    );

    let uptime = "InternetGatewayDevice.DeviceInfo.UpTime";
    let secret = "InternetGatewayDevice.LANDevice.1.WLANConfiguration.1.KeyPassphrase";
    let (st, b) = call(
        &s,
        get(&format!("/api/v1/parameters?paths={uptime},{secret}"), true),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(b.contains("\"99\"") && !b.contains("rahasia-wifi"), "{b}");
    let (_, b) = call(
        &s,
        get(
            &format!("/api/v1/parameters?paths={uptime}&device_keys=DDEEFF-X-OLD1"),
            true,
        ),
    )
    .await;
    assert!(!b.contains("\"99\""), "{b}"); // perangkat lain tidak punya parameter itu
    assert_eq!(
        call(&s, get("/api/v1/parameters", true)).await.0,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn web_actions_create_and_cancel_tasks() {
    let (_d, base) = standalone(None).await;
    seed(&base).await;
    let queue = Arc::new(salfanet_acs::tasks::TaskQueue::new(
        base.pool.clone(),
        Dialect::Sqlite,
        None,
    ));
    let s = Arc::new(AppState {
        cfg: base.cfg.clone(),
        pool: base.pool.clone(),
        metrics: Metrics::default(),
        cwmp: None,
        sink: None,
        tasks: Some(queue),
        connreq: Arc::new(salfanet_acs::connreq::ConnReq::new(None)),
    });
    let post = |uri: &str, body: serde_json::Value| {
        Request::post(uri)
            .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    };
    let (st, b) = call(
        &s,
        post(
            "/api/v1/tasks",
            serde_json::json!({"device_key":"AABBCC-F670L-ZTEG0001","request":{"rpc":"SetParameterValues","params":[{"name":"InternetGatewayDevice.LANDevice.1.WLANConfiguration.1.SSID","value":"Baru","xsd_type":"string"}],"parameter_key":"web-1"},"created_by":"web","expires_in_secs":3600}),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{b}");
    let id = serde_json::from_str::<serde_json::Value>(&b).unwrap()["id"]
        .as_i64()
        .unwrap();
    let (_, l) = call(&s, get("/api/v1/tasks?limit=10", true)).await;
    assert!(
        l.contains("SetParameterValues") && l.contains("queued"),
        "{l}"
    );
    let (st, _) = call(
        &s,
        post(
            &format!("/api/v1/tasks/{id}/cancel"),
            serde_json::json!({"by":"web"}),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (_, l) = call(&s, get("/api/v1/tasks?limit=10", true)).await;
    assert!(l.contains("cancelled"), "{l}");
}

#[tokio::test]
async fn sync_export_import_roundtrip_keeps_ids() {
    let (_a, src) = standalone(None).await;
    seed(&src).await;
    sqlx::query("INSERT INTO acs_device_state (device_id, domain, raw_path, raw_value, value, unit, encoding, valid, updated_at) VALUES (1, 'optical_rx', 'X.Rx', '-2150', '-21.5', 'dBm', 'scaled', 1, strftime('%Y-%m-%d %H:%M:%S','now'))")
        .execute(&src.pool).await.unwrap();
    sqlx::query("INSERT INTO acs_device_events (device_id, code, command_key, at) VALUES (1, '1 BOOT', '', strftime('%Y-%m-%d %H:%M:%S','now'))")
        .execute(&src.pool).await.unwrap();
    sqlx::query("INSERT INTO acs_tasks (device_key, rpc, payload, payload_encrypted, status, priority, attempts, max_attempts, created_at) VALUES ('AABBCC-F670L-ZTEG0001', 'Reboot', '{}', 0, 'queued', 0, 0, 3, strftime('%Y-%m-%d %H:%M:%S','now'))")
        .execute(&src.pool).await.unwrap();

    let (_b, dst) = standalone(None).await;
    let post = |uri: String, body: serde_json::Value| {
        Request::post(uri)
            .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    };
    for t in salfanet_acs::sync::IMPORT_ORDER {
        let (st, b) = call(&src, get(&format!("/api/v1/sync/{t}?limit=100"), true)).await;
        assert_eq!(st, StatusCode::OK, "{t}: {b}");
        let v: serde_json::Value = serde_json::from_str(&b).unwrap();
        assert!(v["server_time"].as_str().unwrap().len() == 19);
        let rows = v["rows"].clone();
        for _ in 0..2 {
            // dua kali: upsert idempoten
            let (st, b) = call(
                &dst,
                post(
                    format!("/api/v1/sync/{t}"),
                    serde_json::json!({ "rows": rows }),
                ),
            )
            .await;
            assert_eq!(st, StatusCode::OK, "{t}: {b}");
        }
    }
    // id dipertahankan, data sama, tanpa duplikat
    let (_, a) = call(&dst, get("/api/v1/devices/AABBCC-F670L-ZTEG0001", true)).await;
    let av: serde_json::Value = serde_json::from_str(&a).unwrap();
    assert_eq!(av["id"], 1);
    assert!(a.contains("DeviceInfo.UpTime") && !a.contains("rahasia-wifi"));
    let (_, o) = call(&dst, get("/api/v1/overview", true)).await;
    assert!(
        o.contains("\"total\":2") && o.contains("\"queued\":1"),
        "{o}"
    );
    let (_, s) = call(
        &dst,
        get("/api/v1/devices/AABBCC-F670L-ZTEG0001/state", true),
    )
    .await;
    assert!(s.contains("-21.5"), "{s}");

    // since: hanya perubahan baru
    let (_, b) = call(
        &src,
        get("/api/v1/sync/devices?since=2999-01-01%2000:00:00", true),
    )
    .await;
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&b).unwrap()["count"],
        0
    );
    let (_, b) = call(
        &src,
        get("/api/v1/sync/devices?since=2021-01-01%2000:00:00", true),
    )
    .await;
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&b).unwrap()["count"],
        1
    );
    // after_id untuk tabel append-only
    let (_, b) = call(&src, get("/api/v1/sync/events?after_id=1", true)).await;
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&b).unwrap()["count"],
        0
    );
    // validasi
    assert_eq!(
        call(&src, get("/api/v1/sync/devices?since=bukan-waktu", true))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        call(&src, get("/api/v1/sync/users", true)).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(&src, get("/api/v1/sync/devices", false)).await.0,
        StatusCode::UNAUTHORIZED
    );
    let (st, _) = call(
        &dst,
        post(
            "/api/v1/sync/devices".into(),
            serde_json::json!({"rows":[{"id":9}]}),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST); // kolom wajib hilang
}

#[tokio::test]
async fn presence_faults_clear_queue_and_backup() {
    let (dir, base) = standalone(None).await;
    seed(&base).await;
    // perangkat ketiga: 5 jam lalu = stale
    sqlx::query("INSERT INTO acs_devices (device_key, oui, product_class, serial_number, manufacturer, inform_count, first_seen_at, last_inform_at) VALUES ('GG-Y-STALE1', 'GG', 'Y', 'STALE1', 'Lain', 1, strftime('%Y-%m-%d %H:%M:%S','now','-5 hours'), strftime('%Y-%m-%d %H:%M:%S','now','-5 hours'))")
        .execute(&base.pool).await.unwrap();
    let queue = Arc::new(salfanet_acs::tasks::TaskQueue::new(
        base.pool.clone(),
        Dialect::Sqlite,
        None,
    ));
    let s = Arc::new(AppState {
        cfg: base.cfg.clone(),
        pool: base.pool.clone(),
        metrics: Metrics::default(),
        cwmp: None,
        sink: None,
        tasks: Some(queue),
        connreq: Arc::new(salfanet_acs::connreq::ConnReq::new(None)),
    });
    // presence: 1 active, 1 stale, 1 offline
    let (_, o) = call(&s, get("/api/v1/overview", true)).await;
    let v: serde_json::Value = serde_json::from_str(&o).unwrap();
    assert_eq!(
        (
            v["devices"]["online"].as_i64(),
            v["devices"]["stale"].as_i64(),
            v["devices"]["offline"].as_i64()
        ),
        (Some(1), Some(1), Some(1)),
        "{o}"
    );
    for (p, key) in [
        ("active", "ZTEG0001"),
        ("stale", "STALE1"),
        ("offline", "OLD1"),
    ] {
        let (_, b) = call(&s, get(&format!("/api/v1/devices?presence={p}"), true)).await;
        let v: serde_json::Value = serde_json::from_str(&b).unwrap();
        assert_eq!(v["total"], 1, "{p}: {b}");
        assert!(
            v["devices"][0]["device_key"]
                .as_str()
                .unwrap()
                .contains(key),
            "{p}: {b}"
        );
        assert_eq!(v["devices"][0]["presence"], p);
    }
    // antrean: 3 tugas, bersihkan semua milik satu perangkat
    let post = |uri: &str, body: serde_json::Value| {
        Request::post(uri)
            .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    };
    for i in 0..3 {
        let (st, b) = call(&s, post("/api/v1/tasks", serde_json::json!({"device_key":"AABBCC-F670L-ZTEG0001","request":{"rpc":"Reboot","command_key":format!("k{i}")},"created_by":"t","expires_in_secs":3600}))).await;
        assert!(st == StatusCode::CREATED || st == StatusCode::OK, "{b}");
    }
    sqlx::query("UPDATE acs_tasks SET status='failed', fault_code=9002, fault_string='Internal error', finished_at=strftime('%Y-%m-%d %H:%M:%S','now') WHERE id = (SELECT MIN(id) FROM acs_tasks)")
        .execute(&s.pool).await.unwrap();
    let (st, b) = call(
        &s,
        post(
            "/api/v1/devices/AABBCC-F670L-ZTEG0001/tasks/clear",
            serde_json::json!({"by":"web"}),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{b}");
    assert!(b.contains("\"cancelled\":2"), "{b}"); // yang failed tidak ikut
    // faults
    let (_, b) = call(&s, get("/api/v1/faults", true)).await;
    let v: serde_json::Value = serde_json::from_str(&b).unwrap();
    assert_eq!(v["total"], 1, "{b}");
    assert_eq!(v["faults"][0]["fault_code"], 9002);
    assert_eq!(
        call(&s, get("/api/v1/faults?code=9005", true)).await.0,
        StatusCode::OK
    );
    let (_, b) = call(&s, get("/api/v1/faults?code=9005", true)).await;
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&b).unwrap()["total"],
        0
    );
    assert_eq!(
        call(&s, get("/api/v1/faults", false)).await.0,
        StatusCode::UNAUTHORIZED
    );
    // cadangan DB: berkas valid, hanya KEEP terbaru
    let bdir = dir.path().join("backups");
    let f = salfanet_acs::backup::run(&s.pool, Dialect::Sqlite, &bdir, 5)
        .await
        .unwrap()
        .unwrap();
    assert!(f.exists() && std::fs::metadata(&f).unwrap().len() > 0);
    let copy = sqlx::sqlite::SqlitePoolOptions::new()
        .connect(&format!("sqlite://{}?mode=ro", f.display()))
        .await
        .unwrap();
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM acs_devices")
        .fetch_one(&copy)
        .await
        .unwrap();
    assert_eq!(n, 3);
}

fn req(
    method: &str,
    uri: &str,
    bearer: Option<&str>,
    body: Option<serde_json::Value>,
) -> Request<Body> {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(t) = bearer {
        b = b.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    match body {
        Some(v) => b
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(v.to_string()))
            .unwrap(),
        None => b.body(Body::empty()).unwrap(),
    }
}

async fn time_text(s: &Arc<AppState>, secs: i64) -> String {
    let sql = if s.cfg.database_url.starts_with("postgres") {
        format!(
            "SELECT TO_CHAR((NOW() AT TIME ZONE 'UTC') + INTERVAL '{secs} seconds', 'YYYY-MM-DD HH24:MI:SS')"
        )
    } else {
        format!("SELECT strftime('%Y-%m-%d %H:%M:%S', 'now', '+{secs} seconds')")
    };
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(&s.pool)
        .await
        .unwrap()
}

async fn set_expiry(s: &Arc<AppState>, at: &str) {
    let sql = format!("UPDATE acs_sessions SET expires_at = '{at}'");
    sqlx::query(sqlx::AssertSqlSafe(sql))
        .execute(&s.pool)
        .await
        .unwrap();
}

async fn status_of(s: &Arc<AppState>, token: &str) -> StatusCode {
    let req = Request::builder()
        .uri("/api/v1/auth/me")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    router(s.clone()).oneshot(req).await.unwrap().status()
}

async fn login_as(s: &Arc<AppState>, user: &str, pw: &str) -> (StatusCode, serde_json::Value) {
    let (st, b) = call(
        s,
        req(
            "POST",
            "/api/v1/auth/login",
            None,
            Some(serde_json::json!({"username": user, "password": pw})),
        ),
    )
    .await;
    (st, serde_json::from_str(&b).unwrap_or_default())
}

#[tokio::test]
async fn accounts_roles_lockout_and_session_revocation() {
    let (_d, s) = standalone(None).await;
    seed(&s).await;
    let pw_owned = ["kata", "sandi", "aman", "1"].join("-");
    let pw = pw_owned.as_str();
    let newpw = ["baru", "baru", "baru", "1"].join("-");
    let wrongpw = ["salah", "salah", "1"].join("-");
    // belum ada akun
    assert_eq!(
        login_as(&s, "acc-operator", pw).await.0,
        StatusCode::UNAUTHORIZED
    );
    // hanya admin yang membuat akun; validasi
    let mk = |u: &str, p: &str, r: &str| {
        req(
            "POST",
            "/api/v1/users",
            Some(TOKEN),
            Some(serde_json::json!({"username": u, "password": p, "role": r})),
        )
    };
    assert_eq!(
        call(&s, mk("acc-operator", "pendek", "operator")).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        call(&s, mk("acc-operator", pw, "root")).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        call(&s, mk("acc-operator", pw, "operator")).await.0,
        StatusCode::CREATED
    );
    assert_eq!(
        call(&s, mk("acc-operator", pw, "operator")).await.0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        call(&s, mk("acc-viewer", pw, "viewer")).await.0,
        StatusCode::CREATED
    );
    assert_eq!(
        call(&s, mk("acc-admin2", pw, "admin")).await.0,
        StatusCode::CREATED
    );
    assert_eq!(
        call(
            &s,
            req("POST", "/api/v1/users", None, Some(serde_json::json!({})))
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );

    // token sesi + peran
    let (st, op) = login_as(&s, "acc-operator", pw).await;
    // sesi yang dipakai diperpanjang; yang sudah lewat tetap ditolak
    let fresh = op["token"].as_str().unwrap().to_string();
    let (now, soon) = (time_text(&s, 0).await, time_text(&s, 7200).await);
    set_expiry(&s, &soon).await;
    assert_eq!(status_of(&s, &fresh).await, StatusCode::OK);
    let left: String = sqlx::query_scalar("SELECT CAST(MAX(expires_at) AS TEXT) FROM acs_sessions")
        .fetch_one(&s.pool)
        .await
        .unwrap();
    assert!(
        left[..19] > soon[..19],
        "{left} harus lebih lama dari {soon}"
    );
    let keep = left[..19].to_string();
    set_expiry(&s, &now).await;
    assert_eq!(status_of(&s, &fresh).await, StatusCode::UNAUTHORIZED);
    set_expiry(&s, &keep).await;
    assert_eq!(st, StatusCode::OK);
    let optok = op["token"].as_str().unwrap().to_string();
    assert_eq!(op["role"], "operator");
    let (_, vw) = login_as(&s, "acc-viewer", pw).await;
    let vwtok = vw["token"].as_str().unwrap().to_string();
    let (_, ad) = login_as(&s, "acc-admin2", pw).await;
    let adtok = ad["token"].as_str().unwrap().to_string();

    let (_, me) = call(&s, req("GET", "/api/v1/auth/me", Some(&optok), None)).await;
    assert!(
        me.contains("\"operator\"") && me.contains("\"machine_token\":false"),
        "{me}"
    );
    let (_, me) = call(&s, req("GET", "/api/v1/auth/me", Some(TOKEN), None)).await;
    assert!(
        me.contains("\"admin\"") && me.contains("\"machine_token\":true"),
        "{me}"
    );

    // viewer: hanya baca
    assert_eq!(
        call(&s, req("GET", "/api/v1/devices", Some(&vwtok), None))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        call(&s, req("GET", "/api/v1/faults", Some(&vwtok), None))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        call(
            &s,
            req(
                "POST",
                "/api/v1/tasks",
                Some(&vwtok),
                Some(serde_json::json!({}))
            )
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(
            &s,
            req("POST", "/api/v1/devices/X/tasks/clear", Some(&vwtok), None)
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    // operator: aksi operasional boleh (di sini 503 karena antrean tidak aktif, bukan 403), data mentah/akun/pembaruan tidak
    let (st, _) = call(
        &s,
        req(
            "POST",
            "/api/v1/tasks",
            Some(&optok),
            Some(serde_json::json!({})),
        ),
    )
    .await;
    assert_ne!(st, StatusCode::FORBIDDEN);
    for (m, u) in [
        ("GET", "/api/v1/users"),
        ("GET", "/api/v1/sync/devices"),
        ("GET", "/api/v1/system/update"),
        ("POST", "/api/v1/system/update"),
    ] {
        assert_eq!(
            call(&s, req(m, u, Some(&optok), None)).await.0,
            StatusCode::FORBIDDEN,
            "{m} {u}"
        );
    }
    // admin akun: boleh
    assert_eq!(
        call(&s, req("GET", "/api/v1/users", Some(&adtok), None))
            .await
            .0,
        StatusCode::OK
    );
    let (_, ul) = call(&s, req("GET", "/api/v1/users", Some(TOKEN), None)).await;
    assert!(
        ul.contains("acc-operator") && !ul.contains("argon2") && !ul.contains("password"),
        "{ul}"
    );
    // token acak tidak diterima
    assert_eq!(
        call(&s, req("GET", "/api/v1/devices", Some("bukan-token"), None))
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );

    // mengubah peran mencabut sesi akun itu
    let uid = serde_json::from_str::<serde_json::Value>(&ul).unwrap()["users"]
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["username"] == "acc-operator")
        .unwrap()["id"]
        .as_i64()
        .unwrap();
    let (st, _) = call(
        &s,
        req(
            "PATCH",
            &format!("/api/v1/users/{uid}"),
            Some(&adtok),
            Some(serde_json::json!({"role":"viewer"})),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        call(&s, req("GET", "/api/v1/devices", Some(&optok), None))
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(login_as(&s, "acc-operator", pw).await.1["role"], "viewer");
    // admin tidak bisa mengubah/menghapus akun sendiri
    let me_id = serde_json::from_str::<serde_json::Value>(&ul).unwrap()["users"]
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["username"] == "acc-admin2")
        .unwrap()["id"]
        .as_i64()
        .unwrap();
    assert_eq!(
        call(
            &s,
            req(
                "PATCH",
                &format!("/api/v1/users/{me_id}"),
                Some(&adtok),
                Some(serde_json::json!({"role":"viewer"}))
            )
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        call(
            &s,
            req(
                "DELETE",
                &format!("/api/v1/users/{me_id}"),
                Some(&adtok),
                None
            )
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );

    // ganti kata sandi sendiri: lama salah ditolak; berhasil mencabut sesi
    let chg = |tok: &str, old: &str, new: &str| {
        req(
            "POST",
            "/api/v1/auth/password",
            Some(tok),
            Some(serde_json::json!({"old_password": old, "new_password": new})),
        )
    };
    assert_eq!(
        call(&s, chg(&vwtok, wrongpw.as_str(), newpw.as_str()))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        call(&s, chg(&vwtok, pw, "pendek")).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        call(&s, chg(&vwtok, pw, newpw.as_str())).await.0,
        StatusCode::OK
    );
    assert_eq!(
        call(&s, req("GET", "/api/v1/devices", Some(&vwtok), None))
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        login_as(&s, "acc-viewer", pw).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        login_as(&s, "acc-viewer", newpw.as_str()).await.0,
        StatusCode::OK
    );
    assert_eq!(
        call(&s, chg(TOKEN, "x", newpw.as_str())).await.0,
        StatusCode::BAD_REQUEST
    ); // token mesin tak punya sandi

    // akun nonaktif tidak bisa login; logout mencabut sesi
    let (_, sess) = login_as(&s, "acc-admin2", pw).await;
    let t2 = sess["token"].as_str().unwrap().to_string();
    assert_eq!(
        call(&s, req("POST", "/api/v1/auth/logout", Some(&t2), None))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        call(&s, req("GET", "/api/v1/devices", Some(&t2), None))
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    let (st, _) = call(
        &s,
        req(
            "PATCH",
            &format!("/api/v1/users/{me_id}"),
            Some(TOKEN),
            Some(serde_json::json!({"active": false})),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        login_as(&s, "acc-admin2", pw).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(
            &s,
            req(
                "DELETE",
                &format!("/api/v1/users/{me_id}"),
                Some(TOKEN),
                None
            )
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        call(
            &s,
            req(
                "DELETE",
                &format!("/api/v1/users/{me_id}"),
                Some(TOKEN),
                None
            )
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );

    // kunci: 5 gagal → 429 (juga untuk kata sandi benar); akun lain tidak ikut
    for _ in 0..5 {
        assert_eq!(
            login_as(&s, "acc-operator", wrongpw.as_str()).await.0,
            StatusCode::UNAUTHORIZED
        );
    }
    assert_eq!(
        login_as(&s, "acc-operator", pw).await.0,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(
        login_as(&s, "acc-viewer", newpw.as_str()).await.0,
        StatusCode::OK
    );
    // nama pengguna tak dikenal tidak membocorkan keberadaan akun
    let (st, b) = call(
        &s,
        req(
            "POST",
            "/api/v1/auth/login",
            None,
            Some(serde_json::json!({"username":"tidak-ada","password":"apa-saja-123"})),
        ),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    assert!(b.contains("nama pengguna atau kata sandi salah"), "{b}");
}

#[tokio::test]
async fn schema_v1_database_is_migrated_to_accounts() {
    let (_d, s) = standalone(None).await;
    // simulasi DB buatan v0.3.0: tanpa tabel akun, versi skema 1
    for t in [
        "acs_bulk_items",
        "acs_bulk_jobs",
        "acs_firmware",
        "acs_workflows",
        "acs_removed_devices",
        "acs_presets",
        "acs_prov_state",
        "acs_prov_rules",
        "acs_device_tags",
        "acs_settings",
    ] {
        sqlx::query(sqlx::AssertSqlSafe(format!("DROP TABLE {t}")))
            .execute(&s.pool)
            .await
            .unwrap();
    }
    sqlx::query("DROP TABLE acs_sessions")
        .execute(&s.pool)
        .await
        .unwrap();
    sqlx::query("DROP TABLE acs_users")
        .execute(&s.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE acs_schema_meta SET value = '1' WHERE key = 'schema_version'")
        .execute(&s.pool)
        .await
        .unwrap();
    schema::ensure(&s.pool, Dialect::Sqlite).await.unwrap();
    let v: String =
        sqlx::query_scalar("SELECT value FROM acs_schema_meta WHERE key = 'schema_version'")
            .fetch_one(&s.pool)
            .await
            .unwrap();
    assert_eq!(v, schema::SCHEMA_VERSION.to_string());
    sqlx::query("SELECT id, username, password_hash, role, active, created_at, last_login_at FROM acs_users").fetch_all(&s.pool).await.unwrap();
    schema::ensure(&s.pool, Dialect::Sqlite).await.unwrap(); // idempoten
}

#[tokio::test]
async fn default_admin_is_created_once_flagged_and_recoverable() {
    use salfanet_acs::auth::{DEFAULT_PASSWORD, DEFAULT_USERNAME};
    use salfanet_acs::persist::Dialect;
    let (_d, s) = standalone(None).await;
    let d = Dialect::from_url(&s.cfg.database_url);
    assert!(
        salfanet_acs::auth::ensure_default_admin(&s.pool, d)
            .await
            .unwrap()
    );
    assert!(
        !salfanet_acs::auth::ensure_default_admin(&s.pool, d)
            .await
            .unwrap()
    );

    let me = |token: String| {
        let s = s.clone();
        async move {
            let (_, b) = call(
                &s,
                req("GET", "/api/v1/auth/me", Some(token.as_str()), None),
            )
            .await;
            serde_json::from_str::<serde_json::Value>(&b).unwrap()
        }
    };
    let (st, b) = login_as(&s, DEFAULT_USERNAME, DEFAULT_PASSWORD).await;
    assert_eq!(st, StatusCode::OK, "{b}");
    let token = b["token"].as_str().unwrap().to_string();
    assert_eq!(me(token.clone()).await["default_password"], true);

    let change = |token: String, new: String| {
        let s = s.clone();
        async move {
            let body = serde_json::json!({"old_password": DEFAULT_PASSWORD, "new_password": new});
            call(
                &s,
                req(
                    "POST",
                    "/api/v1/auth/password",
                    Some(token.as_str()),
                    Some(body),
                ),
            )
            .await
            .0
        }
    };
    assert_eq!(
        change(token.clone(), DEFAULT_PASSWORD.into()).await,
        StatusCode::BAD_REQUEST
    );
    let fresh = ["sandi", "baru", "panjang"].join("-");
    assert_eq!(change(token, fresh.clone()).await, StatusCode::OK);
    let (_, b) = login_as(&s, DEFAULT_USERNAME, &fresh).await;
    let token = b["token"].as_str().unwrap().to_string();
    assert_eq!(me(token).await["default_password"], false);

    salfanet_acs::auth::reset_default_admin(&s.pool, d)
        .await
        .unwrap();
    assert_eq!(
        login_as(&s, DEFAULT_USERNAME, DEFAULT_PASSWORD).await.0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn cwmp_account_is_changed_from_web_and_stored_encrypted() {
    use salfanet_acs::cwmp::server::{CwmpConfig, CwmpState};
    use salfanet_acs::cwmp::session::{LogSink, NoWork};
    use salfanet_acs::tasks::TaskQueue;

    let (_d, s) = standalone(None).await;
    let mut s = Arc::into_inner(s).unwrap();
    s.cfg.field_cipher = Some(salfanet_acs::crypto::FieldCipher::from_secret("uji"));
    s.tasks = Some(Arc::new(TaskQueue::new(
        s.pool.clone(),
        Dialect::Sqlite,
        s.cfg.field_cipher.clone(),
    )));
    s.cwmp = Some(CwmpState::new(
        CwmpConfig {
            bind: "127.0.0.1:0".parse().unwrap(),
            credentials: Some(("acs".into(), "lama".into())),
            session_timeout: std::time::Duration::from_secs(30),
            max_sessions: 10,
            max_rpcs_per_session: 10,
            max_body_bytes: 1 << 20,
            max_concurrent: 10,
            request_timeout: std::time::Duration::from_secs(5),
            limits: salfanet_acs::cwmp::limit::LimitConfig::off(),
            enrolment: salfanet_acs::cwmp::enrolment::Enrolment::Open,
        },
        Arc::new(NoWork),
        Arc::new(LogSink),
    ));
    let s = Arc::new(s);
    let put = |body: &str| {
        Request::put("/api/v1/settings/cwmp")
            .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    };
    let creds = || s.cwmp.as_ref().unwrap().credentials().unwrap();

    let (st, _) = call(&s, put(r#"{"username":"a:b","password":"x"}"#)).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert_eq!(creds().0, "acs");

    let (st, body) = call(&s, put(r#"{"username":"modem","password":"sandi-baru"}"#)).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert!(!body.contains("sandi-baru"), "{body}");
    assert_eq!(creds(), ("modem".to_string(), "sandi-baru".to_string()));

    // Kata sandi kosong = tetap.
    let (st, _) = call(&s, put(r#"{"username":"modem2"}"#)).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(creds(), ("modem2".to_string(), "sandi-baru".to_string()));

    let auto = salfanet_acs::automation_api::context(&s).unwrap();
    assert_eq!(auto.cwmp_saved().await.unwrap(), Some(creds()));
    let stored = auto.setting("cwmp_password").await.unwrap().unwrap();
    assert!(!stored.contains("sandi-baru"));
}

#[tokio::test]
async fn device_list_carries_readings_and_sorts_by_worst_signal() {
    let (_d, s) = standalone(None).await;
    seed(&s).await;
    for (id, domain, value) in [
        (1, "optical.rx_power", "-18.5"),
        (2, "optical.rx_power", "-28.1"),
        (1, "wan.pppoe_username", "budi@isp"),
    ] {
        sqlx::query("INSERT INTO acs_device_state (device_id, domain, raw_path, raw_value, value, unit, encoding, valid, profile_key, profile_version, updated_at) VALUES (?1, ?2, 'x', ?3, ?3, '', 'string', 1, 'generic-tr098', 1, strftime('%Y-%m-%d %H:%M:%S','now'))")
            .bind(id as i64).bind(domain).bind(value)
            .execute(&s.pool).await.unwrap();
    }
    let list = |q: &'static str| {
        let s = s.clone();
        async move {
            let (st, body) = call(&s, get(q, true)).await;
            assert_eq!(st, StatusCode::OK, "{body}");
            serde_json::from_str::<serde_json::Value>(&body).unwrap()
        }
    };
    let v = list("/api/v1/devices?sort=rx").await;
    assert_eq!(v["devices"][0]["serial_number"], "OLD1");
    assert_eq!(v["devices"][1]["summary"]["wan.pppoe_username"], "budi@isp");
    assert_eq!(v["devices"][1]["pending_tasks"], 0);
    assert_eq!(list("/api/v1/devices?q=budi").await["total"], 1);
    assert_eq!(
        list("/api/v1/devices?sort=inform").await["devices"][0]["serial_number"],
        "ZTEG0001"
    );
}

#[tokio::test]
async fn credential_probe_does_not_postpone_full_refresh() {
    use salfanet_acs::tasks::TaskQueue;

    let (_d, s) = standalone(None).await;
    seed(&s).await;
    let mut s = Arc::into_inner(s).unwrap();
    s.tasks = Some(Arc::new(TaskQueue::new(
        s.pool.clone(),
        Dialect::Sqlite,
        None,
    )));
    sqlx::query("UPDATE acs_devices SET data_model = 'tr098' WHERE id = 1")
        .execute(&s.pool)
        .await
        .unwrap();
    // Pembacaan kredensial CR yang baru saja selesai (tanpa kunci idempotensi).
    sqlx::query("INSERT INTO acs_tasks (device_key, rpc, payload, payload_encrypted, status, priority, attempts, max_attempts, created_at, finished_at, created_by) VALUES ('AABBCC-F670L-ZTEG0001', 'GetParameterValues', '{}', 0, 'completed', 50, 1, 1, strftime('%Y-%m-%d %H:%M:%S','now'), strftime('%Y-%m-%d %H:%M:%S','now'), 'acs-auto')")
        .execute(&s.pool).await.unwrap();
    let auto = salfanet_acs::automation_api::context(&s).unwrap();
    assert_eq!(auto.run_autorefresh().await.unwrap(), 1);
    assert_eq!(auto.run_autorefresh().await.unwrap(), 0); // sudah antre
}

#[tokio::test]
async fn wan_add_delete_and_system_info() {
    use salfanet_acs::tasks::TaskQueue;

    let (_d, s) = standalone(None).await;
    seed(&s).await;
    let mut s = Arc::into_inner(s).unwrap();
    s.tasks = Some(Arc::new(TaskQueue::new(
        s.pool.clone(),
        Dialect::Sqlite,
        None,
    )));
    let s = Arc::new(s);
    let wcd = "InternetGatewayDevice.WANDevice.1.WANConnectionDevice.";
    for (leaf, value) in [
        ("1.WANIPConnection.1.X_FH_ServiceList", "TR069,VOIP"),
        ("2.WANPPPConnection.1.X_FH_ServiceList", "INTERNET"),
        ("2.WANPPPConnection.1.VLANID", "30"),
    ] {
        sqlx::query("INSERT INTO acs_parameters (device_id, path, value, xsd_type, writable, secret, updated_at) VALUES (1, ?1, ?2, 'xsd:string', 1, 0, strftime('%Y-%m-%d %H:%M:%S','now'))")
            .bind(format!("{wcd}{leaf}"))
            .bind(value)
            .execute(&s.pool)
            .await
            .unwrap();
    }
    let base = "/api/v1/devices/AABBCC-F670L-ZTEG0001/wans";
    let delete = |object: &str| {
        req(
            "POST",
            &format!("{base}/delete"),
            Some(TOKEN),
            Some(serde_json::json!({ "object": format!("{wcd}{object}") })),
        )
    };
    let (status, body) = call(&s, get(base, true)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // WAN TR-069 dan objek sembarang ditolak; WAN internet boleh.
    assert_eq!(
        call(&s, delete("1.WANIPConnection.1.")).await.0,
        StatusCode::CONFLICT
    );
    assert_eq!(call(&s, delete("")).await.0, StatusCode::NOT_FOUND);
    let (status, body) = call(&s, delete("2.WANPPPConnection.1.")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // Seluruh WANConnectionDevice dihapus karena hanya berisi koneksi itu.
    assert!(body.contains(&format!("{wcd}2.\"")), "{body}");

    let add = |vlan: u32| {
        req(
            "POST",
            base,
            Some(TOKEN),
            Some(serde_json::json!({ "mode": "dhcp", "vlan": vlan })),
        )
    };
    assert_eq!(call(&s, add(30)).await.0, StatusCode::BAD_REQUEST);
    let (status, body) = call(&s, add(40)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(call(&s, add(41)).await.0, StatusCode::CONFLICT);

    // Operator tidak boleh menambah atau menghapus WAN.
    let password = ["operator", "kata", "sandi", "1"].join("-");
    let (status, body) = call(
        &s,
        req(
            "POST",
            "/api/v1/users",
            Some(TOKEN),
            Some(
                serde_json::json!({"username": "acc-op", "password": password, "role": "operator"}),
            ),
        ),
    )
    .await;
    assert!(status.is_success(), "{body}");
    let token = login_as(&s, "acc-op", &password).await.1["token"]
        .as_str()
        .unwrap()
        .to_string();
    for (uri, body) in [
        (
            base.to_string(),
            serde_json::json!({ "mode": "dhcp", "vlan": 42 }),
        ),
        (
            format!("{base}/delete"),
            serde_json::json!({ "object": "x" }),
        ),
    ] {
        let r = req("POST", &uri, Some(&token), Some(body));
        assert_eq!(call(&s, r).await.0, StatusCode::FORBIDDEN);
    }

    assert_eq!(
        call(&s, get("/api/v1/system/info", false)).await.0,
        StatusCode::UNAUTHORIZED
    );
    let (status, body) = call(&s, get("/api/v1/system/info", true)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let info: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(info["database"]["engine"], "SQLite");
    assert!(info["database"]["size"].as_i64().unwrap() > 0, "{body}");
    if cfg!(target_os = "linux") {
        assert!(info["host"]["cpu_percent"].is_number(), "{body}");
        assert!(info["process"]["rss"].as_u64().unwrap() > 0, "{body}");
        assert!(
            info["host"]["disk"]["total"].as_u64().unwrap() > 0,
            "{body}"
        );
    }
}
