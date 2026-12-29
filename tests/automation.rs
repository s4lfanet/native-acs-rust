//! Otomasi mode mandiri: seed, ambil parameter otomatis, provision, preset, tag, dan hak akses API.
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use salfanet_acs::app::{AppState, router};
use salfanet_acs::automation_api::context;
use salfanet_acs::config::Config;
use salfanet_acs::crypto::FieldCipher;
use salfanet_acs::metrics::Metrics;
use salfanet_acs::persist::Dialect;
use salfanet_acs::tasks::TaskQueue;
use salfanet_acs::{db, schema};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, Row};
use tower::ServiceExt;

const TOKEN: &str = "test-token-0123456789abcdef";
const DEV: &str = "AABBCC-F670L-ZTEG0001";
const SSID: &str = "InternetGatewayDevice.LANDevice.1.WLANConfiguration.1.SSID";
const TABLES: &[&str] = &[
    "acs_removed_devices",
    "acs_bulk_items",
    "acs_bulk_jobs",
    "acs_firmware",
    "acs_workflows",
    "acs_presets",
    "acs_prov_state",
    "acs_prov_rules",
    "acs_device_tags",
    "acs_settings",
    "acs_sessions",
    "acs_users",
    "acs_task_attempts",
    "acs_tasks",
    "acs_device_state",
    "acs_parameters",
    "acs_device_events",
    "acs_devices",
    "acs_schema_meta",
];

async fn drop_all(s: &AppState) {
    for t in TABLES {
        sqlx::query(AssertSqlSafe(format!("DROP TABLE IF EXISTS {t} CASCADE")))
            .execute(&s.pool)
            .await
            .unwrap();
    }
}

async fn state(url: String, d: Dialect) -> Arc<AppState> {
    let key = ["kunci", "uji", "otomasi"].join("-");
    let cfg = Config::from_lookup(|k| match k {
        "ACS_INTERNAL_TOKEN" => Some(TOKEN.into()),
        "DATABASE_URL" => Some(url.clone()),
        "ACS_AUTO_SCHEMA" => Some("1".into()),
        "CREDENTIAL_ENCRYPTION_KEY" => Some(key.clone()),
        _ => None,
    })
    .unwrap();
    let pool = db::connect(&cfg).await.unwrap();
    let tasks = Arc::new(TaskQueue::new(
        pool.clone(),
        d,
        Some(FieldCipher::from_secret(&key)),
    ));
    Arc::new(AppState {
        cfg,
        pool,
        metrics: Metrics::default(),
        cwmp: None,
        sink: None,
        tasks: Some(tasks),
        connreq: Arc::new(salfanet_acs::connreq::ConnReq::new(None)),
    })
}

fn subst(d: Dialect, sql: &str) -> String {
    let now = match d {
        Dialect::Sqlite => "CURRENT_TIMESTAMP",
        Dialect::Postgres => "(now() AT TIME ZONE 'utc')",
    };
    sql.replace("{now}", now)
}

async fn exec(s: &AppState, d: Dialect, sql: &str) {
    sqlx::query(AssertSqlSafe(subst(d, sql)))
        .execute(&s.pool)
        .await
        .unwrap();
}

async fn count(s: &AppState, d: Dialect, sql: &str) -> i64 {
    let r = sqlx::query(AssertSqlSafe(subst(d, sql)))
        .fetch_one(&s.pool)
        .await
        .unwrap();
    r.try_get::<i64, _>(0)
        .or_else(|_| r.try_get::<i32, _>(0).map(i64::from))
        .unwrap()
}

async fn text(s: &AppState, d: Dialect, sql: &str) -> String {
    sqlx::query(AssertSqlSafe(subst(d, sql)))
        .fetch_one(&s.pool)
        .await
        .unwrap()
        .get(0)
}

async fn api(
    s: &Arc<AppState>,
    method: &str,
    uri: &str,
    bearer: &str,
    body: Value,
) -> (StatusCode, Value) {
    let b = Request::builder()
        .method(method)
        .uri(format!("/api/v1{uri}"))
        .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
        .header(header::CONTENT_TYPE, "application/json");
    let body = if body.is_null() {
        Body::empty()
    } else {
        Body::from(body.to_string())
    };
    let r = router(s.clone())
        .oneshot(b.body(body).unwrap())
        .await
        .unwrap();
    let status = r.status();
    let bytes = r.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// Firmware hanya ke model yang cocok; aksi massal butuh jumlah yang dikonfirmasi; factory reset butuh admin.
async fn bulk_and_firmware(
    s: &Arc<AppState>,
    d: Dialect,
    a: &salfanet_acs::automation::Automation,
    op: &str,
) {
    let upload = |bearer: String| {
        let s = s.clone();
        async move {
            let r = router(s)
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/api/v1/firmware/upload?name=Uji&model=f670l&filename=fw.bin")
                        .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
                        // lebih besar dari batas badan API 1 MB
                        .body(Body::from(vec![7u8; 2 * 1024 * 1024]))
                        .unwrap(),
                )
                .await
                .unwrap();
            let status = r.status();
            let bytes = r.into_body().collect().await.unwrap().to_bytes();
            (
                status,
                serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null),
            )
        }
    };
    assert_eq!(upload(op.to_string()).await.0, StatusCode::FORBIDDEN);
    let (st, fw) = upload(TOKEN.to_string()).await;
    assert_eq!(st, StatusCode::OK, "{fw}");
    assert_eq!(fw["size"], 2 * 1024 * 1024);

    let body = |expect: Option<usize>| json!({ "action": "firmware", "firmware_id": fw["id"], "filter": { "all": true }, "expect": expect });
    let (st, p) = api(s, "POST", "/bulk", TOKEN, body(None)).await;
    assert_eq!((st, p["count"].as_u64()), (StatusCode::OK, Some(1)), "{p}");
    exec(
        s,
        d,
        "INSERT INTO acs_parameters (device_id, path, value, xsd_type, writable, secret, updated_at) SELECT id, 'InternetGatewayDevice.WANDevice.1.X_CT-COM_EponInterfaceConfig.RXPower', '1', 'xsd:string', FALSE, FALSE, {now} FROM acs_devices",
    )
    .await;
    let (st, list) = api(s, "GET", "/bulk/devices", TOKEN, Value::Null).await;
    assert_eq!(st, StatusCode::OK, "{list}");
    let rows = list["devices"].as_array().unwrap();
    assert!(
        !rows.is_empty() && rows.iter().all(|r| r["pon"] == "EPON"),
        "{list}"
    );
    let png = "data:image/png;base64,iVBORw0KGgo=";
    let brand = json!({ "company": " PT Contoh ", "logo": png });
    let (st, _) = api(s, "PUT", "/settings/branding", op, brand.clone()).await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    let (st, saved) = api(s, "PUT", "/settings/branding", TOKEN, brand).await;
    assert_eq!(st, StatusCode::OK, "{saved}");
    for bad in [
        json!({ "logo": "data:image/svg+xml;base64,PHN2Zz4=" }),
        json!({ "logo": "data:image/jpeg;base64,iVBORw0KGgo=" }),
        json!({ "company": "x".repeat(41) }),
    ] {
        let (st, _) = api(s, "PUT", "/settings/branding", TOKEN, bad).await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
    }
    let (_, seen) = api(s, "GET", "/branding", op, Value::Null).await;
    assert_eq!(
        (&seen["company"], &seen["logo"]),
        (&json!("PT Contoh"), &json!(png))
    );
    let (_, cleared) = api(s, "PUT", "/settings/branding", TOKEN, json!({ "logo": "" })).await;
    assert_eq!(
        (&cleared["company"], &cleared["logo"]),
        (&json!("PT Contoh"), &json!(""))
    );
    // "Hanya yang aktif" dan tag harus jalan di kedua database.
    for filter in [
        json!({ "online_only": true }),
        json!({ "tag": "tidak-ada", "online_only": true }),
    ] {
        let (st, p) = api(
            s,
            "POST",
            "/bulk",
            TOKEN,
            json!({ "action": "refresh", "filter": filter }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{p}");
    }
    let none = json!({ "action": "reboot", "filter": {} });
    assert_eq!(
        api(s, "POST", "/bulk", TOKEN, none).await.0,
        StatusCode::BAD_REQUEST
    );
    a.set_setting("acs_url", "http://10.0.0.1:7547/")
        .await
        .unwrap();
    assert_eq!(
        api(s, "POST", "/bulk", TOKEN, body(Some(5))).await.0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        api(s, "POST", "/bulk", op, body(Some(1))).await.0,
        StatusCode::FORBIDDEN
    );
    let (st, job) = api(s, "POST", "/bulk", TOKEN, body(Some(1))).await;
    assert_eq!(
        (st, job["queued"].as_u64()),
        (StatusCode::OK, Some(1)),
        "{job}"
    );
    let (_, again) = api(s, "POST", "/bulk", TOKEN, body(Some(1))).await;
    assert_eq!(again["queued"], 0, "{again}");

    // unduhan modem lewat URL bertoken
    let token = text(s, d, "SELECT token FROM acs_firmware").await;
    let dir = salfanet_acs::bulk::firmware_dir(&s.cfg);
    let get = |uri: String| {
        let app = salfanet_acs::bulk::download_routes(dir.clone());
        async move {
            let r = app
                .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
                .await
                .unwrap();
            (
                r.status(),
                r.into_body().collect().await.unwrap().to_bytes().len(),
            )
        }
    };
    assert_eq!(
        get(format!("/fw/{token}/fw.bin")).await,
        (StatusCode::OK, 2 * 1024 * 1024)
    );
    assert_eq!(
        get("/fw/salah/fw.bin".into()).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        get("/fw/..%2Facs.db/x".into()).await.0,
        StatusCode::NOT_FOUND
    );

    // status firmware: selesai diunduh belum berarti terpasang
    let uri = format!("/bulk/{}", job["id"]);
    exec(
        s,
        d,
        "UPDATE acs_tasks SET status = 'completed' WHERE rpc = 'Download'",
    )
    .await;
    let (_, v) = api(s, "GET", &uri, TOKEN, Value::Null).await;
    assert_eq!(v["items"][0]["status"], "downloading", "{v}");
    let key = text(
        s,
        d,
        &format!(
            "SELECT command_key FROM acs_bulk_items WHERE job_id = {}",
            job["id"]
        ),
    )
    .await;
    exec(s, d, &format!("INSERT INTO acs_device_events (id, device_id, code, command_key, detail, at) SELECT 100, id, 'TransferComplete', '{key}', 'ok', {{now}} FROM acs_devices WHERE device_key = '{DEV}'")).await;
    let (_, v) = api(s, "GET", &uri, TOKEN, Value::Null).await;
    assert_eq!(v["items"][0]["status"], "completed", "{v}");

    // factory reset: admin + ketik konfirmasi; jalur /tasks juga dijaga
    let reset = format!("/devices/{DEV}/factory-reset");
    let ok = json!({ "confirm": "FACTORY RESET" });
    assert_eq!(
        api(s, "POST", &reset, op, ok.clone()).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        api(s, "POST", &reset, TOKEN, json!({})).await.0,
        StatusCode::BAD_REQUEST
    );
    let raw = json!({ "device_key": DEV, "request": { "rpc": "FactoryReset" } });
    assert_eq!(
        api(s, "POST", "/tasks", op, raw).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(api(s, "POST", &reset, TOKEN, ok).await.0, StatusCode::OK);
    let (st, _) = api(
        s,
        "DELETE",
        &format!("/firmware/{}", fw["id"]),
        TOKEN,
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    assert!(!dir.join(token).exists());
    exec(
        s,
        d,
        "UPDATE acs_tasks SET status = 'completed', finished_at = {now} WHERE status = 'queued'",
    )
    .await;
}

/// Impor GenieACS hanya menambah; port forwarding dibatasi koneksi WAN milik modem.
/// Mode uplink hanya ke Huawei, URL ACS wajib diketik, akun web hanya ke path yang dilaporkan.
async fn bulk_parameters(s: &Arc<AppState>, d: Dialect, zte: i64) {
    let igd = "InternetGatewayDevice.";
    exec(s, d, "INSERT INTO acs_devices (device_key, oui, product_class, serial_number, manufacturer, data_model, inform_count, first_seen_at, last_inform_at) VALUES ('HW-1', '00259E', 'HG8245H', 'HW1', 'Huawei Technologies Co., Ltd', 'tr098', 1, {now}, {now})").await;
    let hw = count(s, d, "SELECT id FROM acs_devices WHERE device_key = 'HW-1'").await;
    for (id, path, value) in [
        (
            hw,
            "WANDevice.1.WANCommonInterfaceConfig.WANAccessType",
            "GPON",
        ),
        (
            zte,
            "UserInterface.X_ZTE-COM_WebUserInfo.AdminName",
            "admin",
        ),
        (zte, "UserInterface.X_ZTE-COM_WebUserInfo.AdminPassword", ""),
    ] {
        exec(s, d, &format!("INSERT INTO acs_parameters (device_id, path, value, xsd_type, writable, secret, updated_at) VALUES ({id}, '{igd}{path}', '{value}', 'xsd:string', TRUE, FALSE, {{now}})")).await;
    }
    exec(s, d, &format!("INSERT INTO acs_device_state (device_id, domain, raw_path, raw_value, value, unit, encoding, valid, profile_key, profile_version, updated_at) VALUES ({hw}, 'optical.rx_power', 'x', '-28.1', '-28.1', 'dBm', 'dbm', TRUE, 'huawei-tr098', '1', {{now}})")).await;
    let run = |action: &'static str, set: Value, expect: Option<usize>, confirm: &'static str| async move {
        let body = json!({ "action": action, "set": set, "filter": { "all": true }, "expect": expect, "confirm": confirm });
        api(s, "POST", "/bulk", TOKEN, body).await
    };

    let (st, p) = run("uplink", json!({ "mode": 1 }), None, "").await;
    assert_eq!(
        (st, &p["count"], &p["confirm"]),
        (StatusCode::OK, &json!(1), &Value::Null),
        "{p}"
    );
    let epon = json!({ "mode": 2 });
    let (_, p) = run("uplink", epon.clone(), None, "").await;
    assert_eq!(p["confirm"], "UBAH", "{p}");
    assert_eq!(
        run("uplink", epon.clone(), Some(1), "").await.0,
        StatusCode::BAD_REQUEST
    );
    let (st, job) = run("uplink", epon, Some(1), "UBAH").await;
    assert_eq!((st, &job["queued"]), (StatusCode::OK, &json!(1)), "{job}");
    let sent = text(
        s,
        d,
        "SELECT payload FROM acs_tasks WHERE device_key = 'HW-1' ORDER BY id DESC LIMIT 1",
    )
    .await;
    assert!(
        sent.contains("X_HW_UpPortMode") && sent.contains("unsignedInt"),
        "{sent}"
    );

    let url = json!({ "url": "http://10.9.9.9:7547/" });
    assert_eq!(
        run("acs_url", url.clone(), Some(2), "").await.0,
        StatusCode::BAD_REQUEST
    );
    let (_, job) = run("acs_url", url, Some(2), "PINDAH").await;
    assert_eq!(job["queued"], 2, "{job}");

    let secret = ["sandi", "web", "uji"].join("-");
    let (_, job) = run(
        "web_account",
        json!({ "role": "super", "password": secret }),
        Some(2),
        "",
    )
    .await;
    assert_eq!(job["queued"], 2, "{job}");
    let leaked = format!("SELECT COUNT(*) FROM acs_tasks WHERE payload LIKE '%{secret}%'");
    assert_eq!(count(s, d, &leaked).await, 0);
    let (_, job) = run(
        "web_account",
        json!({ "role": "user", "username": "tamu" }),
        Some(2),
        "",
    )
    .await;
    assert_eq!(
        job["queued"], 1,
        "ZTE tanpa path pengguna biasa dilewati: {job}"
    );
    let (_, detail) = api(
        s,
        "GET",
        &format!("/bulk/{}", job["id"]),
        TOKEN,
        Value::Null,
    )
    .await;
    assert!(detail.to_string().contains("belum terbaca"), "{detail}");

    let (_, o) = api(s, "GET", "/overview", TOKEN, Value::Null).await;
    assert_eq!(o["optical"]["critical"], 1, "{o}");
    assert_eq!(o["vendors"].as_array().map(Vec::len), Some(2), "{o}");
    assert_eq!(o["waiting_devices"], 2, "{o}");
    exec(s, d, "DELETE FROM acs_tasks WHERE device_key = 'HW-1'").await;
    exec(s, d, "DELETE FROM acs_devices WHERE device_key = 'HW-1'").await;
}

/// Status Aktif/Terlambat/Offline mengikuti interval Inform tiap modem.
async fn presence_by_interval(s: &Arc<AppState>, d: Dialect) {
    let ago = |secs: u32| match d {
        Dialect::Sqlite => format!("datetime('now','-{secs} seconds')"),
        Dialect::Postgres => format!("(NOW() AT TIME ZONE 'UTC') - INTERVAL '{secs} seconds'"),
    };
    // (kunci, interval dilaporkan, umur Inform terakhir, status yang diharapkan)
    let cases = [
        ("PI-A", "300", 600, "active"),
        ("PI-B", "300", 1200, "stale"),
        ("PI-C", "300", 4000, "offline"),
        ("PI-D", "", 4000, "active"),
        ("PI-E", "abc", 10_000, "stale"),
        ("PI-F", "43200", 80_000, "active"),
        ("PI-G", "43200", 100_000, "stale"),
        ("PI-H", "43200", 140_000, "offline"),
        ("PI-I", "3600", 7000, "active"),
        ("PI-J", "3600", 9000, "stale"),
        ("PI-K", "60", 100, "active"),
        ("PI-L", "60", 400, "stale"),
        ("PI-M", "60", 900, "offline"),
    ];
    for (key, interval, age, _) in cases {
        let at = ago(age);
        exec(s, d, &format!("INSERT INTO acs_devices (device_key, oui, product_class, serial_number, manufacturer, data_model, inform_count, first_seen_at, last_inform_at) VALUES ('{key}', '0', 'PI', '{key}', 'Uji Jadwal', 'tr098', 1, {at}, {at})")).await;
        if !interval.is_empty() {
            exec(s, d, &format!("INSERT INTO acs_parameters (device_id, path, value, xsd_type, secret, updated_at) SELECT id, 'InternetGatewayDevice.ManagementServer.PeriodicInformInterval', '{interval}', 'unsignedInt', FALSE, {{now}} FROM acs_devices WHERE device_key = '{key}'")).await;
        }
    }
    for (key, _, _, want) in cases {
        for p in ["active", "stale", "offline"] {
            let (st, b) = api(
                s,
                "GET",
                &format!("/devices?q={key}&presence={p}"),
                TOKEN,
                Value::Null,
            )
            .await;
            assert_eq!(st, StatusCode::OK, "{b}");
            assert_eq!(b["total"], i64::from(p == want), "{key} {p}: {b}");
            if p == want {
                assert_eq!(b["devices"][0]["presence"], want, "{key}");
            }
        }
    }
    let (_, b) = api(s, "GET", "/devices?q=PI-B", TOKEN, Value::Null).await;
    assert_eq!(b["devices"][0]["inform_interval"], 300, "{b}");
    exec(s, d, "DELETE FROM acs_devices WHERE product_class = 'PI'").await;
}

/// Saringan daftar dan perubahan tag banyak modem.
async fn device_filters(s: &Arc<AppState>, d: Dialect) {
    let mut ids = Vec::new();
    for (key, maker, model, rx, temp) in [
        ("SR-1", "Uji Net", "X1", "-19.5", "61"),
        ("SR-2", "UJI NET", "X1", "-25", "40"),
        ("SR-3", "Uji Net", "X2", "-27", "abc"),
        ("SR-4", "Uji Net", "X2", "-27.1", ""),
        ("SR-5", "Uji Net", "X2", "", ""),
    ] {
        exec(s, d, &format!("INSERT INTO acs_devices (device_key, oui, product_class, serial_number, manufacturer, software_version, data_model, inform_count, first_seen_at, last_inform_at) VALUES ('{key}', '0', '{model}', '{key}', '{maker}', 'V{model}', 'tr098', 1, {{now}}, {{now}})")).await;
        let id = count(
            s,
            d,
            &format!("SELECT id FROM acs_devices WHERE device_key = '{key}'"),
        )
        .await;
        ids.push(id);
        // SSID bukan angka: tidak boleh ikut diubah menjadi angka oleh saringan redaman.
        for (domain, value, valid) in [
            ("optical.rx_power", rx, !rx.is_empty()),
            ("optical.temperature", temp, temp == "61" || temp == "40"),
            ("wifi.ssid_24", "Rumah", true),
        ] {
            exec(s, d, &format!("INSERT INTO acs_device_state (device_id, domain, raw_path, raw_value, value, unit, encoding, valid, profile_key, profile_version, updated_at) VALUES ({id}, '{domain}', 'x', '{value}', '{value}', '', '', {valid}, 'uji', '1', {{now}})")).await;
        }
    }
    let total = |q: &'static str| async move {
        let (st, b) = api(
            s,
            "GET",
            &format!("/devices?vendor=uji%20net&{q}"),
            TOKEN,
            Value::Null,
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{q}: {b}");
        b["total"].as_i64().unwrap()
    };
    for (q, want) in [
        ("", 5),
        ("rx=strong", 1),
        ("rx=good", 1),
        ("rx=weak", 1),
        ("rx=critical", 1),
        ("rx=none", 1),
        ("model=x2", 3),
        ("version=VX1", 2),
        ("state=hot", 1),
        ("state=new", 5),
        ("state=failed", 0),
        ("state=queued", 0),
        ("state=rebooted", 0),
        ("state=no_pppoe", 5),
        ("tag=-", 5),
        ("q=sr-3&model=X2&rx=weak", 1),
        ("model=x2%27%20OR%201=1", 0),
    ] {
        assert_eq!(total(q).await, want, "{q}");
    }
    let (_, f) = api(s, "GET", "/device-facets", TOKEN, Value::Null).await;
    let x1 = f["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["model"] == "X1")
        .unwrap();
    assert_eq!(x1["count"], 2, "beda huruf besar-kecil digabung: {f}");

    let change = |body: Value| async move { api(s, "POST", "/tags", TOKEN, body).await };
    let weak = json!({ "vendor": "Uji Net", "rx": "weak" });
    let (st, b) = change(json!({ "add": ["Cek ODP"], "filter": weak, "expect": 2 })).await;
    assert_eq!(st, StatusCode::CONFLICT, "{b}");
    let (st, b) = change(json!({ "add": ["Cek ODP"], "filter": weak, "expect": 1 })).await;
    assert_eq!((st, &b["devices"]), (StatusCode::OK, &json!(1)), "{b}");
    assert_eq!(total("tag=cek%20odp").await, 1);
    // hapus tag yang sekaligus menjadi saringannya
    let (_, b) = change(json!({ "add": ["selesai"], "remove": ["cek odp"], "filter": { "tag": "cek odp" }, "expect": 1 })).await;
    assert_eq!(b["devices"], 1, "{b}");
    assert_eq!(
        (total("tag=selesai").await, total("tag=cek%20odp").await),
        (1, 0)
    );
    let many: Vec<String> = (0..20).map(|n| format!("t{n}")).collect();
    let (_, b) = change(json!({ "add": many, "devices": ["SR-3", "SR-1", "TIDAK-ADA"] })).await;
    assert_eq!((&b["devices"], &b["full"]), (&json!(2), &json!(1)), "{b}");
    assert_eq!(
        change(json!({ "add": ["a'b"], "devices": ["SR-1"] }))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        change(json!({ "add": ["a"] })).await.0,
        StatusCode::BAD_REQUEST
    );
    for id in ids {
        for table in [
            "acs_device_tags WHERE device_id",
            "acs_device_state WHERE device_id",
            "acs_devices WHERE id",
        ] {
            exec(s, d, &format!("DELETE FROM {table} = {id}")).await;
        }
    }
}

async fn import_and_ports(s: &Arc<AppState>, d: Dialect, op: &str) {
    let wan = "InternetGatewayDevice.WANDevice.1.WANConnectionDevice.1.WANPPPConnection.1.";
    let entry = json!({ "_value": "", "_type": "xsd:string" });
    let list = json!([{
        "_id": "X", "_lastInform": "2026-01-02T03:04:05.678Z", "_tags": ["Blok A"],
        "_deviceId": { "_OUI": "00AA11", "_ProductClass": "F609", "_SerialNumber": "IMPOR1", "_Manufacturer": "ZTE" },
        "InternetGatewayDevice": {
            "DeviceInfo": { "SoftwareVersion": { "_value": "V7", "_type": "xsd:string" } },
            "WANDevice": { "1": { "WANConnectionDevice": { "1": { "WANPPPConnection": { "1": {
                "Name": { "_value": "internet" }, "Password": { "_value": "x" },
                "PortMapping": { "1": { "InternalClient": entry, "ExternalPort": { "_value": 0, "_type": "xsd:unsignedInt" } } }
            } } } } } }
        }
    }, { "_id": "rusak" }]);
    assert_eq!(
        api(s, "POST", "/import/genieacs", op, list.clone()).await.0,
        StatusCode::FORBIDDEN
    );
    let (st, r) = api(s, "POST", "/import/genieacs", TOKEN, list.clone()).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(
        (&r["imported"], &r["skipped"]),
        (&json!(1), &json!(1)),
        "{r}"
    );
    let (_, r) = api(s, "POST", "/import/genieacs", TOKEN, list).await;
    assert_eq!(
        (&r["imported"], &r["existing"]),
        (&json!(0), &json!(1)),
        "{r}"
    );
    let key = "00AA11-F609-IMPOR1";
    assert_eq!(
        count(s, d, "SELECT COUNT(*) FROM acs_parameters p JOIN acs_devices d ON d.id = p.device_id WHERE d.serial_number = 'IMPOR1' AND p.path LIKE '%Password' AND p.value <> ''").await,
        0
    );

    let uri = format!("/devices/{key}/port-forwards");
    let (_, v) = api(s, "GET", &uri, TOKEN, Value::Null).await;
    assert_eq!(v["connections"][0]["label"], "internet", "{v}");
    assert_eq!(v["mappings"].as_array().unwrap().len(), 0, "{v}");
    let want = |client: &str, base: &str| json!({ "base": base, "external_port": 8080, "internal_port": 80, "client": client, "protocol": "tcp" });
    for body in [
        want("8.8.8.8", wan),
        want("192.168.1.10", "InternetGatewayDevice.ManagementServer."),
    ] {
        assert_eq!(
            api(s, "POST", &uri, op, body).await.0,
            StatusCode::BAD_REQUEST
        );
    }
    let ok = want("192.168.1.10", wan);
    assert_eq!(api(s, "POST", &uri, op, ok.clone()).await.0, StatusCode::OK);
    assert_eq!(api(s, "POST", &uri, op, ok).await.0, StatusCode::CONFLICT);
    let del = json!({ "object": format!("{wan}PortMapping.9.") });
    assert_eq!(
        api(s, "POST", &format!("{uri}/delete"), op, del).await.0,
        StatusCode::NOT_FOUND
    );
    exec(
        s,
        d,
        "UPDATE acs_workflows SET status = 'done' WHERE status = 'running'",
    )
    .await;
}

async fn suite(s: Arc<AppState>, d: Dialect) {
    schema::ensure(&s.pool, d).await.unwrap();
    schema::ensure(&s.pool, d).await.unwrap();
    exec(&s, d, &format!("INSERT INTO acs_devices (device_key, oui, product_class, serial_number, manufacturer, model_name, data_model, inform_count, first_seen_at, last_inform_at) VALUES ('{DEV}', 'AABBCC', 'F670L', 'ZTEG0001', 'ZTE', 'F670L', 'tr098', 3, {{now}}, {{now}})")).await;
    let dev = count(&s, d, "SELECT id FROM acs_devices").await;
    exec(&s, d, &format!("INSERT INTO acs_parameters (device_id, path, value, xsd_type, writable, secret, updated_at) VALUES ({dev}, '{SSID}', 'lama', 'xsd:string', TRUE, FALSE, {{now}})")).await;

    let a = context(&s).expect("mode mandiri");

    // bawaan: sekali saja, semuanya nonaktif + dry_run, yang dihapus tidak muncul lagi
    a.seed_once().await.unwrap();
    let presets = a.presets().await.unwrap();
    let rules = a.rules().await.unwrap();
    assert_eq!((presets.len(), rules.len()), (6, 7));
    assert!(presets.iter().all(|p| !p.enabled && p.mode == "dry_run"));
    assert!(rules.iter().all(|r| !r.enabled && r.mode == "dry_run"));
    assert!(a.delete("acs_presets", presets[1].id).await.unwrap());
    a.seed_once().await.unwrap();
    assert_eq!(a.presets().await.unwrap().len(), 5);

    // tanpa aturan aktif: hanya membaca parameter, dan tidak menumpuk
    a.cycle().await;
    a.cycle().await;
    assert_eq!(count(&s, d, "SELECT COUNT(*) FROM acs_tasks").await, 1);
    assert_eq!(
        text(&s, d, "SELECT rpc FROM acs_tasks").await,
        "GetParameterValues"
    );
    exec(
        &s,
        d,
        "UPDATE acs_tasks SET status = 'completed', finished_at = {now}",
    )
    .await;

    // aturan buatan sendiri dengan variabel
    let new_rule = json!({ "name": "SSID seragam", "data_model": "tr098", "params": [
        { "path": "{root}.LANDevice.1.WLANConfiguration.1.SSID", "value": "{nama_wifi}" }
    ]});
    let (st, rule) = api(&s, "POST", "/automation/rules", TOKEN, new_rule).await;
    assert_eq!(st, StatusCode::OK, "{rule}");
    let uri = format!("/automation/rules/{}", rule["id"]);
    let (st, b) = api(
        &s,
        "PUT",
        &uri,
        TOKEN,
        json!({ "vars": { "nama_wifi": "baru" }, "enabled": true }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{b}");
    let (st, p) = api(&s, "POST", &format!("{uri}/preview"), TOKEN, Value::Null).await;
    assert_eq!(
        (st, p["would_change"].as_i64()),
        (StatusCode::OK, Some(1)),
        "{p}"
    );

    // dry_run tidak menulis apa pun
    assert_eq!(a.run_rules().await.unwrap(), 0);
    assert_eq!(
        text(&s, d, "SELECT status FROM acs_prov_state").await,
        "dry_run"
    );

    // apply butuh konfirmasi
    let (st, _) = api(&s, "PUT", &uri, TOKEN, json!({ "mode": "apply" })).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, b) = api(
        &s,
        "PUT",
        &uri,
        TOKEN,
        json!({ "mode": "apply", "confirm": true }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{b}");
    assert_eq!(a.run_rules().await.unwrap(), 1);
    assert_eq!(a.run_rules().await.unwrap(), 0, "masih sibuk");
    assert_eq!(
        count(
            &s,
            d,
            "SELECT COUNT(*) FROM acs_tasks WHERE created_by = 'acs-prov'"
        )
        .await,
        2
    );
    exec(
        &s,
        d,
        "UPDATE acs_tasks SET status = 'completed', finished_at = {now}",
    )
    .await;
    exec(&s, d, "UPDATE acs_parameters SET value = 'baru'").await;
    assert_eq!(a.run_rules().await.unwrap(), 0);
    assert_eq!(text(&s, d, "SELECT status FROM acs_prov_state").await, "ok");
    assert_eq!(count(&s, d, "SELECT attempts FROM acs_prov_state").await, 0);

    // variabel rahasia: tersimpan terenkripsi dan tidak pernah dikembalikan
    let secret = ["nilai", "rahasia", "uji"].join("-");
    let (_, list) = api(&s, "GET", "/automation/rules", TOKEN, Value::Null).await;
    let admin = list["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["builtin_key"] == "acs_admin")
        .unwrap()
        .clone();
    let var = admin["vars"]
        .as_object()
        .unwrap()
        .iter()
        .find(|(_, v)| v["secret"] == true)
        .unwrap()
        .0
        .clone();
    let (st, b) = api(
        &s,
        "PUT",
        &format!("/automation/rules/{}", admin["id"]),
        TOKEN,
        json!({ "vars": { &var: &secret } }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{b}");
    assert!(!b.to_string().contains(&secret));
    assert!(
        !text(
            &s,
            d,
            &format!("SELECT def FROM acs_prov_rules WHERE id = {}", admin["id"])
        )
        .await
        .contains(&secret)
    );

    // nilai rahasia tidak boleh ditulis langsung pada parameter
    let (st, _) = api(
        &s,
        "POST",
        "/automation/rules",
        TOKEN,
        json!({ "name": "x", "params": [
            { "path": "{root}.LANDevice.1.WLANConfiguration.1.KeyPassphrase", "value": "polos" }
        ]}),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // preset bootstrap: riwayat tidak diputar ulang, event baru diproses
    exec(&s, d, &format!("INSERT INTO acs_device_events (id, device_id, code, command_key, at) VALUES (1, {dev}, '0 BOOTSTRAP', '', {{now}})")).await;
    let boot = a
        .presets()
        .await
        .unwrap()
        .into_iter()
        .find(|p| p.builtin_key.as_deref() == Some("bootstrap"))
        .unwrap();
    let (st, b) = api(
        &s,
        "PUT",
        &format!("/automation/presets/{}", boot.id),
        TOKEN,
        json!({ "enabled": true, "mode": "apply" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{b}");
    a.run_presets().await.unwrap();
    assert!(a.tags(dev).await.unwrap().is_empty());
    exec(&s, d, &format!("INSERT INTO acs_device_events (id, device_id, code, command_key, at) VALUES (2, {dev}, '0 BOOTSTRAP', '', {{now}})")).await;
    a.run_presets().await.unwrap();
    assert_eq!(a.tags(dev).await.unwrap(), ["baru"]);
    assert_eq!(
        count(
            &s,
            d,
            "SELECT COUNT(*) FROM acs_tasks WHERE created_by = 'acs-preset'"
        )
        .await,
        1
    );

    // tag & saringan daftar modem
    let (st, b) = api(
        &s,
        "PUT",
        &format!("/devices/{DEV}/tags"),
        TOKEN,
        json!({ "tags": ["Blok  A", "baru"] }),
    )
    .await;
    assert_eq!(
        (st, b["tags"].clone()),
        (StatusCode::OK, json!(["baru", "blok a"]))
    );
    let (_, b) = api(&s, "GET", "/devices?tag=blok%20a", TOKEN, Value::Null).await;
    assert_eq!(b["total"], 1, "{b}");
    let (_, b) = api(&s, "GET", "/devices?tag=lain", TOKEN, Value::Null).await;
    assert_eq!(b["total"], 0, "{b}");
    device_filters(&s, d).await;
    presence_by_interval(&s, d).await;

    // konfigurasi satu modem
    let (st, c) = api(
        &s,
        "GET",
        &format!("/devices/{DEV}/config"),
        TOKEN,
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{c}");
    let (st, b) = api(
        &s,
        "POST",
        &format!("/devices/{DEV}/config"),
        TOKEN,
        json!({ "changes": [{ "name": "InternetGatewayDevice.DeviceInfo.UpTime", "value": "1" }] }),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{b}");
    let (st, b) = api(
        &s,
        "POST",
        &format!("/devices/{DEV}/config"),
        TOKEN,
        json!({ "changes": [{ "name": SSID, "value": "kantor" }] }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{b}");

    // hak akses: operator boleh mengatur satu modem, tidak boleh aturan/pengaturan
    let pw = ["kata", "sandi", "aman", "1"].join("-");
    let (st, _) = api(
        &s,
        "POST",
        "/users",
        TOKEN,
        json!({ "username": "op-uji", "password": pw, "role": "operator" }),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let (st, b) = api(
        &s,
        "POST",
        "/auth/login",
        "",
        json!({ "username": "op-uji", "password": pw }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let op = b["token"].as_str().unwrap().to_string();
    assert_eq!(
        api(&s, "GET", "/automation/rules", &op, Value::Null)
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        api(&s, "PUT", &uri, &op, json!({ "enabled": false }))
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        api(
            &s,
            "PUT",
            "/settings",
            &op,
            json!({ "autorefresh_hours": 0 })
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        api(
            &s,
            "PUT",
            &format!("/devices/{DEV}/tags"),
            &op,
            json!({ "tags": [] })
        )
        .await
        .0,
        StatusCode::OK
    );

    // workflow: berjalan bertahap, satu per jenis
    let wf = format!("/devices/{DEV}/workflows");
    let (st, b) = api(&s, "POST", &wf, TOKEN, json!({ "kind": "zte_http_wan" })).await;
    assert_eq!(st, StatusCode::OK, "{b}");
    assert_eq!(
        api(&s, "POST", &wf, TOKEN, json!({ "kind": "zte_http_wan" }))
            .await
            .0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        api(
            &s,
            "POST",
            &wf,
            TOKEN,
            json!({ "kind": "nokia_pppoe", "vlan": 100, "username": "a" })
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    a.run_workflows().await.unwrap();
    a.run_workflows().await.unwrap();
    assert_eq!(
        count(
            &s,
            d,
            "SELECT COUNT(*) FROM acs_tasks WHERE created_by = 'acs-workflow'"
        )
        .await,
        1
    );
    exec(&s, d, "UPDATE acs_tasks SET status = 'failed', fault_string = 'ditolak modem' WHERE created_by = 'acs-workflow'").await;
    a.run_workflows().await.unwrap();
    let (_, b) = api(&s, "GET", &wf, TOKEN, Value::Null).await;
    assert_eq!(b["workflows"][0]["status"], "failed", "{b}");

    bulk_and_firmware(&s, d, &a, &op).await;
    bulk_parameters(&s, d, dev).await;

    import_and_ports(&s, d, &op).await;

    // NBI: mati sampai diaktifkan admin
    async fn nbi(
        s: &Arc<AppState>,
        method: &str,
        uri: &str,
        auth: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let b = Request::builder()
            .method(method)
            .uri(format!("/nbi{uri}"))
            .header(header::AUTHORIZATION, auth);
        let body = if body.is_null() {
            Body::empty()
        } else {
            Body::from(body.to_string())
        };
        let r = router(s.clone())
            .oneshot(b.body(body).unwrap())
            .await
            .unwrap();
        let status = r.status();
        let bytes = r.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }
    assert_eq!(
        nbi(
            &s,
            "GET",
            "/devices",
            &format!("Bearer {TOKEN}"),
            Value::Null
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        api(&s, "POST", "/settings/nbi", &op, Value::Null).await.0,
        StatusCode::FORBIDDEN
    );
    let (st, b) = api(&s, "POST", "/settings/nbi", TOKEN, Value::Null).await;
    assert_eq!(st, StatusCode::OK);
    let basic = {
        use base64::Engine;
        format!(
            "Basic {}",
            base64::engine::general_purpose::STANDARD
                .encode(format!("radius:{}", b["password"].as_str().unwrap()))
        )
    };
    let wrong = format!(
        "Basic {}",
        base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            ["x", "y"].join(":")
        )
    );
    assert_eq!(
        nbi(&s, "GET", "/devices", &wrong, Value::Null).await.0,
        StatusCode::UNAUTHORIZED
    );
    // daftar izin IP: tanpa alamat asal (oneshot) ditolak saat aktif; khusus admin
    let allow = "/settings/nbi/allow";
    assert_eq!(
        api(&s, "GET", allow, &op, Value::Null).await.0,
        StatusCode::FORBIDDEN
    );
    let wide = json!({ "enabled": true, "entries": [{ "cidr": "0.0.0.0/0" }] });
    assert_eq!(
        api(&s, "PUT", allow, TOKEN, wide).await.0,
        StatusCode::BAD_REQUEST
    );
    let on = json!({ "enabled": true, "entries": [{ "cidr": "10.8.0.0/24", "note": "radius" }] });
    let (st, saved) = api(&s, "PUT", allow, TOKEN, on).await;
    assert_eq!(
        (st, &saved["enabled"]),
        (StatusCode::OK, &json!(true)),
        "{saved}"
    );
    assert_eq!(
        nbi(&s, "GET", "/devices", &basic, Value::Null).await.0,
        StatusCode::FORBIDDEN
    );
    for (peer, header, want) in [
        ("10.8.0.5", None, StatusCode::OK),
        ("10.9.0.5", None, StatusCode::FORBIDDEN),
        // lewat tunnel: header dipercaya hanya dari loopback
        ("127.0.0.1", Some("10.9.0.5"), StatusCode::FORBIDDEN),
        ("10.9.0.5", Some("10.8.0.5"), StatusCode::FORBIDDEN),
    ] {
        let mut b = Request::builder()
            .uri("/nbi/devices")
            .header(header::AUTHORIZATION, &basic);
        if let Some(h) = header {
            b = b.header("cf-connecting-ip", h);
        }
        let mut req = b.body(Body::empty()).unwrap();
        let addr: std::net::SocketAddr = format!("{peer}:5000").parse().unwrap();
        req.extensions_mut()
            .insert(axum::extract::ConnectInfo(addr));
        let r = router(s.clone()).oneshot(req).await.unwrap();
        assert_eq!(r.status(), want, "{peer} {header:?}");
    }
    let (_, seen) = api(&s, "GET", allow, TOKEN, Value::Null).await;
    assert_eq!(seen["sources"].as_array().unwrap().len(), 2, "{seen}");
    let off = json!({ "enabled": false, "entries": [] });
    assert_eq!(api(&s, "PUT", allow, TOKEN, off).await.0, StatusCode::OK);

    // query gaya Radius, termasuk VirtualParameters
    let q = "/devices?query=%7B%22VirtualParameters.softwareVersion%22%3A%22V1%22%7D";
    exec(&s, d, &format!("INSERT INTO acs_parameters (device_id, path, value, xsd_type, writable, secret, updated_at) VALUES ({dev}, 'InternetGatewayDevice.DeviceInfo.SoftwareVersion', 'V1', 'xsd:string', FALSE, FALSE, {{now}})")).await;
    let psk = ["jangan", "bocor"].join("-");
    exec(&s, d, &format!("INSERT INTO acs_parameters (device_id, path, value, xsd_type, writable, secret, updated_at) VALUES ({dev}, 'InternetGatewayDevice.LANDevice.1.WLANConfiguration.1.KeyPassphrase', '{psk}', 'xsd:string', TRUE, TRUE, {{now}})")).await;
    let (st, list) = nbi(&s, "GET", q, &basic, Value::Null).await;
    assert_eq!(st, StatusCode::OK, "{list}");
    assert_eq!(list.as_array().unwrap().len(), 1, "{list}");
    assert_eq!(list[0]["_id"], DEV);
    assert_eq!(list[0]["_deviceId"]["_SerialNumber"], "ZTEG0001");
    assert_eq!(
        list[0]["InternetGatewayDevice"]["LANDevice"]["1"]["WLANConfiguration"]["1"]["SSID"]["_value"],
        "baru"
    );
    assert_eq!(
        list[0]["VirtualParameters"]["softwareVersion"]["_value"],
        "V1"
    );
    assert_eq!(
        list[0]["VirtualParameters"]["getSerialNumber"]["_value"],
        "ZTEG0001"
    );
    assert!(!list.to_string().contains(&psk));
    let (_, one) = nbi(
        &s,
        "GET",
        "/devices?projection=_lastInform",
        &basic,
        Value::Null,
    )
    .await;
    assert!(one[0].get("InternetGatewayDevice").is_none(), "{one}");
    let uri = format!("/devices/{DEV}/tasks?timeout=3000&connection_request");
    let (st, t) = nbi(&s, "POST", &uri, &basic, json!({ "name": "setParameterValues", "parameterValues": [[SSID, "dari-radius", "xsd:string"]] })).await;
    assert_eq!(st, StatusCode::ACCEPTED, "{t}");
    let (st, _) = nbi(&s, "POST", &uri, &basic, json!({ "name": "setParameterValues", "parameterValues": [["InternetGatewayDevice.ManagementServer.URL", "http://jahat"]] })).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert_eq!(
        nbi(&s, "POST", &uri, &basic, json!({ "name": "factoryReset" }))
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let (_, list) = nbi(
        &s,
        "GET",
        &format!("/tasks?query=%7B%22device%22%3A%22{DEV}%22%7D"),
        &basic,
        Value::Null,
    )
    .await;
    let id = list
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["_id"] == t["_id"])
        .unwrap()["_id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        nbi(&s, "DELETE", &format!("/tasks/{id}"), &basic, Value::Null)
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        nbi(
            &s,
            "POST",
            &format!("/devices/{DEV}/tags/vip"),
            &basic,
            Value::Null
        )
        .await
        .0,
        StatusCode::OK
    );
    assert!(a.tags(dev).await.unwrap().contains(&"vip".to_string()));
    for empty in ["/presets", "/provisions", "/faults"] {
        assert_eq!(
            nbi(&s, "GET", empty, &basic, Value::Null).await.0,
            StatusCode::OK
        );
    }
    // tampilkan lagi: admin yang login, dengan mengetik sandinya sendiri
    let shown = b["password"].clone();
    let admin_pw = ["kata", "sandi", "admin", "uji"].join("-");
    api(
        &s,
        "POST",
        "/users",
        TOKEN,
        json!({ "username": "admin-uji", "password": admin_pw, "role": "admin" }),
    )
    .await;
    let (_, sess) = api(
        &s,
        "POST",
        "/auth/login",
        "",
        json!({ "username": "admin-uji", "password": admin_pw }),
    )
    .await;
    let admin = sess["token"].as_str().unwrap().to_string();
    let ask = |pw: &str| json!({ "password": pw });
    let url = "/settings/nbi/reveal";
    let (st, got) = api(&s, "POST", url, &admin, ask(&admin_pw)).await;
    assert_eq!(st, StatusCode::OK, "{got}");
    assert_eq!(got["password"], shown);
    assert_eq!(
        api(&s, "POST", url, TOKEN, ask(&admin_pw)).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        api(&s, "POST", url, &op, ask(&pw)).await.0,
        StatusCode::FORBIDDEN
    );
    let wrong_pw = ["bukan", "yang", "benar"].join("-");
    for _ in 0..5 {
        let (st, got) = api(&s, "POST", url, &admin, ask(&wrong_pw)).await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
        assert!(got.get("password").is_none());
    }
    assert_eq!(
        api(&s, "POST", url, &admin, ask(&admin_pw)).await.0,
        StatusCode::TOO_MANY_REQUESTS
    );
    // halaman login tidak ikut terkunci
    let again = json!({ "username": "admin-uji", "password": admin_pw });
    assert_eq!(
        api(&s, "POST", "/auth/login", "", again).await.0,
        StatusCode::OK
    );
    assert_eq!(
        api(&s, "DELETE", "/settings/nbi", TOKEN, Value::Null)
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        nbi(&s, "GET", "/devices", &basic, Value::Null).await.0,
        StatusCode::NOT_FOUND
    );

    // pengaturan
    assert_eq!(
        api(
            &s,
            "PUT",
            "/settings",
            TOKEN,
            json!({ "acs_url": "bukan url" })
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    let (st, b) = api(
        &s,
        "PUT",
        "/settings",
        TOKEN,
        json!({ "acs_url": "http://10.0.0.1:7547", "autorefresh_hours": 0 }),
    )
    .await;
    assert_eq!(
        (st, b["autorefresh_hours"].as_i64()),
        (StatusCode::OK, Some(0)),
        "{b}"
    );
    assert_eq!(a.run_autorefresh().await.unwrap(), 0);
    assert_eq!(b["connreq_behind_nat"], false, "bawaan mati");
    for on in [true, false] {
        let body = json!({ "connreq_behind_nat": on });
        let (st, b) = api(&s, "PUT", "/settings", TOKEN, body).await;
        assert_eq!((st, &b["connreq_behind_nat"]), (StatusCode::OK, &json!(on)));
        assert_eq!(s.connreq.behind_nat(), on);
    }
    assert!(
        a.delete("acs_prov_rules", rule["id"].as_i64().unwrap())
            .await
            .unwrap()
    );
}

/// Aturan remote web: cabang yang tidak ikut dibaca berkala dicari dulu, lalu dibaca ulang tiap hari.
async fn remote_web_suite(s: Arc<AppState>, d: Dialect) {
    schema::ensure(&s.pool, d).await.unwrap();
    exec(&s, d, &format!("INSERT INTO acs_devices (device_key, oui, product_class, serial_number, manufacturer, model_name, data_model, profile_key, inform_count, first_seen_at, last_inform_at) VALUES ('{DEV}', 'AABBCC', 'F670L', 'ZTEG0001', 'ZTE', 'F670L', 'tr098', 'zte-tr098', 3, {{now}}, {{now}})")).await;
    let dev = count(&s, d, "SELECT id FROM acs_devices").await;
    let a = context(&s).expect("mode mandiri");
    a.seed_once().await.unwrap();

    // Pemasangan lama (seed 2): aturan bawaan yang belum diubah dilengkapi, statusnya tetap.
    let find = |rules: Vec<salfanet_acs::automation::Rule>| {
        rules
            .into_iter()
            .find(|r| r.builtin_key.as_deref() == Some("acs_remote_web"))
            .unwrap()
    };
    let mut rule = find(a.rules().await.unwrap());
    let full = rule.def.params.len();
    rule.def.params.retain(|i| i.needs.is_empty());
    assert_eq!(rule.def.params.len(), full - 3);
    rule.enabled = true;
    a.save_rule(&rule, "uji").await.unwrap();
    a.set_setting("seed_version", "2").await.unwrap();
    a.seed_once().await.unwrap();
    let rule = find(a.rules().await.unwrap());
    assert_eq!((rule.def.params.len(), rule.enabled), (full, true));

    exec(&s, d, &format!("INSERT INTO acs_tasks (device_key, rpc, payload, payload_encrypted, status, priority, attempts, max_attempts, created_at, finished_at) VALUES ('{DEV}', 'GetParameterValues', '{{}}', FALSE, 'completed', 0, 1, 3, {{now}}, {{now}})")).await;
    let reads = "SELECT COUNT(*) FROM acs_tasks WHERE created_by = 'acs-prov'";
    let done = "UPDATE acs_tasks SET status = 'completed', finished_at = {now}";
    a.run_rules().await.unwrap();
    a.run_rules().await.unwrap();
    assert_eq!(count(&s, d, reads).await, 1, "satu baca penuh");
    assert!(
        text(
            &s,
            d,
            "SELECT payload FROM acs_tasks WHERE created_by = 'acs-prov'"
        )
        .await
        .contains("\"InternetGatewayDevice.\"")
    );
    exec(&s, d, done).await;
    a.run_rules().await.unwrap();
    assert_eq!(
        count(&s, d, reads).await,
        1,
        "tidak diulang pada minggu yang sama"
    );

    // Modem ternyata punya cabang Firewall: hanya cabang itu yang dibaca ulang, dan aturan melihat isinya.
    exec(&s, d, &format!("INSERT INTO acs_parameters (device_id, path, value, xsd_type, writable, secret, updated_at) VALUES ({dev}, 'InternetGatewayDevice.Firewall.Config', 'High', 'xsd:string', TRUE, FALSE, {{now}})")).await;
    a.run_rules().await.unwrap();
    assert_eq!(count(&s, d, reads).await, 2);
    assert!(
        text(
            &s,
            d,
            "SELECT payload FROM acs_tasks WHERE idempotency_key LIKE 'provread%'"
        )
        .await
        .contains("[\"InternetGatewayDevice.Firewall.\"]")
    );
    exec(&s, d, done).await;
    a.run_rules().await.unwrap();
    assert_eq!(count(&s, d, reads).await, 2);
    assert_eq!(
        text(&s, d, "SELECT status FROM acs_prov_state").await,
        "dry_run"
    );
}

#[tokio::test]
async fn remote_web_sqlite() {
    let dir = tempfile::tempdir().unwrap();
    let url = format!("sqlite:///{}/acs.db", dir.path().display());
    remote_web_suite(state(url, Dialect::Sqlite).await, Dialect::Sqlite).await;
}

/// Hapus modem: datanya bersih, `id` tidak pindah ke modem lain, dan modem yang sama mendapat `id` lamanya.
async fn removal_suite(s: Arc<AppState>, d: Dialect) {
    use salfanet_acs::cwmp::model::DeviceId;
    use salfanet_acs::persist::approve_device;
    schema::ensure(&s.pool, d).await.unwrap();
    let modem = |sn: &str| DeviceId {
        manufacturer: "ZTE".into(),
        oui: "RM0001".into(),
        product_class: "F670L".into(),
        serial_number: sn.into(),
    };
    let add = async |sn: &str| {
        approve_device(&s.pool, d, &modem(sn), None)
            .await
            .unwrap()
            .unwrap()
    };
    let a = add("HAPUS-A").await;
    let b = add("HAPUS-B").await;
    let key_b = modem("HAPUS-B").key();
    for id in [a, b] {
        exec(&s, d, &format!("INSERT INTO acs_parameters (device_id, path, value, xsd_type, writable, secret, updated_at) VALUES ({id}, '{SSID}', 'x', 'xsd:string', TRUE, FALSE, {{now}})")).await;
        exec(
            &s,
            d,
            &format!("INSERT INTO acs_device_tags (device_id, tag) VALUES ({id}, 'uji')"),
        )
        .await;
    }
    for key in [modem("HAPUS-A").key(), key_b.clone()] {
        let body = json!({ "device_key": key, "request": { "rpc": "GetRPCMethods" } });
        assert_eq!(
            api(&s, "POST", "/tasks", TOKEN, body).await.0,
            StatusCode::CREATED
        );
    }

    let secret = ["sandi", "petugas", "uji"].join("-");
    // Hanya admin.
    let uri = format!("/devices/{key_b}");
    assert_eq!(
        api(
            &s,
            "POST",
            "/users",
            TOKEN,
            json!({ "username": "petugas", "password": secret, "role": "operator" })
        )
        .await
        .0,
        StatusCode::CREATED
    );
    let login = json!({ "username": "petugas", "password": secret });
    let (_, session) = api(&s, "POST", "/auth/login", "", login).await;
    let op = session["token"].as_str().unwrap();
    let many = json!({ "devices": [key_b], "expect": 1, "confirm": "HAPUS" });
    assert_eq!(
        api(&s, "DELETE", &uri, op, Value::Null).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        api(&s, "POST", "/devices/delete", op, many).await.0,
        StatusCode::FORBIDDEN
    );

    let (st, r) = api(&s, "DELETE", &uri, TOKEN, Value::Null).await;
    assert_eq!(
        (st, r["removed"].as_i64()),
        (StatusCode::OK, Some(1)),
        "{r}"
    );
    assert_eq!(
        api(&s, "GET", &uri, TOKEN, Value::Null).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        api(&s, "DELETE", &uri, TOKEN, Value::Null).await.0,
        StatusCode::NOT_FOUND
    );
    for t in [
        "acs_parameters",
        "acs_device_tags",
        "acs_tasks",
        "acs_devices",
    ] {
        assert_eq!(
            count(&s, d, &format!("SELECT COUNT(*) FROM {t}")).await,
            1,
            "{t}"
        );
    }
    assert_eq!(
        count(
            &s,
            d,
            &format!("SELECT COUNT(*) FROM acs_device_events WHERE device_id = {b}")
        )
        .await,
        0
    );

    // Modem lain tidak boleh memakai id bekas; modem yang sama kembali ke id lamanya.
    let c = add("HAPUS-C").await;
    assert_ne!(c, b);
    assert_eq!(add("HAPUS-B").await, b);
    let e = add("HAPUS-D").await;
    assert!(e != a && e != b && e != c);

    // Banyak sekaligus: jumlah dan kata konfirmasi harus cocok.
    let body = |expect: i64, word: &str| json!({ "filter": { "vendor": "ZTE" }, "expect": expect, "confirm": word });
    let del = "/devices/delete";
    assert_eq!(
        api(&s, "POST", del, TOKEN, body(3, "HAPUS")).await.0,
        StatusCode::CONFLICT
    );
    assert_eq!(
        api(&s, "POST", del, TOKEN, body(4, "")).await.0,
        StatusCode::BAD_REQUEST
    );
    let (st, r) = api(&s, "POST", del, TOKEN, body(4, "HAPUS")).await;
    assert_eq!(
        (st, r["removed"].as_i64()),
        (StatusCode::OK, Some(4)),
        "{r}"
    );
    assert_eq!(count(&s, d, "SELECT COUNT(*) FROM acs_devices").await, 0);
    assert_eq!(add("HAPUS-A").await, a);

    // SQLite memakai ulang id event yang terhapus: preset tidak boleh melewatkan event sesudahnya.
    let auto = context(&s).expect("mode mandiri");
    auto.seed_once().await.unwrap();
    let event = async |id: i64| {
        exec(&s, d, &format!("INSERT INTO acs_device_events (device_id, code, command_key, at) VALUES ({id}, '0 BOOTSTRAP', '', {{now}})")).await;
    };
    for _ in 0..5 {
        event(a).await;
    }
    exec(
        &s,
        d,
        "UPDATE acs_presets SET enabled = 1, mode = 'dry_run', matched = 0",
    )
    .await;
    auto.run_presets().await.unwrap();
    let matched = "SELECT matched FROM acs_presets WHERE builtin_key = 'bootstrap'";
    assert_eq!(count(&s, d, matched).await, 1);
    assert_eq!(auto.remove_devices(&[a]).await.unwrap(), 1);
    assert_eq!(add("HAPUS-A").await, a);
    event(a).await;
    auto.run_presets().await.unwrap();
    assert_eq!(
        count(&s, d, matched).await,
        2,
        "event setelah penghapusan terlewat"
    );
    auto.run_presets().await.unwrap();
    assert_eq!(
        count(&s, d, matched).await,
        2,
        "event tidak dihitung dua kali"
    );
}

#[tokio::test]
async fn removal_sqlite() {
    let dir = tempfile::tempdir().unwrap();
    let url = format!("sqlite:///{}/acs.db", dir.path().display());
    removal_suite(state(url, Dialect::Sqlite).await, Dialect::Sqlite).await;
}

#[tokio::test]
async fn automation_sqlite() {
    let dir = tempfile::tempdir().unwrap();
    let url = format!("sqlite:///{}/acs.db", dir.path().display());
    suite(state(url, Dialect::Sqlite).await, Dialect::Sqlite).await;
}

#[tokio::test]
async fn automation_postgres_when_configured() {
    let Ok(url) = std::env::var("ACS_TEST_POSTGRES_URL") else {
        return;
    };
    let s = state(url, Dialect::Postgres).await;
    drop_all(&s).await;
    suite(s.clone(), Dialect::Postgres).await;
    drop_all(&s).await;
    remote_web_suite(s.clone(), Dialect::Postgres).await;
    drop_all(&s).await;
    removal_suite(s.clone(), Dialect::Postgres).await;
    drop_all(&s).await; // tes lain memakai database yang sama dan menghapus tabelnya sendiri
}
