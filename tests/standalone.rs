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
    assert!(
        !b.contains("rahasia-wifi") && !b.contains("KeyPassphrase"),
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
