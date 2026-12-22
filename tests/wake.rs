//! Tugas dari web memanggil modem dan workflow selesai dalam satu sesi. Modem tiruan memakai jalur
//! nyata: HTTP Digest untuk Connection Request, lalu `WorkSource` seperti sesi CWMP.
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use salfanet_acs::automation::{Automation, ServerVars, install_hooks};
use salfanet_acs::config::Config;
use salfanet_acs::connreq::{ConnReq, CrConfig};
use salfanet_acs::crypto::FieldCipher;
use salfanet_acs::cwmp::model::{AcsRequest, Response};
use salfanet_acs::cwmp::session::{Outcome, WorkSource};
use salfanet_acs::persist::Dialect;
use salfanet_acs::tasks::{NewTask, TaskQueue};
use salfanet_acs::{db, schema};
use sqlx::AssertSqlSafe;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const DEV: &str = "AABBCC-HG6145F3-UJI1";

/// Pendengar Connection Request yang hanya menerima nama pengguna `accept`.
async fn modem(accept: &'static str) -> (u16, Arc<AtomicUsize>) {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    let hits = Arc::new(AtomicUsize::new(0));
    let h = hits.clone();
    tokio::spawn(async move {
        while let Ok((mut s, _)) = l.accept().await {
            let mut b = [0u8; 2048];
            let n = s.read(&mut b).await.unwrap_or(0);
            let ok =
                String::from_utf8_lossy(&b[..n]).contains(&format!("Digest username=\"{accept}\""));
            let head = if ok {
                h.fetch_add(1, Ordering::SeqCst);
                "HTTP/1.1 200 OK\r\n\r\n"
            } else {
                "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Digest realm=\"cpe\", nonce=\"n\", qop=\"auth\"\r\n\r\n"
            };
            let _ = s.write_all(head.as_bytes()).await;
        }
    });
    (port, hits)
}

async fn setup(port: u16) -> (Arc<Automation>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let url = format!("sqlite:///{}/acs.db", dir.path().display());
    let key = ["kunci", "uji", "panggil"].join("-");
    let cfg = Config::from_lookup(|k| match k {
        "ACS_INTERNAL_TOKEN" => Some("test-token-0123456789abcdef".into()),
        "DATABASE_URL" => Some(url.clone()),
        "ACS_AUTO_SCHEMA" => Some("1".into()),
        _ => None,
    })
    .unwrap();
    let pool = db::connect(&cfg).await.unwrap();
    let d = Dialect::Sqlite;
    schema::ensure(&pool, d).await.unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "INSERT INTO acs_devices (id, device_key, oui, product_class, serial_number, manufacturer, data_model, last_ip, conn_req_url, inform_count, first_seen_at, last_inform_at) \
         VALUES (9001, '{DEV}', 'AABBCC', 'HG6145F3', 'UJI1', 'FiberHome', 'tr098', '127.0.0.1', 'http://127.0.0.1:{port}/0', 1, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)"
    )))
    .execute(&pool)
    .await
    .unwrap();
    let cipher = Some(FieldCipher::from_secret(&key));
    let auto = Arc::new(Automation {
        pool: pool.clone(),
        d,
        cipher: cipher.clone(),
        tasks: Arc::new(TaskQueue::new(pool, d, cipher.clone())),
        server: ServerVars::default(),
    });
    let cr = CrConfig {
        username: String::new(),
        password: String::new(),
        allow: vec![],
        deny: vec![],
        require_peer_match: true,
        timeout: Duration::from_secs(2),
        min_interval: Duration::from_millis(50),
        own_addrs: vec![],
        allow_loopback: true,
    };
    install_hooks(&auto, Arc::new(ConnReq::new(Some(cr)).with_managed(cipher)));
    (auto, dir)
}

fn task(by: &str) -> NewTask {
    NewTask {
        device_key: DEV.into(),
        request: AcsRequest::Reboot {
            command_key: "uji".into(),
        },
        priority: 0,
        expires_in_secs: None,
        max_attempts: None,
        idempotency_key: None,
        created_by: Some(by.into()),
    }
}

/// Satu sesi modem: jalankan semua yang antre dan kembalikan nama RPC-nya.
async fn session(q: &TaskQueue) -> Vec<&'static str> {
    let mut done = vec![];
    while let Some((id, req)) = q.next(DEV).await {
        done.push(req.name());
        let r = match req {
            AcsRequest::SetParameterValues { .. } => Response::SetParameterValues { status: 0 },
            AcsRequest::AddObject { .. } => Response::AddObject {
                instance: 1,
                status: 0,
            },
            AcsRequest::GetParameterValues { .. } => {
                Response::GetParameterValues { params: vec![] }
            }
            _ => Response::Reboot,
        };
        q.complete(DEV, id, Outcome::Response(r)).await;
        assert!(done.len() < 60, "sesi tidak berakhir");
    }
    done
}

#[tokio::test]
async fn web_task_calls_the_modem() {
    let (port, hits) = modem("acs").await;
    let (a, _dir) = setup(port).await;
    // Nama pengguna dikenal, kata sandinya disembunyikan modem.
    let user = [(
        "InternetGatewayDevice.ManagementServer.ConnectionRequestUsername",
        "pabrik",
    )]
    .map(|(n, v)| salfanet_acs::cwmp::model::ParamValue {
        name: n.into(),
        value: v.into(),
        xsd_type: "string".into(),
    });
    salfanet_acs::connreq::learn_from_params(9001, &user);

    // Tugas latar tidak memanggil modem.
    a.tasks.create(task("acs-auto")).await.unwrap();
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert_eq!(hits.load(Ordering::SeqCst), 0);
    session(&a.tasks).await;

    a.tasks.create(task("admin")).await.unwrap();
    for _ in 0..40 {
        if hits.load(Ordering::SeqCst) > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(a.tasks.wakes.get(DEV).unwrap().status, "sent");
    assert_eq!(session(&a.tasks).await, ["Reboot"]);
    assert_eq!(a.tasks.waiting(DEV).await.unwrap(), (0, 0));
}

#[tokio::test]
async fn unknown_account_is_replaced_once() {
    let (port, hits) = modem("bukan-siapa-siapa").await;
    let (a, _dir) = setup(port).await;
    salfanet_acs::connreq::learn_from_params(
        9001,
        &[salfanet_acs::cwmp::model::ParamValue {
            name: "InternetGatewayDevice.ManagementServer.ConnectionRequestUsername".into(),
            value: "pabrik".into(),
            xsd_type: "string".into(),
        }],
    );
    a.tasks.create(task("admin")).await.unwrap();
    tokio::time::sleep(Duration::from_millis(900)).await;
    assert_eq!(hits.load(Ordering::SeqCst), 0);
    assert_eq!(a.tasks.wakes.get(DEV).unwrap().status, "cred_pending");
    // Akun dipasang lebih dulu, baru perintah teknisi.
    assert_eq!(session(&a.tasks).await, ["SetParameterValues", "Reboot"]);
    a.tasks.create(task("admin")).await.unwrap();
    tokio::time::sleep(Duration::from_millis(900)).await;
    assert_eq!(session(&a.tasks).await, ["Reboot"]);
}

#[tokio::test]
async fn workflow_steps_continue_inside_the_session() {
    let (port, _) = modem("acs").await;
    let (a, _dir) = setup(port).await;
    let args = Default::default();
    a.create_workflow(9001, "fh_acl_rules", &args, None, "admin", false)
        .await
        .unwrap()
        .unwrap();
    // Langkah pertama sudah ada tanpa menunggu putaran, dan sesi terus berjalan sampai workflow berhenti.
    let ran = session(&a.tasks).await;
    assert!(!ran.is_empty());
    let w = a.workflows_of(9001).await.unwrap();
    assert_ne!(w[0]["status"], "running", "{w:?} {ran:?}");
}

/// WAN tetap jadi walau modem menolak satu pelengkap, dan yang ditolak disebut di hasil akhir.
#[tokio::test]
async fn rejected_extra_does_not_fail_the_wan() {
    use salfanet_acs::cwmp::model::{Fault, ParamValue};
    const WAN: &str = "InternetGatewayDevice.WANDevice.1.WANConnectionDevice.";
    let (port, _) = modem("acs").await;
    let (a, _dir) = setup(port).await;
    let pv = |n: &str, v: &str, t: &str| ParamValue {
        name: format!("{WAN}{n}"),
        value: v.into(),
        xsd_type: t.into(),
    };
    let mut have = vec![pv("1.WANIPConnection.1.Name", "1_TR069_R_VID_10", "string")];
    a.tasks
        .create(NewTask {
            request: AcsRequest::GetParameterValues {
                names: vec![WAN.into()],
            },
            ..task("admin")
        })
        .await
        .unwrap();
    let args: salfanet_acs::workflows::Args = serde_json::from_value(serde_json::json!({
        "vlan": 30, "mode": "dhcp",
        "wan": { "service": "INTERNET", "priority": 5, "mtu": 1400 }
    }))
    .unwrap();
    let mut started = false;
    let mut sent = vec![];
    while let Some((id, req)) = a.tasks.next(DEV).await {
        let out = match req {
            AcsRequest::GetParameterValues { names } => {
                Outcome::Response(Response::GetParameterValues {
                    params: have
                        .iter()
                        .filter(|p| names.iter().any(|n| p.name.starts_with(n.as_str())))
                        .cloned()
                        .collect(),
                })
            }
            AcsRequest::AddObject { object, .. } if object == WAN => {
                have.push(pv("2.WANIPConnectionNumberOfEntries", "0", "unsignedInt"));
                Outcome::Response(Response::AddObject {
                    instance: 2,
                    status: 0,
                })
            }
            AcsRequest::AddObject { .. } => {
                let c = "2.WANIPConnection.1.";
                for (l, v, t) in [
                    ("Enable", "0", "xsd:boolean"),
                    ("ConnectionType", "", "xsd:string"),
                    ("NATEnabled", "0", "xsd:boolean"),
                    ("X_HW_VLAN", "0", "xsd:unsignedInt"),
                    ("X_HW_VlanEnable", "0", "xsd:unsignedInt"),
                    ("X_HW_PRI", "0", "xsd:unsignedInt"),
                    ("MaxMTUSize", "1500", "xsd:unsignedInt"),
                ] {
                    have.push(pv(&format!("{c}{l}"), v, t));
                }
                Outcome::Response(Response::AddObject {
                    instance: 1,
                    status: 0,
                })
            }
            AcsRequest::SetParameterValues { params, .. } => {
                if params.iter().any(|p| p.name.ends_with("X_HW_PRI")) {
                    Outcome::Fault(Fault::new(9007, "nilai ditolak"))
                } else {
                    for p in params {
                        sent.push((p.name.clone(), p.value.clone(), p.xsd_type.clone()));
                        have.iter_mut().find(|h| h.name == p.name).unwrap().value = p.value;
                    }
                    Outcome::Response(Response::SetParameterValues { status: 0 })
                }
            }
            other => panic!("{other:?}"),
        };
        a.tasks.complete(DEV, id, out).await;
        if !started {
            started = true;
            a.create_workflow(9001, "add_wan", &args, None, "admin", false)
                .await
                .unwrap();
        }
    }
    let w = a.workflows_of(9001).await.unwrap();
    assert_eq!(w[0]["status"], "done", "{w:?}");
    let note = w[0]["note"].as_str().unwrap();
    assert!(note.contains("prioritas 802.1p ditolak modem"), "{note}");
    assert!(!note.contains("MTU"), "{note}");
    // Saklar yang ternyata bertipe angka dikirim sebagai angka.
    let c = format!("{WAN}2.WANIPConnection.1.");
    let has = |l: &str, v: &str, t: &str| {
        sent.contains(&(format!("{c}{l}"), v.to_string(), t.to_string()))
    };
    assert!(has("X_HW_VlanEnable", "1", "unsignedInt"), "{sent:?}");
    assert!(has("MaxMTUSize", "1400", "unsignedInt"), "{sent:?}");
}
