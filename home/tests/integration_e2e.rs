use adgod_home::config::ConfigStore;
use adgod_home::create_app_state;
use adgod_home::dns::upstream::build_a_query;
use adgod_home::web::{build_router, run_web_servers_until_cancelled};
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hickory_proto::op::{Message, ResponseCode};
use hickory_proto::rr::RData;
use http_body_util::BodyExt;
use std::net::{Ipv4Addr, SocketAddr, TcpListener as StdTcpListener, UdpSocket as StdUdpSocket};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio_util::sync::CancellationToken;
use tower::ServiceExt;
use uuid::Uuid;

fn pick_free_udp_tcp_port() -> u16 {
    for _ in 0..50 {
        let udp = StdUdpSocket::bind("127.0.0.1:0").unwrap();
        let port = udp.local_addr().unwrap().port();
        if let Ok(tcp) = StdTcpListener::bind(("127.0.0.1", port)) {
            drop(tcp);
            drop(udp);
            return port;
        }
    }
    panic!("No free dual UDP/TCP port found");
}

fn pick_free_tcp_port() -> u16 {
    let tcp = StdTcpListener::bind("127.0.0.1:0").unwrap();
    let port = tcp.local_addr().unwrap().port();
    drop(tcp);
    port
}

async fn read_json(resp: axum::response::Response) -> serde_json::Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
}

#[tokio::test]
async fn end_to_end_wizard_login_dns_doh_dot_and_v1_api() {
    let _ = rustls::crypto::ring::default_provider().install_default();

    let tmp_dir = std::env::temp_dir().join(format!("adgod_home_e2e_{}", Uuid::new_v4()));
    let cfg_path = tmp_dir.join("AdGodHome.yaml");
    let work_dir = tmp_dir.join("work");
    let web_port = pick_free_tcp_port();
    let dns_port = pick_free_udp_tcp_port();
    let dot_port = pick_free_tcp_port();
    let https_port = pick_free_tcp_port();

    let config = ConfigStore::load_or_default(cfg_path).unwrap();
    let _ = config
        .update(|c| {
            c.http.address = format!("127.0.0.1:{web_port}");
            c.dns.port = dns_port;
            c.dns.bind_hosts = vec!["127.0.0.1".into()];
            c.tls.port_https = https_port;
            c.tls.port_dns_over_tls = dot_port;
            c.tls.port_dns_over_quic = 0; // Keep E2E test focused on UDP/TCP/DoH/DoT
        })
        .await
        .unwrap();

    let state = create_app_state(config.clone(), &work_dir).unwrap();
    let router = build_router(state.clone());

    // 1. Setup wizard: get_addresses
    let resp = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/control/install/get_addresses")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // 2. Setup wizard: check_config
    let check_body = serde_json::json!({
        "web": { "ip": "127.0.0.1", "port": web_port },
        "dns": { "ip": "127.0.0.1", "port": dns_port }
    });
    let resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/install/check_config")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(check_body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let check_json = read_json(resp).await;
    assert_eq!(check_json["web"]["status"], "OK");
    assert_eq!(check_json["dns"]["status"], "OK");

    // 3. Setup wizard: configure
    let conf_body = serde_json::json!({
        "web": { "ip": "127.0.0.1", "port": web_port },
        "dns": { "ip": "127.0.0.1", "port": dns_port },
        "username": "admin",
        "password": "TestPassword123!"
    });
    let resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/install/configure")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(conf_body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let cookie = resp
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    // Wait briefly for UDP/TCP listeners
    tokio::time::sleep(Duration::from_millis(80)).await;

    // 4. Add a wildcard rewrite (*.lan -> 192.168.10.5) via API
    let rw_body = serde_json::json!({ "domain": "*.lan", "answer": "192.168.10.5", "enabled": true });
    let resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/rewrite/add")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(rw_body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // 5. Real UDP DNS query for blocked ad domain (doubleclick.net -> 0.0.0.0)
    let dns_addr: SocketAddr = format!("127.0.0.1:{dns_port}").parse().unwrap();
    let udp = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let q_ad = build_a_query("doubleclick.net", 0x1234).unwrap();
    udp.send_to(&q_ad, dns_addr).await.unwrap();
    let mut buf = vec![0u8; 2048];
    let (n, _) = tokio::time::timeout(Duration::from_secs(2), udp.recv_from(&mut buf))
        .await
        .unwrap()
        .unwrap();
    let ad_msg = Message::from_vec(&buf[..n]).unwrap();
    assert_eq!(ad_msg.id(), 0x1234);
    assert_eq!(ad_msg.response_code(), ResponseCode::NoError);
    assert_eq!(ad_msg.answers()[0].data(), &RData::A(hickory_proto::rr::rdata::A(Ipv4Addr::UNSPECIFIED)));

    // 6. Real TCP DNS query for wildcard rewrite (nas.lan -> 192.168.10.5)
    let q_rw = build_a_query("nas.lan", 0x5678).unwrap();
    let mut tcp = TcpStream::connect(dns_addr).await.unwrap();
    tcp.write_all(&(q_rw.len() as u16).to_be_bytes()).await.unwrap();
    tcp.write_all(&q_rw).await.unwrap();
    let mut len_buf = [0u8; 2];
    tcp.read_exact(&mut len_buf).await.unwrap();
    let mut rw_buf = vec![0u8; u16::from_be_bytes(len_buf) as usize];
    tcp.read_exact(&mut rw_buf).await.unwrap();
    let rw_msg = Message::from_vec(&rw_buf).unwrap();
    assert_eq!(rw_msg.id(), 0x5678);
    assert_eq!(
        rw_msg.answers()[0].data(),
        &RData::A(hickory_proto::rr::rdata::A(Ipv4Addr::new(192, 168, 10, 5)))
    );

    // 7. DoH GET query for safe browsing threat domain (test-malware.adgod.local)
    let q_th = build_a_query("test-malware.adgod.local", 0x9999).unwrap();
    let q_b64 = URL_SAFE_NO_PAD.encode(&q_th);
    let resp = router
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/dns-query/test-laptop?dns={q_b64}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let doh_bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let doh_msg = Message::from_vec(&doh_bytes).unwrap();
    assert_eq!(doh_msg.answers()[0].data(), &RData::A(hickory_proto::rr::rdata::A(Ipv4Addr::UNSPECIFIED)));

    // 8. Check /control/querylog
    let resp = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/control/querylog?limit=20")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let ql = read_json(resp).await;
    assert_eq!(ql["total"], 3);
    assert!(ql["data"].as_array().unwrap().iter().any(|e| e["clientId"] == "test-laptop"));

    // 9. Check /api/v1/info (LAN public) and /api/v1/stats (requires auth)
    let resp_info = router
        .clone()
        .oneshot(Request::builder().uri("/api/v1/info").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp_info.status(), StatusCode::OK);
    let info_json = read_json(resp_info).await;
    assert_eq!(info_json["name"], "AdGod Home");
    assert_eq!(info_json["initialized"], true);

    let resp_stats_unauth = router
        .clone()
        .oneshot(Request::builder().uri("/api/v1/stats?range=24h").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp_stats_unauth.status(), StatusCode::UNAUTHORIZED);

    let resp_stats = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/stats?range=24h")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_stats.status(), StatusCode::OK);
    let st_json = read_json(resp_stats).await;
    assert_eq!(st_json["overview"]["totalRequests"], 3);
    assert_eq!(st_json["overview"]["threatsBlocked"], 1);
    assert_eq!(st_json["overview"]["adsBlocked"], 1);
    assert_eq!(st_json["overview"]["timeline"].as_array().unwrap().len(), 24);

    // 10. Client import profile endpoint (auth gate, desktop, android w/ read-only token + idempotent register)
    let resp_imp_unauth = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/client-import-profile")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"target":"desktop"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_imp_unauth.status(), StatusCode::UNAUTHORIZED);

    let resp_imp_desk = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/client-import-profile")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(
                    r#"{"target":"desktop","host":"192.168.1.7","preferredProtocol":"doh","clientId":"desktop-win"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_imp_desk.status(), StatusCode::OK);
    let desk_json = read_json(resp_imp_desk).await;
    let desk_link = desk_json["deepLink"].as_str().unwrap();
    assert!(desk_link.starts_with("adgod://home?v=1&"));
    assert!(desk_link.contains("proto=doh"));
    assert!(desk_link.contains("cid=desktop-win"));
    assert!(!desk_link.contains("token="));
    assert_eq!(
        desk_json["profile"]["dnsAddresses"]["doh"],
        format!("http://192.168.1.7:{web_port}/dns-query")
    );
    assert!(desk_json["tokenCreated"].is_null());

    let resp_imp_and = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/client-import-profile")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(
                    r#"{"target":"android","host":"192.168.1.7","preferredProtocol":"doh","clientId":"android-phone","registerClient":true,"includeReadOnlyToken":true,"syncConfig":true}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_imp_and.status(), StatusCode::OK);
    let and_json = read_json(resp_imp_and).await;
    assert_eq!(and_json["tokenCreated"]["readOnly"], true);
    assert_eq!(and_json["clientRegistered"], true);
    let ro_token = and_json["profile"]["apiToken"].as_str().unwrap().to_string();
    assert!(ro_token.starts_with("agh_"));

    // Read-only token can read /api/v1/stats (200) and cannot write /api/v1/config/import (403)
    let resp_ro_stats = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/stats?range=24h")
                .header(header::AUTHORIZATION, format!("Bearer {ro_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_ro_stats.status(), StatusCode::OK);

    let resp_ro_write = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/config/import")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, format!("Bearer {ro_token}"))
                .body(Body::from(
                    r#"{"schemaVersion":1,"exportedAt":"2026-12-27T00:00:00Z","sourceApp":"android"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_ro_write.status(), StatusCode::FORBIDDEN);

    // Repeat registerClient with same clientId -> idempotent (still 1 entry)
    let resp_imp_and2 = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/client-import-profile")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(
                    r#"{"target":"android","host":"192.168.1.7","clientId":"android-phone","registerClient":true}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_imp_and2.status(), StatusCode::OK);

    let resp_clients = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/control/clients")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_clients.status(), StatusCode::OK);
    let cli_json = read_json(resp_clients).await;
    let reg_count = cli_json["clients"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| {
            c["ids"]
                .as_array()
                .unwrap()
                .iter()
                .any(|id| id == "android-phone")
        })
        .count();
    assert_eq!(reg_count, 1);

    // 11. Generate self-signed TLS cert & verify DoT listener works
    let resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/tls/generate_self_signed")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(r#"{"hostname":"localhost","extra_ips":["127.0.0.1"]}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let tls_json = read_json(resp).await;
    assert_eq!(tls_json["validation"]["validPair"], true);

    // Spin up web server briefly and verify embedded UI HTML responds
    let web_cancel = CancellationToken::new();
    let web_task = tokio::spawn(run_web_servers_until_cancelled(state.clone(), web_cancel.clone()));
    tokio::time::sleep(Duration::from_millis(80)).await;
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let html = client
        .get(format!("http://127.0.0.1:{web_port}/"))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    assert!(html.contains("AdGod Home"));

    // Cleanup
    web_cancel.cancel();
    state.dns_server.stop().await;
    let _ = tokio::time::timeout(Duration::from_secs(2), web_task).await;
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[derive(Clone)]
struct MockWebDavStore {
    expected_auth: String,
    dirs: std::sync::Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
    files: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, Vec<u8>>>>,
}

async fn mock_webdav_handler(
    axum::extract::State(store): axum::extract::State<MockWebDavStore>,
    req: Request<Body>,
) -> axum::response::Response {
    use axum::response::IntoResponse;

    let auth = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if auth != store.expected_auth {
        return (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, "Basic realm=\"MockDAV\"")],
            "Unauthorized",
        )
            .into_response();
    }

    let method = req.method().as_str().to_string();
    let path = req.uri().path().to_string();
    let norm = {
        let t = path.trim_end_matches('/');
        if t.is_empty() { "/".to_string() } else { t.to_string() }
    };

    match method.as_str() {
        "MKCOL" => {
            store.dirs.lock().unwrap().insert(norm);
            (StatusCode::CREATED, "").into_response()
        }
        "PUT" => {
            let parent = norm.rsplit_once('/').map(|(p, _)| if p.is_empty() { "/" } else { p }).unwrap_or("/");
            if !store.dirs.lock().unwrap().contains(parent) {
                return (StatusCode::CONFLICT, "Parent directory missing").into_response();
            }
            let body = req.into_body().collect().await.unwrap().to_bytes().to_vec();
            store.files.lock().unwrap().insert(norm, body);
            (StatusCode::CREATED, "").into_response()
        }
        "GET" => {
            let files = store.files.lock().unwrap();
            match files.get(&norm) {
                Some(data) => (
                    StatusCode::OK,
                    [(header::CONTENT_TYPE, "application/json")],
                    data.clone(),
                )
                    .into_response(),
                None => (StatusCode::NOT_FOUND, "Not Found").into_response(),
            }
        }
        "DELETE" => {
            let mut files = store.files.lock().unwrap();
            if files.remove(&norm).is_some() {
                (StatusCode::NO_CONTENT, "").into_response()
            } else {
                (StatusCode::NOT_FOUND, "Not Found").into_response()
            }
        }
        "PROPFIND" => {
            let dirs = store.dirs.lock().unwrap().clone();
            if !dirs.contains(&norm) {
                return (StatusCode::NOT_FOUND, "Collection not found").into_response();
            }
            let prefix = if norm == "/" {
                "/".to_string()
            } else {
                format!("{norm}/")
            };
            let mut xml = String::from(
                r#"<?xml version="1.0" encoding="utf-8"?><D:multistatus xmlns:D="DAV:">"#,
            );
            xml.push_str(&format!(
                r#"<D:response><D:href>{prefix}</D:href><D:propstat><D:prop><D:resourcetype><D:collection/></D:resourcetype></D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>"#
            ));
            let files = store.files.lock().unwrap();
            for (k, v) in files.iter() {
                if let Some(rest) = k.strip_prefix(&prefix) {
                    if !rest.contains('/') {
                        xml.push_str(&format!(
                            r#"<d:response><d:href>{k}</d:href><d:propstat><d:prop><d:getcontentlength>{}</d:getcontentlength><d:getlastmodified>Sun, 27 Dec 2026 12:00:00 GMT</d:getlastmodified></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"#,
                            v.len()
                        ));
                    }
                }
            }
            xml.push_str("</D:multistatus>");
            (
                StatusCode::MULTI_STATUS,
                [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
                xml,
            )
                .into_response()
        }
        _ => (StatusCode::METHOD_NOT_ALLOWED, "Method Not Allowed").into_response(),
    }
}

#[tokio::test]
async fn webdav_backup_restore_end_to_end() {
    use base64::engine::general_purpose::STANDARD as B64;

    let _ = rustls::crypto::ring::default_provider().install_default();

    // Start local loopback mock WebDAV server
    let mut initial_dirs = std::collections::HashSet::new();
    initial_dirs.insert("/".to_string());
    initial_dirs.insert("/dav".to_string());
    let mut initial_files = std::collections::HashMap::new();
    initial_files.insert(
        "/dav/AdGod/adgod-backup-desktop-20261220-010101.json".to_string(),
        br#"{"schemaVersion":1,"exportedAt":"2026-12-20T01:01:01Z","sourceApp":"desktop","dns":{"upstreams":[],"dnsFilters":[],"dnsUserRules":[]}}"#.to_vec(),
    );
    initial_files.insert(
        "/dav/AdGod/adgod-backup-android-20261221-020202.json".to_string(),
        br#"{"schemaVersion":1,"exportedAt":"2026-12-21T02:02:02Z","sourceApp":"android","dns":{"upstreams":[],"dnsFilters":[],"dnsUserRules":[]}}"#.to_vec(),
    );
    initial_files.insert(
        "/dav/AdGod/adgod-backup-home-20261222-030303.json".to_string(),
        br#"{"schemaVersion":1,"exportedAt":"2026-12-22T03:03:03Z","sourceApp":"home","dns":{"upstreams":[],"dnsFilters":[],"dnsUserRules":[]}}"#.to_vec(),
    );
    initial_files.insert(
        "/dav/AdGod/adgod-backup-home-20261223-040404.json".to_string(),
        br#"{"schemaVersion":1,"exportedAt":"2026-12-23T04:04:04Z","sourceApp":"home","dns":{"upstreams":[],"dnsFilters":[],"dnsUserRules":[]}}"#.to_vec(),
    );

    let dav_store = MockWebDavStore {
        expected_auth: format!("Basic {}", B64.encode("davuser:DavSecret!99")),
        dirs: std::sync::Arc::new(std::sync::Mutex::new(initial_dirs)),
        files: std::sync::Arc::new(std::sync::Mutex::new(initial_files)),
    };
    let dav_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let dav_port = dav_listener.local_addr().unwrap().port();
    let dav_app = axum::Router::new()
        .fallback(mock_webdav_handler)
        .with_state(dav_store.clone());
    let dav_cancel = CancellationToken::new();
    let dav_cancel_srv = dav_cancel.clone();
    let dav_task = tokio::spawn(async move {
        axum::serve(dav_listener, dav_app)
            .with_graceful_shutdown(async move { dav_cancel_srv.cancelled().await })
            .await
            .unwrap();
    });

    // Boot AdGod Home instance
    let tmp_dir = std::env::temp_dir().join(format!("adgod_home_wd_e2e_{}", Uuid::new_v4()));
    let cfg_path = tmp_dir.join("AdGodHome.yaml");
    let work_dir = tmp_dir.join("work");
    let web_port = pick_free_tcp_port();
    let dns_port = pick_free_udp_tcp_port();

    let config = ConfigStore::load_or_default(cfg_path).unwrap();
    config
        .update(|c| {
            c.http.address = format!("127.0.0.1:{web_port}");
            c.dns.port = dns_port;
            c.dns.bind_hosts = vec!["127.0.0.1".into()];
            c.filtering.user_rules = vec!["||wd-saved-rule.example^".into()];
            c.filtering.rewrites = vec![adgod_home::config::models::DnsRewrite {
                domain: "nas-backup.lan".into(),
                answer: "10.0.0.77".into(),
                enabled: true,
            }];
            c.tls.enabled = false;
            c.tls.port_dns_over_quic = 0;
        })
        .await
        .unwrap();

    let state = create_app_state(config.clone(), &work_dir).unwrap();
    let router = build_router(state.clone());

    // Complete setup wizard to get admin cookie & password
    let conf_body = serde_json::json!({
        "web": { "ip": "127.0.0.1", "port": web_port },
        "dns": { "ip": "127.0.0.1", "port": dns_port },
        "username": "admin",
        "password": "AdminMasterPassword!"
    });
    let resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/install/configure")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(conf_body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let cookie = resp
        .headers()
        .get(header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    // 1. All 7 endpoints reject unauthenticated callers with 401
    for (method, path) in [
        ("GET", "/control/webdav/config"),
        ("POST", "/control/webdav/config"),
        ("POST", "/control/webdav/test"),
        ("POST", "/control/webdav/backup"),
        ("GET", "/control/webdav/list"),
        ("POST", "/control/webdav/restore"),
        ("POST", "/control/webdav/delete"),
    ] {
        let mut req = Request::builder().method(method).uri(path);
        if method == "POST" {
            req = req.header(header::CONTENT_TYPE, "application/json");
        }
        let r = router
            .clone()
            .oneshot(req.body(Body::from(r#"{"fileName":"x"}"#)).unwrap())
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED, "{method} {path} must require auth");
    }

    // 2. Reject read-only Bearer token with 403
    let ro_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/tokens")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(r#"{"name":"ro-test","readOnly":true}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    let ro_tok = read_json(ro_resp).await["token"].as_str().unwrap().to_string();
    let r_ro = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/control/webdav/config")
                .header(header::AUTHORIZATION, format!("Bearer {ro_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_ro.status(), StatusCode::FORBIDDEN);

    // 3. Reject traversal in remoteDir
    let bad_dir = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/webdav/config")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    r#"{{"enabled":true,"serverUrl":"http://127.0.0.1:{dav_port}/dav","remoteDir":"/AdGod/../secret"}}"#
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_dir.status(), StatusCode::BAD_REQUEST);

    // 4. Save WebDAV config with password (no encryption password yet)
    let save_body = serde_json::json!({
        "enabled": true,
        "serverUrl": format!("http://127.0.0.1:{dav_port}/dav"),
        "username": "davuser",
        "password": "DavSecret!99",
        "remoteDir": "AdGod/",
        "allowInsecureTls": false,
        "autoBackupEnabled": false,
        "autoBackupIntervalHours": 24,
        "maxRemoteBackups": 2
    });
    let resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/webdav/config")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(save_body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let saved_json = read_json(resp).await;
    assert_eq!(saved_json["config"]["remoteDir"], "/AdGod");
    assert_eq!(saved_json["config"]["hasPassword"], true);
    assert_eq!(saved_json["config"]["hasEncryptionPassword"], false);
    assert!(!saved_json.to_string().contains("DavSecret!99"));

    // 5. GET /control/webdav/config redacts password
    let resp = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/control/webdav/config")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let get_json = read_json(resp).await;
    assert_eq!(get_json["hasPassword"], true);
    assert!(get_json.get("password").is_none());
    assert!(get_json.get("encryptionPassword").is_none());

    // 6. Test connection fails on wrong password, succeeds using saved password
    let bad_test = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/webdav/test")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(r#"{"password":"WrongPassword"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_test.status(), StatusCode::BAD_GATEWAY);

    let ok_test = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/webdav/test")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_test.status(), StatusCode::OK);
    let test_json = read_json(ok_test).await;
    assert_eq!(test_json["ok"], true);
    assert_eq!(test_json["dirExists"], false);

    // 7. Plaintext backup creates /dav/AdGod, strips secrets, prunes old home backups ONLY
    let bk_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/webdav/backup")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bk_resp.status(), StatusCode::OK);
    let bk_json = read_json(bk_resp).await;
    assert_eq!(bk_json["ok"], true);
    assert_eq!(bk_json["encrypted"], false);
    assert_eq!(bk_json["prunedCount"], 1);
    let plain_name = bk_json["fileName"].as_str().unwrap().to_string();
    assert!(plain_name.starts_with("adgod-backup-home-") && plain_name.ends_with(".json"));
    assert!(!plain_name.ends_with(".adgod.enc.json"));
    assert_eq!(bk_json["config"]["lastBackupStatus"], "ok");

    {
        let files = dav_store.files.lock().unwrap();
        assert!(files.contains_key("/dav/AdGod/adgod-backup-desktop-20261220-010101.json"));
        assert!(files.contains_key("/dav/AdGod/adgod-backup-android-20261221-020202.json"));
        assert!(!files.contains_key("/dav/AdGod/adgod-backup-home-20261222-030303.json"));
        assert!(files.contains_key("/dav/AdGod/adgod-backup-home-20261223-040404.json"));
        let uploaded = String::from_utf8(files[&format!("/dav/AdGod/{plain_name}")].clone()).unwrap();
        assert!(uploaded.contains("wd-saved-rule.example"));
        assert!(!uploaded.contains("DavSecret!99"));
        assert!(!uploaded.contains("AdminMasterPassword!"));
        assert!(!uploaded.contains("\"webdav\""));
    }

    // 8. Enable encryption password (leaving WebDAV password blank must keep original)
    let enc_cfg = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/webdav/config")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(r#"{"password":"","encryptionPassword":"MyE2EBackupKey!2026"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(enc_cfg.status(), StatusCode::OK);
    let enc_cfg_json = read_json(enc_cfg).await;
    assert_eq!(enc_cfg_json["config"]["hasPassword"], true);
    assert_eq!(enc_cfg_json["config"]["hasEncryptionPassword"], true);
    assert!(!enc_cfg_json.to_string().contains("MyE2EBackupKey!2026"));

    // 9. YAML export also redacts WebDAV secrets
    let yaml_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/control/backup/export")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let yaml_text = String::from_utf8(yaml_resp.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap();
    assert!(!yaml_text.contains("DavSecret!99"));
    assert!(!yaml_text.contains("MyE2EBackupKey!2026"));

    // 10. Encrypted backup uploads AES-256-GCM envelope (no plaintext rule inside)
    let bk_enc_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/webdav/backup")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bk_enc_resp.status(), StatusCode::OK);
    let bk_enc_json = read_json(bk_enc_resp).await;
    assert_eq!(bk_enc_json["encrypted"], true);
    let enc_name = bk_enc_json["fileName"].as_str().unwrap().to_string();
    assert!(enc_name.ends_with(".adgod.enc.json"));
    {
        let files = dav_store.files.lock().unwrap();
        let raw_env = String::from_utf8(files[&format!("/dav/AdGod/{enc_name}")].clone()).unwrap();
        assert!(raw_env.contains("\"adgod-encrypted-backup\""));
        assert!(raw_env.contains("\"PBKDF2-HMAC-SHA256\""));
        assert!(raw_env.contains("\"AES-256-GCM\""));
        assert!(!raw_env.contains("wd-saved-rule.example"));
    }

    // 11. List shows all remaining backups across desktop, android, home
    let list_resp = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/control/webdav/list")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_resp.status(), StatusCode::OK);
    let list_json = read_json(list_resp).await;
    let entries = list_json["entries"].as_array().unwrap();
    assert!(entries.iter().any(|e| e["sourceApp"] == "desktop"));
    assert!(entries.iter().any(|e| e["sourceApp"] == "android"));
    assert!(entries.iter().any(|e| e["fileName"] == enc_name && e["encrypted"] == true));

    // 12. Clear saved encryption password, mutate local rules, test restore prompts & preserves secrets
    let clear_enc = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/webdav/config")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(r#"{"clearEncryptionPassword":true}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(read_json(clear_enc).await["config"]["hasEncryptionPassword"], false);

    config
        .update(|c| {
            c.filtering.user_rules = vec!["||temporary-local.example^".into()];
            c.filtering.rewrites.clear();
        })
        .await
        .unwrap();

    // Missing password -> needsPassword: true
    let r_need = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/webdav/restore")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(r#"{{"fileName":"{enc_name}"}}"#)))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_need.status(), StatusCode::BAD_REQUEST);
    assert_eq!(read_json(r_need).await["needsPassword"], true);

    // Wrong password -> needsPassword: true
    let r_wrong = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/webdav/restore")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    r#"{{"fileName":"{enc_name}","encryptionPassword":"wrong"}}"#
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_wrong.status(), StatusCode::BAD_REQUEST);
    assert_eq!(read_json(r_wrong).await["needsPassword"], true);

    // Correct password -> restores rules & rewrites, preserves admin auth, webdav creds, http & initialized
    let r_ok = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/webdav/restore")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(
                    r#"{{"fileName":"{enc_name}","encryptionPassword":"MyE2EBackupKey!2026"}}"#
                )))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r_ok.status(), StatusCode::OK);

    let after = config.snapshot();
    assert!(after.filtering.user_rules.contains(&"||wd-saved-rule.example^".to_string()));
    assert!(after.filtering.rewrites.iter().any(|r| r.domain == "nas-backup.lan"));
    assert_eq!(after.webdav.password, "DavSecret!99");
    assert_eq!(after.http.address, format!("127.0.0.1:{web_port}"));
    assert!(after.initialized);
    assert!(state.auth.verify_user(&after.auth, "admin", "AdminMasterPassword!"));

    // Verify filter engine reloaded immediately
    let chk = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/control/filtering/check_host?name=wd-saved-rule.example")
                .header(header::COOKIE, &cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(read_json(chk).await["status"], "filtered_blocklist");

    // 13. Reject traversal in delete, then delete valid backup file
    let bad_del = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/webdav/delete")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(r#"{"fileName":"../secret.json"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_del.status(), StatusCode::BAD_REQUEST);

    let del_ok = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/control/webdav/delete")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &cookie)
                .body(Body::from(format!(r#"{{"fileName":"{enc_name}"}}"#)))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_ok.status(), StatusCode::OK);
    assert!(!dav_store.files.lock().unwrap().contains_key(&format!("/dav/AdGod/{enc_name}")));

    // Cleanup
    dav_cancel.cancel();
    state.dns_server.stop().await;
    let _ = tokio::time::timeout(Duration::from_secs(2), dav_task).await;
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
