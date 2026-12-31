use crate::config::models::{AppSettings, DnsBlockingMode, DnsServerPreset};
use crate::dns::cache::{DnsCache, DnsCacheStats};
use crate::dns::filter::DnsFilterEngine;
use crate::dns::upstream::{build_a_query, forward_query};
use crate::engine::company_db::lookup_company_owned;
use crate::telemetry::log_bus::{FilterLogEvent, LogBus, LogStatus};
use crate::telemetry::sqlite::{StatKind, StatsDb};
use hickory_proto::op::{Message, MessageType, ResponseCode};
use hickory_proto::rr::rdata::{A, AAAA};
use hickory_proto::rr::{RData, Record, RecordType};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::Path;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, UdpSocket};
use tokio::sync::Mutex as AsyncMutex;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

struct RunningDns {
    port: u16,
    cancel: CancellationToken,
    handles: Vec<JoinHandle<()>>,
}

#[derive(Clone)]
pub struct DnsService {
    filter: DnsFilterEngine,
    cache: DnsCache,
    settings: Arc<RwLock<AppSettings>>,
    log_bus: LogBus,
    stats_db: StatsDb,
    running: Arc<AsyncMutex<Option<RunningDns>>>,
    stop_token: Arc<RwLock<CancellationToken>>,
}

impl DnsService {
    pub fn new(
        settings: &AppSettings,
        data_dir: &Path,
        log_bus: LogBus,
        stats_db: StatsDb,
    ) -> Self {
        Self {
            filter: DnsFilterEngine::new(&settings.dns, data_dir),
            cache: DnsCache::new(settings.dns.cache_size),
            settings: Arc::new(RwLock::new(settings.clone())),
            log_bus,
            stats_db,
            running: Arc::new(AsyncMutex::new(None)),
            stop_token: Arc::new(RwLock::new(CancellationToken::new())),
        }
    }

    pub fn sync_settings(&self, settings: &AppSettings, data_dir: &Path) {
        if let Ok(mut guard) = self.settings.write() {
            *guard = settings.clone();
        }
        self.filter.reload(&settings.dns, data_dir);
    }

    pub fn update_settings_only(&self, settings: &AppSettings) {
        if let Ok(mut guard) = self.settings.write() {
            *guard = settings.clone();
        }
    }

    pub fn rule_count(&self) -> usize {
        self.filter.rule_count()
    }

    pub fn cache_stats(&self) -> DnsCacheStats {
        self.cache.stats()
    }

    pub fn clear_cache(&self) {
        self.cache.clear();
    }

    pub fn is_domain_blocked(&self, domain: &str) -> Option<String> {
        let cfg = self.settings.read().ok()?;
        if !cfg.protection_enabled || !cfg.dns.enabled {
            return None;
        }
        self.filter.check_domain(domain)
    }

    fn current_server(&self) -> Option<(DnsServerPreset, DnsBlockingMode, bool, bool, Option<String>)> {
        let cfg = self.settings.read().ok()?;
        let active = cfg.protection_enabled && cfg.dns.enabled;
        let server = cfg
            .dns
            .servers
            .iter()
            .find(|s| s.id == cfg.dns.selected_server_id)
            .or_else(|| cfg.dns.servers.first())
            .cloned()?;
        let proxy_url = crate::proxy::outbound::active_internal_proxy_url(&cfg);
        Some((
            server,
            cfg.dns.blocking_mode.clone(),
            cfg.dns.cache_enabled,
            active,
            proxy_url,
        ))
    }

    pub async fn start_listener(&self, port: u16) {
        let mut slot = self.running.lock().await;
        if let Some(cur) = slot.as_ref() {
            if cur.port == port
                && !cur.cancel.is_cancelled()
                && cur.handles.iter().any(|h| !h.is_finished())
            {
                return;
            }
        }
        if let Some(prev) = slot.take() {
            prev.cancel.cancel();
            for h in prev.handles {
                let _ = tokio::time::timeout(Duration::from_secs(2), h).await;
            }
        }

        let token = CancellationToken::new();
        if let Ok(mut guard) = self.stop_token.write() {
            *guard = token.clone();
        }

        let bind_addr: SocketAddr = SocketAddr::from(([127, 0, 0, 1], port));
        let svc_udp = self.clone();
        let tok_udp = token.clone();
        let h_udp = tokio::spawn(async move {
            match UdpSocket::bind(bind_addr).await {
                Ok(sock) => {
                    let sock = Arc::new(sock);
                    let mut buf = vec![0u8; 4096];
                    loop {
                        tokio::select! {
                            _ = tok_udp.cancelled() => break,
                            res = sock.recv_from(&mut buf) => {
                                match res {
                                    Ok((n, peer)) => {
                                        let query = buf[..n].to_vec();
                                        let s = sock.clone();
                                        let svc = svc_udp.clone();
                                        tokio::spawn(async move {
                                            if let Some(resp) = svc.handle_wire_query(&query, "DNS-UDP").await {
                                                let _ = s.send_to(&resp, peer).await;
                                            }
                                        });
                                    }
                                    Err(e) => {
                                        tracing::warn!("DNS UDP recv error: {e}");
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
                Err(e) => {
                    tracing::warn!("DNS UDP bind {bind_addr} failed: {e}");
                }
            }
        });

        let svc_tcp = self.clone();
        let tok_tcp = token.clone();
        let h_tcp = tokio::spawn(async move {
            if let Ok(listener) = TcpListener::bind(bind_addr).await {
                loop {
                    tokio::select! {
                        _ = tok_tcp.cancelled() => break,
                        res = listener.accept() => {
                            if let Ok((mut stream, _)) = res {
                                let svc = svc_tcp.clone();
                                tokio::spawn(async move {
                                    let mut len_buf = [0u8; 2];
                                    if stream.read_exact(&mut len_buf).await.is_ok() {
                                        let len = u16::from_be_bytes(len_buf) as usize;
                                        let mut q = vec![0u8; len];
                                        if stream.read_exact(&mut q).await.is_ok() {
                                            if let Some(resp) = svc.handle_wire_query(&q, "DNS-TCP").await {
                                                let rlen = (resp.len() as u16).to_be_bytes();
                                                let _ = stream.write_all(&rlen).await;
                                                let _ = stream.write_all(&resp).await;
                                            }
                                        }
                                    }
                                });
                            }
                        }
                    }
                }
            }
        });

        *slot = Some(RunningDns {
            port,
            cancel: token,
            handles: vec![h_udp, h_tcp],
        });
    }

    pub fn stop_listener(&self) {
        if let Ok(guard) = self.stop_token.read() {
            guard.cancel();
        }
    }

    pub async fn handle_wire_query(&self, query_wire: &[u8], proto_label: &str) -> Option<Vec<u8>> {
        let start = Instant::now();
        let req = Message::from_vec(query_wire).ok()?;
        let tx_id = req.id();
        let query = req.queries().first()?;
        let domain = query.name().to_utf8().trim_end_matches('.').to_string();
        let qtype = query.query_type();
        let qtype_u16: u16 = qtype.into();
        let (company, category) = lookup_company_owned(&domain);

        let (server, mode, cache_enabled, active, proxy_url) = self.current_server()?;

        if active {
            if let Some(rule) = self.filter.check_domain(&domain) {
                let resp = synthesize_blocked_response(&req, &mode);
                let dur = start.elapsed().as_millis() as u64;
                self.log_bus.push(FilterLogEvent::new(
                    proto_label,
                    format!("{qtype:?}"),
                    &domain,
                    &domain,
                    "dns",
                    LogStatus::Blocked,
                    None,
                    "System DNS",
                    &company,
                    &category,
                    Some(rule),
                    Some("DNS 过滤列表".to_string()),
                    vec![],
                    256,
                    dur,
                ));
                self.stats_db.record(
                    StatKind::DnsBlocked,
                    &company,
                    &category,
                    "System DNS",
                    "",
                    &domain,
                    256,
                );
                return Some(resp);
            }
        }

        if cache_enabled {
            if let Some(cached) = self.cache.get(&domain, qtype_u16, tx_id) {
                let dur = start.elapsed().as_millis() as u64;
                self.log_bus.push(FilterLogEvent::new(
                    proto_label,
                    format!("{qtype:?}"),
                    &domain,
                    &domain,
                    "dns",
                    LogStatus::Allowed,
                    None,
                    "System DNS",
                    &company,
                    &category,
                    None,
                    Some("DNS Cache".to_string()),
                    vec!["Served from cache".to_string()],
                    0,
                    dur,
                ));
                self.stats_db.record(
                    StatKind::Allowed,
                    &company,
                    &category,
                    "System DNS",
                    "",
                    &domain,
                    0,
                );
                return Some(cached);
            }
        }

        match forward_query(&server, query_wire, proxy_url.as_deref()).await {
            Ok(resp_wire) => {
                if cache_enabled {
                    let ttl = Message::from_vec(&resp_wire)
                        .ok()
                        .and_then(|m| m.answers().iter().map(|r| r.ttl()).min())
                        .unwrap_or(60);
                    self.cache.insert(&domain, qtype_u16, resp_wire.clone(), ttl);
                }
                let dur = start.elapsed().as_millis() as u64;
                self.log_bus.push(FilterLogEvent::new(
                    proto_label,
                    format!("{qtype:?}"),
                    &domain,
                    &domain,
                    "dns",
                    LogStatus::Allowed,
                    None,
                    "System DNS",
                    &company,
                    &category,
                    None,
                    Some(server.name),
                    vec![],
                    0,
                    dur,
                ));
                self.stats_db.record(
                    StatKind::Allowed,
                    &company,
                    &category,
                    "System DNS",
                    "",
                    &domain,
                    0,
                );
                Some(resp_wire)
            }
            Err(err) => {
                tracing::debug!("DNS upstream error for {domain}: {err}");
                let mut servfail = Message::new();
                servfail.set_id(tx_id);
                servfail.set_message_type(MessageType::Response);
                servfail.set_response_code(ResponseCode::ServFail);
                servfail.add_query(query.clone());
                servfail.to_vec().ok()
            }
        }
    }

    /// Resolve a host through AdGod's encrypted DNS (DoH/DoT/UDP) + cache, falling back quickly to system DNS.
    pub async fn resolve_ip(&self, host: &str) -> Result<Vec<IpAddr>, String> {
        if let Ok(ip) = host.parse::<IpAddr>() {
            return Ok(vec![ip]);
        }
        if crate::proxy::outbound::is_lan_or_loopback(host) {
            if host.eq_ignore_ascii_case("localhost") {
                return Ok(vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]);
            }
            let addrs = tokio::net::lookup_host((host, 80))
                .await
                .map_err(|e| format!("System DNS lookup failed: {e}"))?;
            let ips: Vec<IpAddr> = addrs.map(|s| s.ip()).collect();
            return if ips.is_empty() {
                Err("No IP addresses resolved".to_string())
            } else {
                Ok(ips)
            };
        }
        if let Some((server, _, cache_enabled, active, proxy_url)) = self.current_server() {
            if active {
                if let Ok(query) = build_a_query(host, 0x4242) {
                    let wire = if cache_enabled {
                        if let Some(c) = self.cache.get(host, RecordType::A.into(), 0x4242) {
                            Some(c)
                        } else {
                            let fresh = tokio::time::timeout(
                                Duration::from_millis(1500),
                                forward_query(&server, &query, proxy_url.as_deref()),
                            )
                            .await
                            .ok()
                            .and_then(|r| r.ok());
                            if let Some(ref w) = fresh {
                                let ttl = Message::from_vec(w)
                                    .ok()
                                    .and_then(|m| m.answers().iter().map(|r| r.ttl()).min())
                                    .unwrap_or(60);
                                self.cache.insert(host, RecordType::A.into(), w.clone(), ttl);
                            }
                            fresh
                        }
                    } else {
                        tokio::time::timeout(
                            Duration::from_millis(1500),
                            forward_query(&server, &query, proxy_url.as_deref()),
                        )
                        .await
                        .ok()
                        .and_then(|r| r.ok())
                    };

                    if let Some(w) = wire {
                        if let Ok(msg) = Message::from_vec(&w) {
                            let mut ips = Vec::new();
                            for rec in msg.answers() {
                                if let RData::A(ip) = rec.data() {
                                    ips.push(IpAddr::V4(ip.0));
                                } else if let RData::AAAA(ip) = rec.data() {
                                    ips.push(IpAddr::V6(ip.0));
                                }
                            }
                            if !ips.is_empty() {
                                return Ok(ips);
                            }
                        }
                    }
                }
            }
        }
        // Fallback to OS DNS lookup
        let addrs = tokio::net::lookup_host((host, 80))
            .await
            .map_err(|e| format!("System DNS lookup failed: {e}"))?;
        let ips: Vec<IpAddr> = addrs.map(|s| s.ip()).collect();
        if ips.is_empty() {
            Err("No IP addresses resolved".to_string())
        } else {
            Ok(ips)
        }
    }
}

pub fn synthesize_blocked_response(req: &Message, mode: &DnsBlockingMode) -> Vec<u8> {
    let mut resp = Message::new();
    resp.set_id(req.id());
    resp.set_message_type(MessageType::Response);
    resp.set_op_code(req.op_code());
    resp.set_recursion_desired(req.recursion_desired());
    resp.set_recursion_available(true);

    if let Some(q) = req.queries().first() {
        resp.add_query(q.clone());
        match mode {
            DnsBlockingMode::NxDomain => {
                resp.set_response_code(ResponseCode::NXDomain);
            }
            DnsBlockingMode::ZeroIp => {
                resp.set_response_code(ResponseCode::NoError);
                match q.query_type() {
                    RecordType::A => {
                        let rec = Record::from_rdata(
                            q.name().clone(),
                            60,
                            RData::A(A(Ipv4Addr::UNSPECIFIED)),
                        );
                        resp.add_answer(rec);
                    }
                    RecordType::AAAA => {
                        let rec = Record::from_rdata(
                            q.name().clone(),
                            60,
                            RData::AAAA(AAAA(Ipv6Addr::UNSPECIFIED)),
                        );
                        resp.add_answer(rec);
                    }
                    _ => {
                        resp.set_response_code(ResponseCode::NXDomain);
                    }
                }
            }
        }
    }
    resp.to_vec().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dns::upstream::build_a_query;

    #[test]
    fn synthesizes_zero_ip_and_nxdomain_and_caches() {
        let q_bytes = build_a_query("doubleclick.net", 0xABCD).unwrap();
        let q_msg = Message::from_vec(&q_bytes).unwrap();

        let zero_bytes = synthesize_blocked_response(&q_msg, &DnsBlockingMode::ZeroIp);
        let zero_msg = Message::from_vec(&zero_bytes).unwrap();
        assert_eq!(zero_msg.id(), 0xABCD);
        assert_eq!(zero_msg.response_code(), ResponseCode::NoError);
        assert_eq!(zero_msg.answers().len(), 1);
        assert_eq!(
            zero_msg.answers()[0].data(),
            &RData::A(A(Ipv4Addr::UNSPECIFIED))
        );

        let nx_bytes = synthesize_blocked_response(&q_msg, &DnsBlockingMode::NxDomain);
        let nx_msg = Message::from_vec(&nx_bytes).unwrap();
        assert_eq!(nx_msg.response_code(), ResponseCode::NXDomain);

        let cache = DnsCache::new(64);
        cache.insert("example.com", RecordType::A.into(), zero_bytes, 60);
        let hit = cache.get("example.com", RecordType::A.into(), 0x1122).unwrap();
        let hit_msg = Message::from_vec(&hit).unwrap();
        assert_eq!(hit_msg.id(), 0x1122);
        assert_eq!(cache.stats().hits, 1);
    }
}
