use crate::engine::company_db::lookup_company_owned;
use crate::proxy::ca::CertificateAuthority;
use crate::proxy::handler::{
    empty_body, full_body, handle_http_request, handle_http_request_transparent, BoxBody,
    ProxyContext,
};
use crate::proxy::outbound::connect_tcp_for_host;
use crate::proxy::process_lookup::{ProcessInfo, ProcessLookup};
use crate::telemetry::log_bus::{FilterLogEvent, LogStatus};
use crate::telemetry::sqlite::StatKind;
use dashmap::DashMap;
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use std::convert::Infallible;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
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

struct RunningTransparent {
    http_port: u16,
    https_port: u16,
    cancel: CancellationToken,
    http_handle: JoinHandle<()>,
    https_handle: JoinHandle<()>,
}

#[derive(Clone)]
pub struct ProxyServer {
    ctx: ProxyContext,
    ca: CertificateAuthority,
    proc_lookup: ProcessLookup,
    running: Arc<AsyncMutex<Option<RunningListener>>>,
    transparent: Arc<AsyncMutex<Option<RunningTransparent>>>,
    stop_token: Arc<RwLock<CancellationToken>>,
}

/// Extract TLS ClientHello SNI hostname from raw record bytes (non-destructive peek).
pub fn peek_tls_sni(buf: &[u8]) -> Option<String> {
    // TLS record header: type=0x16 (Handshake), version=0x03 0x00..0x04, length (2 bytes)
    if buf.len() < 9 || buf[0] != 0x16 || buf[1] != 0x03 {
        return None;
    }
    let record_len = u16::from_be_bytes([buf[3], buf[4]]) as usize;
    let end = (5 + record_len).min(buf.len());
    let hs = &buf[5..end];
    // Handshake type 0x01 = ClientHello
    if hs.len() < 38 || hs[0] != 0x01 {
        return None;
    }
    let mut pos = 4 + 2 + 32; // header(4) + version(2) + random(32)
    if pos >= hs.len() {
        return None;
    }
    let sid_len = hs[pos] as usize;
    pos += 1 + sid_len;
    if pos + 2 > hs.len() {
        return None;
    }
    let cs_len = u16::from_be_bytes([hs[pos], hs[pos + 1]]) as usize;
    pos += 2 + cs_len;
    if pos + 1 > hs.len() {
        return None;
    }
    let comp_len = hs[pos] as usize;
    pos += 1 + comp_len;
    if pos + 2 > hs.len() {
        return None;
    }
    let ext_total = u16::from_be_bytes([hs[pos], hs[pos + 1]]) as usize;
    pos += 2;
    let ext_end = (pos + ext_total).min(hs.len());
    while pos + 4 <= ext_end {
        let ext_type = u16::from_be_bytes([hs[pos], hs[pos + 1]]);
        let ext_len = u16::from_be_bytes([hs[pos + 2], hs[pos + 3]]) as usize;
        pos += 4;
        if pos + ext_len > ext_end {
            break;
        }
        if ext_type == 0x0000 && ext_len >= 5 {
            let list_len = u16::from_be_bytes([hs[pos], hs[pos + 1]]) as usize;
            let mut s_pos = pos + 2;
            let s_end = (s_pos + list_len).min(pos + ext_len);
            while s_pos + 3 <= s_end {
                let name_type = hs[s_pos];
                let name_len = u16::from_be_bytes([hs[s_pos + 1], hs[s_pos + 2]]) as usize;
                s_pos += 3;
                if s_pos + name_len > s_end {
                    break;
                }
                if name_type == 0 {
                    return std::str::from_utf8(&hs[s_pos..s_pos + name_len])
                        .ok()
                        .map(|s| s.to_string());
                }
                s_pos += name_len;
            }
        }
        pos += ext_len;
    }
    None
}

impl ProxyServer {
    pub fn new(ctx: ProxyContext, ca: CertificateAuthority) -> Self {
        Self {
            ctx,
            ca,
            proc_lookup: ProcessLookup::new(),
            running: Arc::new(AsyncMutex::new(None)),
            transparent: Arc::new(AsyncMutex::new(None)),
            stop_token: Arc::new(RwLock::new(CancellationToken::new())),
        }
    }

    pub fn stop(&self) {
        if let Ok(guard) = self.stop_token.read() {
            guard.cancel();
        }
    }

    pub async fn stop_transparent(&self) {
        let mut slot = self.transparent.lock().await;
        if let Some(prev) = slot.take() {
            prev.cancel.cancel();
            let _ = tokio::time::timeout(Duration::from_secs(2), prev.http_handle).await;
            let _ = tokio::time::timeout(Duration::from_secs(2), prev.https_handle).await;
        }
    }

    pub async fn ensure_transparent_started(
        &self,
        http_port: u16,
        https_port: u16,
        flow_procs: Arc<DashMap<(Ipv4Addr, u16), (ProcessInfo, Instant)>>,
    ) -> Result<(), String> {
        let mut slot = self.transparent.lock().await;
        if let Some(cur) = slot.as_ref() {
            if cur.http_port == http_port
                && cur.https_port == https_port
                && !cur.http_handle.is_finished()
                && !cur.https_handle.is_finished()
                && !cur.cancel.is_cancelled()
            {
                return Ok(());
            }
        }
        if let Some(prev) = slot.take() {
            prev.cancel.cancel();
            let _ = tokio::time::timeout(Duration::from_secs(2), prev.http_handle).await;
            let _ = tokio::time::timeout(Duration::from_secs(2), prev.https_handle).await;
        }

        let http_listener = TcpListener::bind(("0.0.0.0", http_port))
            .await
            .map_err(|e| format!("绑定透明 HTTP 监听端口 0.0.0.0:{http_port} 失败: {e}"))?;
        let https_listener = TcpListener::bind(("0.0.0.0", https_port))
            .await
            .map_err(|e| format!("绑定透明 HTTPS 监听端口 0.0.0.0:{https_port} 失败: {e}"))?;

        let cancel = CancellationToken::new();
        let c1 = cancel.clone();
        let s1 = self.clone();
        let fp1 = flow_procs.clone();
        let http_handle = tokio::spawn(async move {
            tracing::info!("AdGod transparent HTTP listener on 0.0.0.0:{http_port}");
            loop {
                tokio::select! {
                    _ = c1.cancelled() => break,
                    res = http_listener.accept() => {
                        if let Ok((stream, peer_addr)) = res {
                            let srv = s1.clone();
                            let fp = fp1.clone();
                            tokio::spawn(async move {
                                let proc_info = match peer_addr.ip() {
                                    IpAddr::V4(ip4) => fp
                                        .get(&(ip4, peer_addr.port()))
                                        .map(|e| e.0.clone())
                                        .unwrap_or_else(|| ProcessInfo {
                                            exe_name: "Unknown App".into(),
                                            exe_path: String::new(),
                                        }),
                                    _ => ProcessInfo {
                                        exe_name: "Unknown App".into(),
                                        exe_path: String::new(),
                                    },
                                };
                                let fallback_ip = peer_addr.ip().to_string();
                                let io = TokioIo::new(stream);
                                let service = service_fn(move |req: Request<Incoming>| {
                                    let srv = srv.clone();
                                    let proc_info = proc_info.clone();
                                    let fallback_ip = fallback_ip.clone();
                                    async move {
                                        Ok::<_, Infallible>(
                                            handle_http_request_transparent(
                                                srv.ctx.clone(),
                                                req,
                                                "http",
                                                Some(&fallback_ip),
                                                proc_info,
                                            )
                                            .await,
                                        )
                                    }
                                });
                                let _ = http1::Builder::new()
                                    .preserve_header_case(true)
                                    .title_case_headers(true)
                                    .serve_connection(io, service)
                                    .with_upgrades()
                                    .await;
                            });
                        }
                    }
                }
            }
        });

        let c2 = cancel.clone();
        let s2 = self.clone();
        let fp2 = flow_procs;
        let https_handle = tokio::spawn(async move {
            tracing::info!("AdGod transparent HTTPS listener on 0.0.0.0:{https_port}");
            loop {
                tokio::select! {
                    _ = c2.cancelled() => break,
                    res = https_listener.accept() => {
                        if let Ok((stream, peer_addr)) = res {
                            let srv = s2.clone();
                            let fp = fp2.clone();
                            tokio::spawn(async move {
                                srv.handle_transparent_tls(stream, peer_addr, fp).await;
                            });
                        }
                    }
                }
            }
        });

        *slot = Some(RunningTransparent {
            http_port,
            https_port,
            cancel,
            http_handle,
            https_handle,
        });
        Ok(())
    }

    async fn handle_transparent_tls(
        &self,
        mut stream: TcpStream,
        peer_addr: SocketAddr,
        flow_procs: Arc<DashMap<(Ipv4Addr, u16), (ProcessInfo, Instant)>>,
    ) {
        let start = Instant::now();
        let orig_ip = peer_addr.ip().to_string();
        let proc_info = match peer_addr.ip() {
            IpAddr::V4(ip4) => flow_procs
                .get(&(ip4, peer_addr.port()))
                .map(|e| e.0.clone())
                .unwrap_or_else(|| ProcessInfo {
                    exe_name: "Unknown App".into(),
                    exe_path: String::new(),
                }),
            _ => ProcessInfo {
                exe_name: "Unknown App".into(),
                exe_path: String::new(),
            },
        };

        let mut peek_buf = [0u8; 2048];
        let sni_opt = match tokio::time::timeout(Duration::from_secs(5), stream.peek(&mut peek_buf)).await {
            Ok(Ok(n)) if n > 0 => peek_tls_sni(&peek_buf[..n]),
            _ => None,
        };
        let target_host = sni_opt.clone().unwrap_or_else(|| orig_ip.clone());
        let (filter_traffic, filter_https) = self.ctx.app_filtering_flags(&proc_info);
        let cfg = self.ctx.settings.read().map(|g| g.clone()).unwrap_or_default();
        let protection_on = cfg.protection_enabled && filter_traffic;
        let (company, category) = lookup_company_owned(&target_host);

        if protection_on {
            if let Some(rule) = self.ctx.dns.is_domain_blocked(&target_host) {
                self.ctx.record_app_seen(&proc_info, true);
                self.ctx.log_bus.push(FilterLogEvent::new(
                    "HTTPS",
                    "SNI",
                    format!("https://{target_host}"),
                    &target_host,
                    "tunnel",
                    LogStatus::Blocked,
                    Some(403),
                    &proc_info.exe_name,
                    &company,
                    &category,
                    Some(rule),
                    Some("DNS 过滤列表".into()),
                    vec!["WinDivert".into()],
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
                return;
            }
        }

        let should_mitm = protection_on
            && filter_https
            && sni_opt.is_some()
            && self.ca.is_installed()
            && !self.ctx.should_exclude_https(&target_host)
            && !self.ctx.adblock.is_domain_allowlisted(&target_host, &target_host);

        if !should_mitm {
            let connect_host = sni_opt.as_deref().unwrap_or(&orig_ip);
            let Ok((mut upstream, used_proxy)) = connect_tcp_for_host(connect_host, 443, &cfg).await else {
                return;
            };
            self.ctx.record_app_seen(&proc_info, false);
            self.ctx.log_bus.push(FilterLogEvent::new(
                "HTTPS",
                "SNI",
                format!("https://{target_host}"),
                &target_host,
                "tunnel",
                LogStatus::Bypassed,
                Some(200),
                &proc_info.exe_name,
                &company,
                &category,
                None,
                Some(if used_proxy { "WinDivert 透传 → 链式代理" } else { "WinDivert 透明透传" }.into()),
                if used_proxy { vec!["WinDivert".into(), "Via Proxy".into()] } else { vec!["WinDivert".into()] },
                0,
                start.elapsed().as_millis() as u64,
            ));
            self.ctx.stats_db.record(
                StatKind::Allowed,
                &company,
                &category,
                &proc_info.exe_name,
                &proc_info.exe_path,
                &target_host,
                0,
            );
            let _ = tokio::io::copy_bidirectional(&mut stream, &mut upstream).await;
            return;
        }

        let start_handshake = match LazyConfigAcceptor::new(
            rustls::server::Acceptor::default(),
            stream,
        )
        .await
        {
            Ok(s) => s,
            Err(_) => {
                if cfg.network.bypass_pinned_certs {
                    self.ctx.record_pinned_host(&target_host);
                }
                return;
            }
        };
        let Ok(server_cfg) = self.ca.server_config_for_hosts(&target_host, None) else {
            return;
        };
        let tls_stream = match start_handshake.into_stream(server_cfg).await {
            Ok(s) => s,
            Err(_) => {
                if cfg.network.bypass_pinned_certs {
                    self.ctx.record_pinned_host(&target_host);
                    let _ = self.ctx.record_app_tls_failure(&proc_info.exe_name);
                }
                return;
            }
        };

        let ctx = self.ctx.clone();
        let host_for_req = target_host.clone();
        let inner_io = TokioIo::new(tls_stream);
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
            .with_upgrades()
            .await;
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

        let (peer_pid, proc_info) = self.proc_lookup.lookup_with_pid(peer_addr);
        if !cfg!(test) && peer_pid == Some(std::process::id()) {
            tracing::warn!("Refusing self-looped HTTP connection from AdGod ({peer_addr})");
            return;
        }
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
        let (peer_pid, proc_info) = self.proc_lookup.lookup_with_pid(peer_addr);
        if !cfg!(test) && peer_pid == Some(std::process::id()) {
            tracing::warn!("Refusing self-looped SOCKS5 connection from AdGod ({peer_addr})");
            return;
        }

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
        self.ctx.stats_db.record(
            StatKind::Allowed,
            &company,
            &category,
            &proc_info.exe_name,
            &proc_info.exe_path,
            &target_host,
            0,
        );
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
                .body(full_body("Missing CONNECT authority"))
                .unwrap();
        }

        // Loop protection: refuse proxying back into AdGod itself
        if (target_host == "127.0.0.1" || target_host.eq_ignore_ascii_case("localhost"))
            && target_port == proxy_port
        {
            return Response::builder()
                .status(StatusCode::FORBIDDEN)
                .body(full_body("Proxy loop prevented"))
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
                    .body(full_body("Blocked by AdGod"))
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
                            .body(full_body(format!("AdGod upstream error: {e}")))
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
            ctx.stats_db.record(
                StatKind::Allowed,
                &company,
                &category,
                &proc_info.exe_name,
                &proc_info.exe_path,
                &host_clone,
                0,
            );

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
                .body(empty_body())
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
                .with_upgrades()
                .await;
        });

        Response::builder()
            .status(StatusCode::OK)
            .body(empty_body())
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
    use bytes::Bytes;
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use http_body_util::Full;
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
            upstream_direct: ProxyContext::build_direct_client(dns.clone()),
            upstream_direct_h1: ProxyContext::build_direct_client_h1(dns),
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
        settings.outbound_proxy.auto_chain = true;
        settings.outbound_proxy.bypass_lan = false;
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
            upstream_direct: ProxyContext::build_direct_client(dns.clone()),
            upstream_direct_h1: ProxyContext::build_direct_client_h1(dns),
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

    #[tokio::test]
    async fn streams_non_html_without_buffering_and_proxies_websocket_echo() {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let tmp = std::env::temp_dir().join(format!("adgod_stream_ws_{}", Uuid::new_v4()));
        fs::create_dir_all(tmp.join("filters")).unwrap();

        // 1. Mock streaming + WebSocket echo origin server
        let origin_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin_port = origin_listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                if let Ok((mut stream, _)) = origin_listener.accept().await {
                    tokio::spawn(async move {
                        let mut buf = [0u8; 2048];
                        let Ok(n) = stream.read(&mut buf).await else { return };
                        let req_text = String::from_utf8_lossy(&buf[..n]);
                        if req_text.contains("GET /stream") {
                            let _ = stream
                                .write_all(
                                    b"HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nTransfer-Encoding: chunked\r\n\r\n6\r\nCHUNK1\r\n",
                                )
                                .await;
                            let _ = stream.flush().await;
                            tokio::time::sleep(Duration::from_millis(600)).await;
                            let _ = stream.write_all(b"6\r\nCHUNK2\r\n0\r\n\r\n").await;
                            let _ = stream.flush().await;
                        } else if req_text.to_ascii_lowercase().contains("upgrade: websocket") {
                            let _ = stream
                                .write_all(
                                    b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n\r\n",
                                )
                                .await;
                            let _ = stream.flush().await;
                            let mut echo = [0u8; 128];
                            if let Ok(m) = stream.read(&mut echo).await {
                                if m > 0 {
                                    let _ = stream.write_all(&echo[..m]).await;
                                    let _ = stream.flush().await;
                                }
                            }
                        }
                    });
                }
            }
        });

        // 2. Start AdGod proxy
        let mut settings = AppSettings::default();
        settings.protection_enabled = true;
        settings.dns.enabled = false;
        let settings_arc = Arc::new(RwLock::new(settings.clone()));
        let adblock = AdblockManager::new(&settings, &tmp);
        let bs = BrowsingSecurityEngine::new(&tmp);
        let log_bus = LogBus::new();
        let stats_db = StatsDb::open(&tmp.join("stats.db")).unwrap();
        let dns = DnsService::new(&settings, &tmp, log_bus.clone(), stats_db.clone());
        let ca = CertificateAuthority::load_or_create(&tmp).unwrap();
        let ctx = ProxyContext {
            data_dir: tmp.clone(),
            settings: settings_arc,
            adblock,
            browsing_security: bs,
            dns: dns.clone(),
            log_bus: log_bus.clone(),
            stats_db,
            upstream_direct: ProxyContext::build_direct_client(dns.clone()),
            upstream_direct_h1: ProxyContext::build_direct_client_h1(dns),
            upstream_proxied: Arc::new(arc_swap::ArcSwap::from_pointee(None)),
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

        // Test 1: First chunk arrives BEFORE origin sleeps 600ms
        let client = reqwest::Client::builder()
            .no_proxy()
            .proxy(reqwest::Proxy::http(format!("http://127.0.0.1:{proxy_port}")).unwrap())
            .build()
            .unwrap();
        let t0 = Instant::now();
        let mut resp = client
            .get(format!("http://127.0.0.1:{origin_port}/stream"))
            .send()
            .await
            .unwrap();
        let first_chunk = resp.chunk().await.unwrap().unwrap();
        let first_elapsed = t0.elapsed();
        assert_eq!(&first_chunk[..], b"CHUNK1");
        assert!(
            first_elapsed < Duration::from_millis(450),
            "Expected unbuffered streaming delivery, got {first_elapsed:?}"
        );
        let second_chunk = resp.chunk().await.unwrap().unwrap();
        assert_eq!(&second_chunk[..], b"CHUNK2");

        // Test 2: WebSocket 101 Switching Protocols + bidirectional echo
        let mut ws = TcpStream::connect(format!("127.0.0.1:{proxy_port}")).await.unwrap();
        ws.write_all(
            format!(
                "GET http://127.0.0.1:{origin_port}/ws HTTP/1.1\r\nHost: 127.0.0.1:{origin_port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
            )
            .as_bytes(),
        )
        .await
        .unwrap();
        let mut head = vec![0u8; 512];
        let hn = ws.read(&mut head).await.unwrap();
        let head_str = String::from_utf8_lossy(&head[..hn]);
        assert!(head_str.contains("101"), "Expected 101, got: {head_str}");
        ws.write_all(b"PING_WS_123").await.unwrap();
        let mut echoed = [0u8; 11];
        ws.read_exact(&mut echoed).await.unwrap();
        assert_eq!(&echoed, b"PING_WS_123");

        // Test 3: Log entry captures request & response headers
        let logs = log_bus.snapshot(10);
        assert!(logs.iter().any(|l| l.request_type == "websocket" && !l.response_headers.is_empty()));

        server.stop();
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn peeks_tls_client_hello_sni() {
        let host = b"example.com";
        let mut sni_ext = Vec::new();
        // server_name extension payload: list_len(2) + type(1) + name_len(2) + name
        let list_len = (1 + 2 + host.len()) as u16;
        sni_ext.extend_from_slice(&0x0000u16.to_be_bytes());
        sni_ext.extend_from_slice(&(list_len + 2).to_be_bytes());
        sni_ext.extend_from_slice(&list_len.to_be_bytes());
        sni_ext.push(0x00);
        sni_ext.extend_from_slice(&(host.len() as u16).to_be_bytes());
        sni_ext.extend_from_slice(host);

        let mut ch = Vec::new();
        ch.extend_from_slice(&[0x03, 0x03]); // TLS 1.2 legacy version
        ch.extend_from_slice(&[0u8; 32]); // random
        ch.push(0); // session id len
        ch.extend_from_slice(&2u16.to_be_bytes()); // cipher suites len
        ch.extend_from_slice(&[0x13, 0x01]);
        ch.push(1); // compression len
        ch.push(0);
        ch.extend_from_slice(&(sni_ext.len() as u16).to_be_bytes());
        ch.extend_from_slice(&sni_ext);

        let mut hs = vec![0x01]; // ClientHello
        let hs_len = ch.len() as u32;
        hs.push(((hs_len >> 16) & 0xFF) as u8);
        hs.push(((hs_len >> 8) & 0xFF) as u8);
        hs.push((hs_len & 0xFF) as u8);
        hs.extend_from_slice(&ch);

        let mut record = vec![0x16, 0x03, 0x01];
        record.extend_from_slice(&(hs.len() as u16).to_be_bytes());
        record.extend_from_slice(&hs);

        assert_eq!(peek_tls_sni(&record).as_deref(), Some("example.com"));
        assert_eq!(peek_tls_sni(b"GET / HTTP/1.1"), None);
    }
}
