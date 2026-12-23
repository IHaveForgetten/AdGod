use crate::engine::company_db::lookup_company_owned;
use crate::proxy::ca::CertificateAuthority;
use crate::proxy::handler::{handle_http_request, BoxBody, ProxyContext};
use crate::proxy::outbound::connect_tcp_for_host;
use crate::proxy::process_lookup::ProcessLookup;
use crate::telemetry::log_bus::{FilterLogEvent, LogStatus};
use crate::telemetry::sqlite::StatKind;
use bytes::Bytes;
use http_body_util::Full;
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use std::convert::Infallible;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex as AsyncMutex;
use tokio::task::JoinHandle;
use tokio_rustls::LazyConfigAcceptor;
use tokio_util::sync::CancellationToken;

struct RunningListener {
    addr: SocketAddr,
    cancel: CancellationToken,
    handle: JoinHandle<()>,
}

#[derive(Clone)]
pub struct ProxyServer {
    ctx: ProxyContext,
    ca: CertificateAuthority,
    proc_lookup: ProcessLookup,
    running: Arc<AsyncMutex<Option<RunningListener>>>,
    stop_token: Arc<RwLock<CancellationToken>>,
}

impl ProxyServer {
    pub fn new(ctx: ProxyContext, ca: CertificateAuthority) -> Self {
        Self {
            ctx,
            ca,
            proc_lookup: ProcessLookup::new(),
            running: Arc::new(AsyncMutex::new(None)),
            stop_token: Arc::new(RwLock::new(CancellationToken::new())),
        }
    }

    pub fn stop(&self) {
        if let Ok(guard) = self.stop_token.read() {
            guard.cancel();
        }
    }

    pub async fn ensure_started(&self, host: String, port: u16) -> Result<(), String> {
        let addr: SocketAddr = format!("{host}:{port}")
            .parse()
            .map_err(|e| format!("Invalid proxy address {host}:{port}: {e}"))?;

        let mut slot = self.running.lock().await;
        if let Some(cur) = slot.as_ref() {
            if cur.addr == addr && !cur.handle.is_finished() && !cur.cancel.is_cancelled() {
                return Ok(());
            }
        }

        if let Some(prev) = slot.take() {
            prev.cancel.cancel();
            let _ = tokio::time::timeout(Duration::from_secs(2), prev.handle).await;
        }

        let mut last_err = None;
        let mut bound_listener = None;
        for attempt in 0..5 {
            match TcpListener::bind(addr).await {
                Ok(l) => {
                    bound_listener = Some(l);
                    break;
                }
                Err(e) => {
                    last_err = Some(e);
                    if attempt < 4 {
                        tokio::time::sleep(Duration::from_millis(50)).await;
                    }
                }
            }
        }
        let listener = bound_listener.ok_or_else(|| {
            format!(
                "Failed to bind proxy on {addr}: {}",
                last_err.map(|e| e.to_string()).unwrap_or_default()
            )
        })?;

        let token = CancellationToken::new();
        if let Ok(mut guard) = self.stop_token.write() {
            *guard = token.clone();
        }

        let server = self.clone();
        let tok_loop = token.clone();
        let handle = tokio::spawn(async move {
            tracing::info!("AdGod HTTP/HTTPS proxy listening on {addr}");
            loop {
                tokio::select! {
                    _ = tok_loop.cancelled() => {
                        tracing::info!("AdGod proxy stopped on {addr}");
                        break;
                    }
                    res = listener.accept() => {
                        match res {
                            Ok((stream, peer_addr)) => {
                                let srv = server.clone();
                                tokio::spawn(async move {
                                    srv.handle_client(stream, peer_addr, port).await;
                                });
                            }
                            Err(e) => {
                                tracing::warn!("Proxy accept error: {e}");
                            }
                        }
                    }
                }
            }
        });

        *slot = Some(RunningListener {
            addr,
            cancel: token,
            handle,
        });
        Ok(())
    }

    pub async fn start(&self, host: String, port: u16) -> Result<(), String> {
        self.ensure_started(host, port).await
    }

    async fn handle_client(&self, stream: TcpStream, peer_addr: SocketAddr, proxy_port: u16) {
        let mut first = [0u8; 1];
        if let Ok(Ok(1)) = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            stream.peek(&mut first),
        )
        .await
        {
            if first[0] == 0x05 {
                self.handle_socks5_client(stream, peer_addr, proxy_port).await;
                return;
            }
        }

        let proc_info = self.proc_lookup.lookup(peer_addr);
        let io = TokioIo::new(stream);
        let srv = self.clone();

        let service = service_fn(move |req: Request<Incoming>| {
            let srv = srv.clone();
            let proc_info = proc_info.clone();
            async move {
                if req.method() == Method::CONNECT {
                    Ok::<_, Infallible>(srv.handle_connect(req, proc_info, proxy_port).await)
                } else {
                    Ok::<_, Infallible>(
                        handle_http_request(srv.ctx.clone(), req, "http", None, proc_info).await,
                    )
                }
            }
        });

        let _ = http1::Builder::new()
            .preserve_header_case(true)
            .title_case_headers(true)
            .serve_connection(io, service)
            .with_upgrades()
            .await;
    }

    async fn handle_socks5_client(&self, mut stream: TcpStream, peer_addr: SocketAddr, proxy_port: u16) {
        let start = Instant::now();
        let proc_info = self.proc_lookup.lookup(peer_addr);

        // RFC 1928 Greeting
        let mut hdr = [0u8; 2];
        if stream.read_exact(&mut hdr).await.is_err() || hdr[0] != 0x05 {
            return;
        }
        let mut methods = vec![0u8; hdr[1] as usize];
        if stream.read_exact(&mut methods).await.is_err() {
            return;
        }
        // Respond NO_AUTH (0x00)
        if stream.write_all(&[0x05, 0x00]).await.is_err() {
            return;
        }

        // Request header: VER, CMD, RSV, ATYP
        let mut req_hdr = [0u8; 4];
        if stream.read_exact(&mut req_hdr).await.is_err() || req_hdr[0] != 0x05 || req_hdr[1] != 0x01 {
            let _ = stream.write_all(&[0x05, 0x07, 0x00, 0x01, 0, 0, 0, 0, 0, 0]).await;
            return;
        }
        let target_host = match req_hdr[3] {
            0x01 => {
                let mut ip = [0u8; 4];
                if stream.read_exact(&mut ip).await.is_err() {
                    return;
                }
                Ipv4Addr::from(ip).to_string()
            }
            0x03 => {
                let mut len = [0u8; 1];
                if stream.read_exact(&mut len).await.is_err() {
                    return;
                }
                let mut dom = vec![0u8; len[0] as usize];
                if stream.read_exact(&mut dom).await.is_err() {
                    return;
                }
                String::from_utf8_lossy(&dom).to_string()
            }
            0x04 => {
                let mut ip = [0u8; 16];
                if stream.read_exact(&mut ip).await.is_err() {
                    return;
                }
                Ipv6Addr::from(ip).to_string()
            }
            _ => {
                let _ = stream.write_all(&[0x05, 0x08, 0x00, 0x01, 0, 0, 0, 0, 0, 0]).await;
                return;
            }
        };
        let mut port_buf = [0u8; 2];
        if stream.read_exact(&mut port_buf).await.is_err() {
            return;
        }
        let target_port = u16::from_be_bytes(port_buf);

        // Self-loop guard
        if (target_host == "127.0.0.1" || target_host.eq_ignore_ascii_case("localhost"))
            && target_port == proxy_port
        {
            let _ = stream.write_all(&[0x05, 0x02, 0x00, 0x01, 0, 0, 0, 0, 0, 0]).await;
            return;
        }

        let (filter_traffic, _) = self.ctx.app_filtering_flags(&proc_info);
        let cfg = self.ctx.settings.read().map(|g| g.clone()).unwrap_or_default();
        let (company, category) = lookup_company_owned(&target_host);

        if cfg.protection_enabled && filter_traffic {
            if let Some(rule) = self.ctx.dns.is_domain_blocked(&target_host) {
                self.ctx.record_app_seen(&proc_info, true);
                self.ctx.log_bus.push(FilterLogEvent::new(
                    "SOCKS5",
                    "CONNECT",
                    format!("socks5://{target_host}:{target_port}"),
                    &target_host,
                    "tunnel",
                    LogStatus::Blocked,
                    None,
                    &proc_info.exe_name,
                    &company,
                    &category,
                    Some(rule),
                    Some("DNS 过滤列表".into()),
                    vec![],
                    2_048,
                    start.elapsed().as_millis() as u64,
                ));
                self.ctx.stats_db.record(
                    StatKind::DnsBlocked,
                    &company,
                    &category,
                    &proc_info.exe_name,
                    &proc_info.exe_path,
                    &target_host,
                    2_048,
                );
                let _ = stream.write_all(&[0x05, 0x02, 0x00, 0x01, 0, 0, 0, 0, 0, 0]).await;
                return;
            }
        }

        let (mut upstream, used_proxy) = match connect_tcp_for_host(&target_host, target_port, &cfg).await {
            Ok(pair) => pair,
            Err(_) => {
                let _ = stream.write_all(&[0x05, 0x05, 0x00, 0x01, 0, 0, 0, 0, 0, 0]).await;
                return;
            }
        };

        if stream.write_all(&[0x05, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0]).await.is_err() {
            return;
        }

        self.ctx.record_app_seen(&proc_info, false);
        self.ctx.log_bus.push(FilterLogEvent::new(
            "SOCKS5",
            "CONNECT",
            format!("socks5://{target_host}:{target_port}"),
            &target_host,
            "tunnel",
            LogStatus::Allowed,
            None,
            &proc_info.exe_name,
            &company,
            &category,
            None,
            Some(if used_proxy { "链式上游代理" } else { "直连隧道" }.into()),
            if used_proxy { vec!["Via Proxy".into()] } else { vec![] },
            0,
            start.elapsed().as_millis() as u64,
        ));
        let _ = tokio::io::copy_bidirectional(&mut stream, &mut upstream).await;
    }

    async fn handle_connect(
        &self,
        req: Request<Incoming>,
        proc_info: crate::proxy::process_lookup::ProcessInfo,
        proxy_port: u16,
    ) -> Response<BoxBody> {
        let start = Instant::now();
        let authority = req.uri().authority().map(|a| a.to_string()).unwrap_or_default();
        let (target_host, target_port) = split_host_port(&authority, 443);

        if target_host.is_empty() {
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(Full::new(Bytes::from_static(b"Missing CONNECT authority")))
                .unwrap();
        }

        // Loop protection: refuse proxying back into AdGod itself
        if (target_host == "127.0.0.1" || target_host.eq_ignore_ascii_case("localhost"))
            && target_port == proxy_port
        {
            return Response::builder()
                .status(StatusCode::FORBIDDEN)
                .body(Full::new(Bytes::from_static(b"Proxy loop prevented")))
                .unwrap();
        }

        let (filter_traffic, filter_https) = self.ctx.app_filtering_flags(&proc_info);
        let cfg = self.ctx.settings.read().map(|g| g.clone()).unwrap_or_default();
        let protection_on = cfg.protection_enabled && filter_traffic;
        let (company, category) = lookup_company_owned(&target_host);

        let should_mitm = protection_on
            && filter_https
            && target_port == 443
            && self.ca.is_installed()
            && !self.ctx.should_exclude_https(&target_host)
            && !self.ctx.adblock.is_domain_allowlisted(&target_host, &target_host);

        // If not doing MITM, still allow domain-level blocking when protection is enabled
        if !should_mitm && protection_on {
            if let Some(rule) = self.ctx.dns.is_domain_blocked(&target_host) {
                self.ctx.record_app_seen(&proc_info, true);
                self.ctx.log_bus.push(FilterLogEvent::new(
                    "HTTPS",
                    "CONNECT",
                    format!("https://{authority}"),
                    &target_host,
                    "tunnel",
                    LogStatus::Blocked,
                    Some(403),
                    &proc_info.exe_name,
                    &company,
                    &category,
                    Some(rule),
                    Some("DNS 过滤列表".into()),
                    vec![],
                    2_048,
                    start.elapsed().as_millis() as u64,
                ));
                self.ctx.stats_db.record(
                    StatKind::DnsBlocked,
                    &company,
                    &category,
                    &proc_info.exe_name,
                    &proc_info.exe_path,
                    &target_host,
                    2_048,
                );
                return Response::builder()
                    .status(StatusCode::FORBIDDEN)
                    .body(Full::new(Bytes::from_static(b"Blocked by AdGod")))
                    .unwrap();
            }
        }

        let ctx = self.ctx.clone();
        let host_clone = target_host.clone();
        let authority_clone = authority.clone();

        if !should_mitm {
            // Establish upstream tunnel BEFORE sending 200 Connection Established so failures return 502 cleanly
            let (mut upstream, used_proxy) =
                match connect_tcp_for_host(&host_clone, target_port, &cfg).await {
                    Ok(pair) => pair,
                    Err(e) => {
                        ctx.log_bus.push(FilterLogEvent::new(
                            "HTTPS",
                            "CONNECT",
                            format!("https://{authority_clone}"),
                            &host_clone,
                            "tunnel",
                            LogStatus::Bypassed,
                            Some(502),
                            &proc_info.exe_name,
                            &company,
                            &category,
                            Some(format!("CONNECT upstream failed: {e}")),
                            Some("连接上游失败".into()),
                            vec![],
                            0,
                            start.elapsed().as_millis() as u64,
                        ));
                        return Response::builder()
                            .status(StatusCode::BAD_GATEWAY)
                            .header("content-type", "text/plain; charset=utf-8")
                            .body(Full::new(Bytes::from(format!("AdGod upstream error: {e}"))))
                            .unwrap();
                    }
                };

            ctx.record_app_seen(&proc_info, false);
            ctx.log_bus.push(FilterLogEvent::new(
                "HTTPS",
                "CONNECT",
                format!("https://{authority_clone}"),
                &host_clone,
                "tunnel",
                LogStatus::Bypassed,
                Some(200),
                &proc_info.exe_name,
                &company,
                &category,
                None,
                Some(if used_proxy && !protection_on {
                    "独立代理隧道"
                } else if used_proxy {
                    "HTTPS 透传 → 链式代理"
                } else if protection_on {
                    "HTTPS 透传"
                } else {
                    "保护已暂停"
                }.into()),
                if used_proxy { vec!["Via Proxy".into()] } else { vec![] },
                0,
                start.elapsed().as_millis() as u64,
            ));

            tokio::spawn(async move {
                let upgraded = match hyper::upgrade::on(req).await {
                    Ok(u) => u,
                    Err(e) => {
                        tracing::debug!("CONNECT upgrade err for {authority_clone}: {e}");
                        return;
                    }
                };
                let mut client_stream = TokioIo::new(upgraded);
                let _ = tokio::io::copy_bidirectional(&mut client_stream, &mut upstream).await;
            });

            return Response::builder()
                .status(StatusCode::OK)
                .body(Full::new(Bytes::new()))
                .unwrap();
        }

        // HTTPS MITM decryption via SNI-aware LazyConfigAcceptor (only when Root CA is trusted)
        let ca = self.ca.clone();
        let bypass_pinned = cfg.network.bypass_pinned_certs;

        tokio::spawn(async move {
            let upgraded = match hyper::upgrade::on(req).await {
                Ok(u) => u,
                Err(e) => {
                    tracing::debug!("CONNECT upgrade err for {authority_clone}: {e}");
                    return;
                }
            };
            let client_io = TokioIo::new(upgraded);

            let start_handshake = match LazyConfigAcceptor::new(
                rustls::server::Acceptor::default(),
                client_io,
            )
            .await
            {
                Ok(s) => s,
                Err(e) => {
                    if bypass_pinned {
                        ctx.record_pinned_host(&host_clone);
                        let learned = ctx.record_app_tls_failure(&proc_info.exe_name);
                        if learned {
                            tracing::info!(
                                "Auto-bypassing HTTPS for app {} after repeated TLS rejections",
                                proc_info.exe_name
                            );
                        }
                    }
                    ctx.log_bus.push(FilterLogEvent::new(
                        "HTTPS",
                        "TLS",
                        format!("https://{authority_clone}"),
                        &host_clone,
                        "tunnel",
                        LogStatus::Bypassed,
                        None,
                        &proc_info.exe_name,
                        &company,
                        &category,
                        Some(format!("TLS ClientHello bypassed: {e}")),
                        Some("自动透传保护".into()),
                        vec![],
                        0,
                        start.elapsed().as_millis() as u64,
                    ));
                    return;
                }
            };

            let sni_opt = start_handshake
                .client_hello()
                .server_name()
                .map(|s| s.to_string());
            let (primary_host, extra_san) = match sni_opt.as_deref() {
                Some(sni) if !sni.is_empty() && !sni.eq_ignore_ascii_case(&host_clone) => {
                    (sni, Some(host_clone.as_str()))
                }
                _ => (host_clone.as_str(), None),
            };

            let server_cfg = match ca.server_config_for_hosts(primary_host, extra_san) {
                Ok(c) => c,
                Err(e) => {
                    tracing::debug!("Cert mint failed for {primary_host}: {e}");
                    return;
                }
            };
            let tls_stream = match start_handshake.into_stream(server_cfg).await {
                Ok(s) => s,
                Err(e) => {
                    // Likely certificate pinning or client rejected untrusted CA -> persist auto bypass
                    if bypass_pinned {
                        ctx.record_pinned_host(&host_clone);
                        if let Some(ref sni) = sni_opt {
                            ctx.record_pinned_host(sni);
                        }
                        let learned = ctx.record_app_tls_failure(&proc_info.exe_name);
                        if learned {
                            tracing::info!(
                                "Auto-bypassing HTTPS for app {} after repeated TLS rejections",
                                proc_info.exe_name
                            );
                        }
                    }
                    ctx.log_bus.push(FilterLogEvent::new(
                        "HTTPS",
                        "TLS",
                        format!("https://{authority_clone}"),
                        &host_clone,
                        "tunnel",
                        LogStatus::Bypassed,
                        None,
                        &proc_info.exe_name,
                        &company,
                        &category,
                        Some(format!("TLS handshake bypassed: {e}")),
                        Some("自动透传保护".into()),
                        vec![],
                        0,
                        start.elapsed().as_millis() as u64,
                    ));
                    return;
                }
            };

            let inner_io = TokioIo::new(tls_stream);
            let host_for_req = if target_port == 443 {
                host_clone.clone()
            } else {
                format!("{host_clone}:{target_port}")
            };

            let inner_service = service_fn(move |inner_req: Request<Incoming>| {
                let ctx = ctx.clone();
                let proc_info = proc_info.clone();
                let host = host_for_req.clone();
                async move {
                    Ok::<_, Infallible>(
                        handle_http_request(ctx, inner_req, "https", Some(&host), proc_info).await,
                    )
                }
            });

            let _ = http1::Builder::new()
                .preserve_header_case(true)
                .title_case_headers(true)
                .serve_connection(inner_io, inner_service)
                .await;
        });

        Response::builder()
            .status(StatusCode::OK)
            .body(Full::new(Bytes::new()))
            .unwrap()
    }
}

fn split_host_port(authority: &str, default_port: u16) -> (String, u16) {
    if let Some(rest) = authority.strip_prefix('[') {
        if let Some((host, after)) = rest.split_once(']') {
            let port = after
                .strip_prefix(':')
                .and_then(|p| p.parse::<u16>().ok())
                .unwrap_or(default_port);
            return (host.to_string(), port);
        }
    }
    if let Some((host, port_str)) = authority.rsplit_once(':') {
        if let Ok(port) = port_str.parse::<u16>() {
            return (host.to_string(), port);
        }
    }
    (authority.to_string(), default_port)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::models::AppSettings;
    use crate::dns::server::DnsService;
    use crate::engine::adblock_engine::AdblockManager;
    use crate::engine::browsing_security::BrowsingSecurityEngine;
    use crate::engine::userscripts::parse_userscript;
    use crate::telemetry::log_bus::LogBus;
    use crate::telemetry::sqlite::StatsDb;
    use dashmap::{DashMap, DashSet};
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::fs;
    use std::io::Write;
    use std::sync::{Arc, RwLock};
    use uuid::Uuid;

    #[tokio::test]
    async fn local_loopback_proxy_blocks_ads_injects_html_and_logs_stats() {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let tmp = std::env::temp_dir().join(format!("adgod_proxy_e2e_{}", Uuid::new_v4()));
        fs::create_dir_all(tmp.join("filters")).unwrap();

        // 1. Start mock upstream HTTP server
        let mock_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mock_port = mock_listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                if let Ok((stream, _)) = mock_listener.accept().await {
                    tokio::spawn(async move {
                        let io = TokioIo::new(stream);
                        let svc = service_fn(|req: Request<Incoming>| async move {
                            let uri = req.uri().to_string();
                            if uri.contains("adgod-ad-test.js") {
                                Ok::<_, Infallible>(
                                    Response::builder()
                                        .status(200)
                                        .body(Full::new(Bytes::from_static(b"/* real ad */")))
                                        .unwrap(),
                                )
                            } else if uri.contains("/binary.gz") {
                                let mut enc = GzEncoder::new(Vec::new(), Compression::default());
                                enc.write_all(b"RAW_GZIP_PAYLOAD").unwrap();
                                let gz = enc.finish().unwrap();
                                Ok::<_, Infallible>(
                                    Response::builder()
                                        .status(200)
                                        .header("content-type", "application/json")
                                        .header("content-encoding", "gzip")
                                        .body(Full::new(Bytes::from(gz)))
                                        .unwrap(),
                                )
                            } else {
                                let html = format!(
                                    "<html><head><title>Mock</title></head><body>OK:{uri}</body></html>"
                                );
                                Ok::<_, Infallible>(
                                    Response::builder()
                                        .status(200)
                                        .header("content-type", "text/html; charset=utf-8")
                                        .body(Full::new(Bytes::from(html)))
                                        .unwrap(),
                                )
                            }
                        });
                        let _ = http1::Builder::new().serve_connection(io, svc).await;
                    });
                }
            }
        });

        // 2. Start AdGod proxy on ephemeral port
        let mut settings = AppSettings::default();
        settings.protection_enabled = true;
        settings.dns.enabled = false;
        settings.extensions.push(parse_userscript(
            "t-ext".into(),
            "// ==UserScript==\n// @name MockExt\n// @match *://*/*\n// ==/UserScript==\nwindow.__mockExt=true;",
            None,
            true,
        ));
        let adblock = AdblockManager::new(&settings, &tmp);
        let bs = BrowsingSecurityEngine::new(&tmp);
        let log_bus = LogBus::new();
        let stats_db = StatsDb::open(&tmp.join("stats.db")).unwrap();
        let dns = DnsService::new(&settings, &tmp, log_bus.clone(), stats_db.clone());
        let ca = CertificateAuthority::load_or_create(&tmp).unwrap();
        ca.set_installed_for_test(false);
        let ctx = ProxyContext {
            data_dir: tmp.clone(),
            settings: Arc::new(RwLock::new(settings.clone())),
            adblock,
            browsing_security: bs,
            dns: dns.clone(),
            log_bus: log_bus.clone(),
            stats_db: stats_db.clone(),
            upstream_direct: ProxyContext::build_direct_client(dns),
            upstream_proxied: Arc::new(arc_swap::ArcSwap::from_pointee(
                ProxyContext::build_proxied_client(&settings),
            )),
            pinned_bypass_hosts: Arc::new(DashSet::new()),
            tls_fail_counts: Arc::new(DashMap::new()),
            auto_bypass_https_apps: Arc::new(DashSet::new()),
            discovered_apps: Arc::new(DashMap::new()),
        };

        let probe = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy_port = probe.local_addr().unwrap().port();
        drop(probe);

        let server = ProxyServer::new(ctx, ca);
        server.ensure_started("127.0.0.1".into(), proxy_port).await.unwrap();
        // Regression test: calling ensure_started twice on the same port must NOT kill listener
        server.ensure_started("127.0.0.1".into(), proxy_port).await.unwrap();

        let client = reqwest::Client::builder()
            .no_gzip()
            .no_brotli()
            .no_deflate()
            .proxy(reqwest::Proxy::http(format!("http://127.0.0.1:{proxy_port}")).unwrap())
            .build()
            .unwrap();

        // Test A: Ad URL blocked
        let ad_resp = client
            .get(format!("http://127.0.0.1:{mock_port}/adgod-ad-test.js"))
            .send()
            .await
            .unwrap();
        assert_eq!(ad_resp.headers().get("x-adgod-blocked").map(|v| v.to_str().unwrap()), Some("1"));

        // Test B: Normal HTML gets Cosmetic CSS + Userscript + WebRTC guard + tracking param stripped
        let html_resp = client
            .get(format!(
                "http://127.0.0.1:{mock_port}/hello?utm_source=ads&keep=1"
            ))
            .send()
            .await
            .unwrap();
        let body = html_resp.text().await.unwrap();
        assert!(body.contains("id=\"adgod-cosmetic\""));
        assert!(body.contains("window.__mockExt=true;"));
        assert!(body.contains("keep=1"));
        assert!(!body.contains("utm_source=ads"));

        // Test C: Regression test — non-HTML gzip bytes pass through untouched (no double decompression!)
        let gz_resp = client
            .get(format!("http://127.0.0.1:{mock_port}/binary.gz"))
            .send()
            .await
            .unwrap();
        assert_eq!(
            gz_resp.headers().get("content-encoding").and_then(|v| v.to_str().ok()),
            Some("gzip")
        );
        let gz_bytes = gz_resp.bytes().await.unwrap();
        assert!(gz_bytes.starts_with(&[0x1f, 0x8b]), "Expected raw gzip magic header");

        // Test D: Regression test — CONNECT pass-through works cleanly when Root CA is NOT installed
        let mut s = TcpStream::connect(format!("127.0.0.1:{proxy_port}")).await.unwrap();
        s.write_all(
            format!("CONNECT 127.0.0.1:{mock_port} HTTP/1.1\r\nHost: 127.0.0.1:{mock_port}\r\n\r\n")
                .as_bytes(),
        )
        .await
        .unwrap();
        let mut head_buf = vec![0u8; 512];
        let n = s.read(&mut head_buf).await.unwrap();
        let head = String::from_utf8_lossy(&head_buf[..n]);
        assert!(head.contains("200"), "Expected 200 Connection Established, got: {head}");
        s.write_all(
            format!("GET /hello HTTP/1.1\r\nHost: 127.0.0.1:{mock_port}\r\nConnection: close\r\n\r\n")
                .as_bytes(),
        )
        .await
        .unwrap();
        let mut tunnel_out = Vec::new();
        s.read_to_end(&mut tunnel_out).await.unwrap();
        assert!(String::from_utf8_lossy(&tunnel_out).contains("OK:"));

        // Test E: Logs & SQLite stats updated
        let logs = log_bus.snapshot(20);
        assert!(logs.iter().any(|l| l.status == LogStatus::Blocked));
        assert!(logs.iter().any(|l| l.status == LogStatus::Modified));
        let bundle = stats_db.query_bundle("24h");
        assert!(bundle.overview.ads_blocked >= 1);
        assert!(bundle.overview.total_requests >= 2);

        server.stop();
        let _ = fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn chains_through_upstream_proxy_and_accepts_socks5_inbound() {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let tmp = std::env::temp_dir().join(format!("adgod_chain_e2e_{}", Uuid::new_v4()));
        fs::create_dir_all(tmp.join("filters")).unwrap();

        // 1. Mock origin HTTP server
        let origin_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin_port = origin_listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                if let Ok((stream, _)) = origin_listener.accept().await {
                    tokio::spawn(async move {
                        let io = TokioIo::new(stream);
                        let svc = service_fn(|_req: Request<Incoming>| async move {
                            Ok::<_, Infallible>(
                                Response::builder()
                                    .status(200)
                                    .header("content-type", "text/html; charset=utf-8")
                                    .body(Full::new(Bytes::from_static(
                                        b"<html><head><title>Origin</title></head><body>ORIGIN_OK</body></html>",
                                    )))
                                    .unwrap(),
                            )
                        });
                        let _ = http1::Builder::new().serve_connection(io, svc).await;
                    });
                }
            }
        });

        // 2. Mock upstream HTTP proxy that stamps X-Via-Upstream: 1
        let up_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let up_port = up_listener.local_addr().unwrap().port();
        let up_client = reqwest::Client::builder().no_proxy().build().unwrap();
        tokio::spawn(async move {
            loop {
                if let Ok((stream, _)) = up_listener.accept().await {
                    let c = up_client.clone();
                    tokio::spawn(async move {
                        let io = TokioIo::new(stream);
                        let svc = service_fn(move |req: Request<Incoming>| {
                            let c = c.clone();
                            async move {
                                if req.method() == Method::CONNECT {
                                    let auth = req.uri().authority().map(|a| a.to_string()).unwrap_or_default();
                                    tokio::spawn(async move {
                                        if let Ok(upgraded) = hyper::upgrade::on(req).await {
                                            if let Ok(mut up) = TcpStream::connect(&auth).await {
                                                let mut io = TokioIo::new(upgraded);
                                                let _ = tokio::io::copy_bidirectional(&mut io, &mut up).await;
                                            }
                                        }
                                    });
                                    return Ok::<_, Infallible>(
                                        Response::builder()
                                            .status(StatusCode::OK)
                                            .body(Full::new(Bytes::new()))
                                            .unwrap(),
                                    );
                                }
                                let url = req.uri().to_string();
                                let resp = c.get(&url).send().await.unwrap();
                                let body = resp.bytes().await.unwrap();
                                Ok::<_, Infallible>(
                                    Response::builder()
                                        .status(200)
                                        .header("content-type", "text/html; charset=utf-8")
                                        .header("x-via-upstream", "1")
                                        .body(Full::new(body))
                                        .unwrap(),
                                )
                            }
                        });
                        let _ = http1::Builder::new().serve_connection(io, svc).with_upgrades().await;
                    });
                }
            }
        });

        // 3. Configure AdGod to chain via mock upstream proxy (including loopback for test)
        let mut settings = AppSettings::default();
        settings.protection_enabled = true;
        settings.dns.enabled = false;
        settings.outbound_proxy.enabled = true;
        settings.outbound_proxy.mode = crate::config::models::OutboundMode::Global;
        settings.outbound_proxy.bypass_lan = false;
        settings.outbound_proxy.direct_domains.clear();
        settings.outbound_proxy.auto_detected_proxy = Some(format!("http://127.0.0.1:{up_port}"));

        let settings_arc = Arc::new(RwLock::new(settings.clone()));
        let adblock = AdblockManager::new(&settings, &tmp);
        let bs = BrowsingSecurityEngine::new(&tmp);
        let log_bus = LogBus::new();
        let stats_db = StatsDb::open(&tmp.join("stats.db")).unwrap();
        let dns = DnsService::new(&settings, &tmp, log_bus.clone(), stats_db.clone());
        let ca = CertificateAuthority::load_or_create(&tmp).unwrap();
        let ctx = ProxyContext {
            data_dir: tmp.clone(),
            settings: settings_arc.clone(),
            adblock,
            browsing_security: bs,
            dns: dns.clone(),
            log_bus: log_bus.clone(),
            stats_db,
            upstream_direct: ProxyContext::build_direct_client(dns),
            upstream_proxied: Arc::new(arc_swap::ArcSwap::from_pointee(
                ProxyContext::build_proxied_client(&settings),
            )),
            pinned_bypass_hosts: Arc::new(DashSet::new()),
            tls_fail_counts: Arc::new(DashMap::new()),
            auto_bypass_https_apps: Arc::new(DashSet::new()),
            discovered_apps: Arc::new(DashMap::new()),
        };

        let probe = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let proxy_port = probe.local_addr().unwrap().port();
        drop(probe);

        let server = ProxyServer::new(ctx, ca);
        server.start("127.0.0.1".into(), proxy_port).await.unwrap();

        // A. HTTP request chains through upstream proxy AND still gets cosmetic CSS injection
        let client = reqwest::Client::builder()
            .proxy(reqwest::Proxy::http(format!("http://127.0.0.1:{proxy_port}")).unwrap())
            .build()
            .unwrap();
        let resp = client
            .get(format!("http://127.0.0.1:{origin_port}/page"))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.headers().get("x-via-upstream").and_then(|v| v.to_str().ok()), Some("1"));
        let body = resp.text().await.unwrap();
        assert!(body.contains("ORIGIN_OK"));
        assert!(body.contains("adgod-cosmetic"));

        // B. Standalone proxy mode: protection_enabled = false, outbound_proxy.enabled = true
        //    Traffic still chains via upstream proxy, WITHOUT ad-blocking / CSS injection
        if let Ok(mut guard) = settings_arc.write() {
            guard.protection_enabled = false;
        }
        let resp_standalone = client
            .get(format!("http://127.0.0.1:{origin_port}/standalone"))
            .send()
            .await
            .unwrap();
        assert_eq!(
            resp_standalone
                .headers()
                .get("x-via-upstream")
                .and_then(|v| v.to_str().ok()),
            Some("1")
        );
        let body_standalone = resp_standalone.text().await.unwrap();
        assert!(body_standalone.contains("ORIGIN_OK"));
        assert!(!body_standalone.contains("adgod-cosmetic"));

        // Re-enable for SOCKS5 check
        if let Ok(mut guard) = settings_arc.write() {
            guard.protection_enabled = true;
        }

        // B. Mixed SOCKS5 inbound handshake succeeds directly on the same port
        let mut s = TcpStream::connect(format!("127.0.0.1:{proxy_port}")).await.unwrap();
        s.write_all(&[0x05, 0x01, 0x00]).await.unwrap();
        let mut greet = [0u8; 2];
        s.read_exact(&mut greet).await.unwrap();
        assert_eq!(greet, [0x05, 0x00]);
        let mut req = vec![0x05, 0x01, 0x00, 0x01, 127, 0, 0, 1];
        req.extend_from_slice(&origin_port.to_be_bytes());
        s.write_all(&req).await.unwrap();
        let mut rep = [0u8; 10];
        s.read_exact(&mut rep).await.unwrap();
        assert_eq!(rep[1], 0x00);
        s.write_all(format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{origin_port}\r\nConnection: close\r\n\r\n").as_bytes())
            .await
            .unwrap();
        let mut raw = Vec::new();
        s.read_to_end(&mut raw).await.unwrap();
        assert!(String::from_utf8_lossy(&raw).contains("ORIGIN_OK"));

        server.stop();
        let _ = fs::remove_dir_all(&tmp);
    }
}
