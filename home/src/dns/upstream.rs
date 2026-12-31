use crate::config::models::{DnsConfig, UpstreamMode};
use arc_swap::ArcSwap;
use dashmap::DashMap;
use hickory_proto::op::{Edns, Message, MessageType, OpCode, Query, ResponseCode};
use hickory_proto::rr::rdata::opt::{ClientSubnet, EdnsOption};
use hickory_proto::rr::{Name, RData, RecordType};
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::str::FromStr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio::task::JoinSet;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};
use tokio_rustls::TlsConnector;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpstreamProto {
    Udp,
    Tcp,
    Doh,
    Dot,
    Doq,
    NxDomain, // "#" sentinel
}

#[derive(Debug, Clone)]
pub struct ParsedUpstream {
    pub raw: String,
    pub domains: Vec<String>, // empty => default upstream; "" inside => unqualified domains ([//])
    pub proto: UpstreamProto,
    pub addr: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpstreamTestResult {
    pub upstream: String,
    pub ok: bool,
    pub latency_ms: Option<u64>,
    pub error: Option<String>,
}

struct UpstreamState {
    default_upstreams: Vec<ParsedUpstream>,
    domain_upstreams: Vec<(String, ParsedUpstream)>, // sorted longest suffix first
    unqualified_upstreams: Vec<ParsedUpstream>,
    local_ptr_upstreams: Vec<ParsedUpstream>,
    fallback_upstreams: Vec<ParsedUpstream>,
    bootstrap_ips: Vec<IpAddr>,
    mode: UpstreamMode,
    proxy_url: Option<String>,
    timeout: Duration,
    use_private_ptr: bool,
}

#[derive(Clone)]
pub struct UpstreamRouter {
    state: Arc<ArcSwap<UpstreamState>>,
    rtt_ms: Arc<DashMap<String, f64>>,
    tls_client_cfg: Arc<ClientConfig>,
    bootstrap_cache: Arc<DashMap<String, (Vec<IpAddr>, Instant)>>,
}

impl UpstreamRouter {
    pub fn new(cfg: &DnsConfig) -> Self {
        let mut root_store = RootCertStore::empty();
        root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let tls_cfg = ClientConfig::builder()
            .with_root_certificates(root_store)
            .with_no_client_auth();

        Self {
            state: Arc::new(ArcSwap::from_pointee(Self::compile(cfg))),
            rtt_ms: Arc::new(DashMap::new()),
            tls_client_cfg: Arc::new(tls_cfg),
            bootstrap_cache: Arc::new(DashMap::new()),
        }
    }

    pub fn reload(&self, cfg: &DnsConfig) {
        self.state.store(Arc::new(Self::compile(cfg)));
    }

    fn compile(cfg: &DnsConfig) -> UpstreamState {
        let mut default_upstreams = Vec::new();
        let mut domain_upstreams = Vec::new();
        let mut unqualified_upstreams = Vec::new();

        for line in &cfg.upstream_dns {
            if let Some(parsed) = parse_upstream_line(line) {
                if parsed.domains.is_empty() {
                    default_upstreams.push(parsed);
                } else {
                    for d in &parsed.domains {
                        if d.is_empty() {
                            unqualified_upstreams.push(parsed.clone());
                        } else {
                            domain_upstreams.push((d.clone(), parsed.clone()));
                        }
                    }
                }
            }
        }
        // Sort longest domain suffix first for specific routing
        domain_upstreams.sort_by(|a, b| b.0.len().cmp(&a.0.len()));

        let local_ptr_upstreams = cfg
            .local_ptr_upstreams
            .iter()
            .filter_map(|l| parse_upstream_line(l))
            .collect();
        let fallback_upstreams = cfg
            .fallback_dns
            .iter()
            .filter_map(|l| parse_upstream_line(l))
            .collect();

        let bootstrap_ips = cfg
            .bootstrap_dns
            .iter()
            .filter_map(|s| {
                let clean = s.trim().trim_start_matches("udp://").split(':').next()?;
                clean.parse::<IpAddr>().ok()
            })
            .collect();

        let proxy_url = {
            let p = cfg.upstream_proxy.trim();
            if p.is_empty() {
                None
            } else {
                Some(p.to_string())
            }
        };

        UpstreamState {
            default_upstreams,
            domain_upstreams,
            unqualified_upstreams,
            local_ptr_upstreams,
            fallback_upstreams,
            bootstrap_ips,
            mode: cfg.upstream_mode,
            proxy_url,
            timeout: Duration::from_secs(cfg.upstream_timeout_secs.clamp(1, 30)),
            use_private_ptr: cfg.use_private_ptr_resolvers,
        }
    }

    pub fn select_upstreams(
        &self,
        domain: &str,
        client_custom: &[String],
    ) -> (Vec<ParsedUpstream>, bool) {
        let st = self.state.load();
        let clean = domain.trim().trim_end_matches('.').to_ascii_lowercase();

        // Client-specific upstreams take precedence for non-domain-pinned queries
        if !client_custom.is_empty() {
            let custom: Vec<ParsedUpstream> = client_custom
                .iter()
                .filter_map(|l| parse_upstream_line(l))
                .collect();
            if !custom.is_empty() {
                let matched_domain: Vec<ParsedUpstream> = custom
                    .iter()
                    .filter(|u| {
                        u.domains
                            .iter()
                            .any(|d| !d.is_empty() && (clean == *d || clean.ends_with(&format!(".{d}"))))
                    })
                    .cloned()
                    .collect();
                if !matched_domain.is_empty() {
                    return (matched_domain, true);
                }
                let defaults: Vec<ParsedUpstream> =
                    custom.into_iter().filter(|u| u.domains.is_empty()).collect();
                if !defaults.is_empty() {
                    return (defaults, false);
                }
            }
        }

        // Private PTR resolution
        if st.use_private_ptr && is_private_ptr_domain(&clean) && !st.local_ptr_upstreams.is_empty()
        {
            return (st.local_ptr_upstreams.clone(), true);
        }

        // Unqualified hostnames: [//]...
        if !clean.contains('.') && !st.unqualified_upstreams.is_empty() {
            return (st.unqualified_upstreams.clone(), true);
        }

        // Domain-specific routing: [/example.cn/]223.5.5.5
        let mut matched: Vec<ParsedUpstream> = Vec::new();
        let mut best_len: Option<usize> = None;
        for (suffix, up) in &st.domain_upstreams {
            if clean == *suffix || clean.ends_with(&format!(".{suffix}")) {
                match best_len {
                    None => {
                        best_len = Some(suffix.len());
                        matched.push(up.clone());
                    }
                    Some(l) if l == suffix.len() => {
                        matched.push(up.clone());
                    }
                    Some(_) => break,
                }
            }
        }
        if !matched.is_empty() {
            return (matched, true);
        }

        (st.default_upstreams.clone(), false)
    }

    pub async fn resolve(
        &self,
        domain: &str,
        query_wire: &[u8],
        client_custom: &[String],
    ) -> Result<(Vec<u8>, String), String> {
        let st = self.state.load_full();
        let (candidates, _is_domain_specific) = self.select_upstreams(domain, client_custom);

        if candidates.is_empty() {
            if !st.fallback_upstreams.is_empty() {
                return self
                    .dispatch_group(&st.fallback_upstreams, query_wire, &st, UpstreamMode::Parallel)
                    .await;
            }
            return Err("No upstream DNS servers configured".to_string());
        }

        // Handle explicit "#" NXDOMAIN rule
        if candidates.iter().any(|u| u.proto == UpstreamProto::NxDomain) {
            let resp = build_nxdomain_wire(query_wire)?;
            return Ok((resp, "# (NXDOMAIN)".to_string()));
        }

        match self
            .dispatch_group(&candidates, query_wire, &st, st.mode)
            .await
        {
            Ok(ok) => Ok(ok),
            Err(primary_err) => {
                if !st.fallback_upstreams.is_empty() {
                    self.dispatch_group(
                        &st.fallback_upstreams,
                        query_wire,
                        &st,
                        UpstreamMode::Parallel,
                    )
                    .await
                    .map_err(|fb_err| format!("Primary failed ({primary_err}); fallback failed ({fb_err})"))
                } else {
                    Err(primary_err)
                }
            }
        }
    }

    async fn dispatch_group(
        &self,
        candidates: &[ParsedUpstream],
        query_wire: &[u8],
        st: &UpstreamState,
        mode: UpstreamMode,
    ) -> Result<(Vec<u8>, String), String> {
        if candidates.len() == 1 {
            let u = &candidates[0];
            let wire = self.forward_one(u, query_wire, st).await?;
            return Ok((wire, u.addr.clone()));
        }

        match mode {
            UpstreamMode::LoadBalance => {
                // Sort by lowest EWMA RTT (unseen get a fair 50ms initial estimate)
                let mut ordered: Vec<&ParsedUpstream> = candidates.iter().collect();
                ordered.sort_by(|a, b| {
                    let ra = self.rtt_ms.get(&a.addr).map(|v| *v).unwrap_or(50.0);
                    let rb = self.rtt_ms.get(&b.addr).map(|v| *v).unwrap_or(50.0);
                    ra.partial_cmp(&rb).unwrap_or(std::cmp::Ordering::Equal)
                });
                let mut last_err = String::from("No upstream succeeded");
                for u in ordered {
                    match self.forward_one(u, query_wire, st).await {
                        Ok(wire) => return Ok((wire, u.addr.clone())),
                        Err(e) => {
                            // Penalize failing upstream RTT
                            self.rtt_ms.insert(u.addr.clone(), 5000.0);
                            last_err = e;
                        }
                    }
                }
                Err(last_err)
            }
            UpstreamMode::Parallel => {
                let mut set = JoinSet::new();
                for u in candidates.iter().cloned() {
                    let router = self.clone();
                    let q = query_wire.to_vec();
                    let bootstrap = st.bootstrap_ips.clone();
                    let proxy = st.proxy_url.clone();
                    let timeout = st.timeout;
                    set.spawn(async move {
                        let res = router
                            .forward_one_raw(&u, &q, &bootstrap, proxy.as_deref(), timeout)
                            .await;
                        (u.addr, res)
                    });
                }
                let mut last_err = String::from("All parallel upstreams failed");
                while let Some(joined) = set.join_next().await {
                    if let Ok((addr, Ok(wire))) = joined {
                        set.abort_all();
                        return Ok((wire, addr));
                    } else if let Ok((_, Err(e))) = joined {
                        last_err = e;
                    }
                }
                Err(last_err)
            }
            UpstreamMode::FastestAddr => {
                let mut set = JoinSet::new();
                for u in candidates.iter().cloned() {
                    let router = self.clone();
                    let q = query_wire.to_vec();
                    let bootstrap = st.bootstrap_ips.clone();
                    let proxy = st.proxy_url.clone();
                    let timeout = st.timeout;
                    set.spawn(async move {
                        let res = router
                            .forward_one_raw(&u, &q, &bootstrap, proxy.as_deref(), timeout)
                            .await;
                        (u.addr, res)
                    });
                }
                let mut results = Vec::new();
                let mut last_err = String::from("All upstreams failed");
                while let Some(joined) = set.join_next().await {
                    if let Ok((addr, Ok(wire))) = joined {
                        results.push((addr, wire));
                    } else if let Ok((_, Err(e))) = joined {
                        last_err = e;
                    }
                }
                if results.is_empty() {
                    return Err(last_err);
                }
                // Pick the response containing the IP with lowest TCP 443 connect latency (capped probe)
                if results.len() > 1 {
                    let mut best = results[0].clone();
                    let mut best_rtt = Duration::from_secs(10);
                    for (addr, wire) in &results {
                        if let Some(ip) = extract_first_ip(wire) {
                            let start = Instant::now();
                            let probe = tokio::time::timeout(
                                Duration::from_millis(250),
                                TcpStream::connect(SocketAddr::new(ip, 443)),
                            )
                            .await;
                            if matches!(probe, Ok(Ok(_))) {
                                let d = start.elapsed();
                                if d < best_rtt {
                                    best_rtt = d;
                                    best = (addr.clone(), wire.clone());
                                }
                            }
                        }
                    }
                    return Ok((best.1, best.0));
                }
                let (addr, wire) = results.remove(0);
                Ok((wire, addr))
            }
        }
    }

    async fn forward_one(
        &self,
        u: &ParsedUpstream,
        query_wire: &[u8],
        st: &UpstreamState,
    ) -> Result<Vec<u8>, String> {
        self.forward_one_raw(
            u,
            query_wire,
            &st.bootstrap_ips,
            st.proxy_url.as_deref(),
            st.timeout,
        )
        .await
    }

    async fn forward_one_raw(
        &self,
        u: &ParsedUpstream,
        query_wire: &[u8],
        bootstrap_ips: &[IpAddr],
        proxy_url: Option<&str>,
        timeout: Duration,
    ) -> Result<Vec<u8>, String> {
        let start = Instant::now();
        let res = match u.proto {
            UpstreamProto::NxDomain => build_nxdomain_wire(query_wire),
            UpstreamProto::Udp => self.forward_udp(&u.addr, query_wire, bootstrap_ips, timeout).await,
            UpstreamProto::Tcp => self.forward_tcp(&u.addr, query_wire, bootstrap_ips, timeout).await,
            UpstreamProto::Doh => self.forward_doh(&u.addr, query_wire, bootstrap_ips, proxy_url, timeout).await,
            UpstreamProto::Dot => self.forward_dot(&u.addr, query_wire, bootstrap_ips, timeout).await,
            UpstreamProto::Doq => self.forward_doq(&u.addr, query_wire, bootstrap_ips, timeout).await,
        };
        if res.is_ok() {
            let elapsed = start.elapsed().as_secs_f64() * 1000.0;
            let prev = self.rtt_ms.get(&u.addr).map(|v| *v).unwrap_or(elapsed);
            self.rtt_ms.insert(u.addr.clone(), prev * 0.7 + elapsed * 0.3);
        }
        res
    }

    async fn resolve_bootstrap(&self, host: &str, bootstrap_ips: &[IpAddr]) -> Result<IpAddr, String> {
        if let Ok(ip) = host.parse::<IpAddr>() {
            return Ok(ip);
        }
        let key = host.to_ascii_lowercase();
        if let Some(entry) = self.bootstrap_cache.get(&key) {
            if entry.1 > Instant::now() && !entry.0.is_empty() {
                return Ok(entry.0[0]);
            }
        }
        let query = build_a_query(host, 0x7711)?;
        for &bs_ip in bootstrap_ips {
            let addr = SocketAddr::new(bs_ip, 53);
            let bind = if bs_ip.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
            if let Ok(sock) = UdpSocket::bind(bind).await {
                if sock.send_to(&query, addr).await.is_ok() {
                    let mut buf = vec![0u8; 2048];
                    if let Ok(Ok((n, _))) =
                        tokio::time::timeout(Duration::from_secs(2), sock.recv_from(&mut buf)).await
                    {
                        let ips = extract_all_ips(&buf[..n]);
                        if !ips.is_empty() {
                            self.bootstrap_cache
                                .insert(key, (ips.clone(), Instant::now() + Duration::from_secs(600)));
                            return Ok(ips[0]);
                        }
                    }
                }
            }
        }
        // Fallback to OS resolver if bootstrap fails
        let mut addrs = tokio::net::lookup_host((host, 53))
            .await
            .map_err(|e| format!("Bootstrap DNS failed for {host}: {e}"))?;
        addrs
            .next()
            .map(|s| s.ip())
            .ok_or_else(|| format!("No IP resolved for {host}"))
    }

    async fn parse_host_port_addr(
        &self,
        raw: &str,
        default_port: u16,
        bootstrap_ips: &[IpAddr],
    ) -> Result<(String, SocketAddr), String> {
        let stripped = raw
            .trim()
            .trim_start_matches("udp://")
            .trim_start_matches("tcp://")
            .trim_start_matches("tls://")
            .trim_start_matches("quic://")
            .split('/')
            .next()
            .unwrap_or("")
            .trim();
        let (host, port) = if stripped.starts_with('[') {
            if let Some(end) = stripped.find(']') {
                let h = &stripped[1..end];
                let p = stripped[end + 1..]
                    .strip_prefix(':')
                    .and_then(|s| s.parse::<u16>().ok())
                    .unwrap_or(default_port);
                (h.to_string(), p)
            } else {
                (stripped.to_string(), default_port)
            }
        } else if let Some((h, p)) = stripped.rsplit_once(':') {
            if p.parse::<u16>().is_ok() && !h.contains(':') {
                (h.to_string(), p.parse::<u16>().unwrap())
            } else {
                (stripped.to_string(), default_port)
            }
        } else {
            (stripped.to_string(), default_port)
        };

        let ip = self.resolve_bootstrap(&host, bootstrap_ips).await?;
        Ok((host, SocketAddr::new(ip, port)))
    }

    async fn forward_udp(
        &self,
        addr_str: &str,
        query_wire: &[u8],
        bootstrap_ips: &[IpAddr],
        timeout: Duration,
    ) -> Result<Vec<u8>, String> {
        let (_, addr) = self.parse_host_port_addr(addr_str, 53, bootstrap_ips).await?;
        let bind = if addr.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
        let sock = UdpSocket::bind(bind).await.map_err(|e| e.to_string())?;
        sock.send_to(query_wire, addr).await.map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; 4096];
        let (n, _) = tokio::time::timeout(timeout, sock.recv_from(&mut buf))
            .await
            .map_err(|_| format!("UDP upstream {addr} timeout"))?
            .map_err(|e| e.to_string())?;
        buf.truncate(n);
        // Retry over TCP if truncated (TC bit)
        if let Ok(msg) = Message::from_vec(&buf) {
            if msg.truncated() {
                return self.forward_tcp(addr_str, query_wire, bootstrap_ips, timeout).await;
            }
        }
        Ok(buf)
    }

    async fn forward_tcp(
        &self,
        addr_str: &str,
        query_wire: &[u8],
        bootstrap_ips: &[IpAddr],
        timeout: Duration,
    ) -> Result<Vec<u8>, String> {
        let (_, addr) = self.parse_host_port_addr(addr_str, 53, bootstrap_ips).await?;
        let mut stream = tokio::time::timeout(timeout, TcpStream::connect(addr))
            .await
            .map_err(|_| format!("TCP upstream {addr} connect timeout"))?
            .map_err(|e| e.to_string())?;
        let len = (query_wire.len() as u16).to_be_bytes();
        stream.write_all(&len).await.map_err(|e| e.to_string())?;
        stream.write_all(query_wire).await.map_err(|e| e.to_string())?;
        stream.flush().await.map_err(|e| e.to_string())?;

        let mut rlen_buf = [0u8; 2];
        tokio::time::timeout(timeout, stream.read_exact(&mut rlen_buf))
            .await
            .map_err(|_| format!("TCP upstream {addr} read timeout"))?
            .map_err(|e| e.to_string())?;
        let rlen = u16::from_be_bytes(rlen_buf) as usize;
        let mut buf = vec![0u8; rlen];
        tokio::time::timeout(timeout, stream.read_exact(&mut buf))
            .await
            .map_err(|_| format!("TCP upstream {addr} body timeout"))?
            .map_err(|e| e.to_string())?;
        Ok(buf)
    }

    async fn forward_doh(
        &self,
        endpoint: &str,
        query_wire: &[u8],
        bootstrap_ips: &[IpAddr],
        proxy_url: Option<&str>,
        timeout: Duration,
    ) -> Result<Vec<u8>, String> {
        let mut builder = reqwest::Client::builder().timeout(timeout);
        if let Some(p) = proxy_url {
            if let Ok(proxy) = reqwest::Proxy::all(p) {
                builder = builder.proxy(proxy);
            }
        } else {
            builder = builder.no_proxy();
            if let Ok(parsed) = url::Url::parse(endpoint) {
                if let Some(host) = parsed.host_str() {
                    if host.parse::<IpAddr>().is_err() {
                        if let Ok(ip) = self.resolve_bootstrap(host, bootstrap_ips).await {
                            let port = parsed.port_or_known_default().unwrap_or(443);
                            builder = builder.resolve(host, SocketAddr::new(ip, port));
                        }
                    }
                }
            }
        }
        let client = builder.build().map_err(|e| format!("DoH client err: {e}"))?;
        let resp = client
            .post(endpoint)
            .header("content-type", "application/dns-message")
            .header("accept", "application/dns-message")
            .body(query_wire.to_vec())
            .send()
            .await
            .map_err(|e| format!("DoH {endpoint} failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("DoH {endpoint} HTTP {}", resp.status()));
        }
        resp.bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| format!("DoH read error: {e}"))
    }

    async fn forward_dot(
        &self,
        endpoint: &str,
        query_wire: &[u8],
        bootstrap_ips: &[IpAddr],
        timeout: Duration,
    ) -> Result<Vec<u8>, String> {
        let (host, addr) = self.parse_host_port_addr(endpoint, 853, bootstrap_ips).await?;
        let connector = TlsConnector::from(self.tls_client_cfg.clone());
        let server_name =
            ServerName::try_from(host).map_err(|_| "Invalid DoT server name".to_string())?;
        let tcp = tokio::time::timeout(timeout, TcpStream::connect(addr))
            .await
            .map_err(|_| format!("DoT {addr} connect timeout"))?
            .map_err(|e| e.to_string())?;
        let mut tls = tokio::time::timeout(timeout, connector.connect(server_name, tcp))
            .await
            .map_err(|_| format!("DoT {addr} TLS timeout"))?
            .map_err(|e| format!("DoT TLS error: {e}"))?;
        let len = (query_wire.len() as u16).to_be_bytes();
        tls.write_all(&len).await.map_err(|e| e.to_string())?;
        tls.write_all(query_wire).await.map_err(|e| e.to_string())?;
        tls.flush().await.map_err(|e| e.to_string())?;
        let mut rlen_buf = [0u8; 2];
        tokio::time::timeout(timeout, tls.read_exact(&mut rlen_buf))
            .await
            .map_err(|_| "DoT read length timeout".to_string())?
            .map_err(|e| e.to_string())?;
        let rlen = u16::from_be_bytes(rlen_buf) as usize;
        let mut buf = vec![0u8; rlen];
        tokio::time::timeout(timeout, tls.read_exact(&mut buf))
            .await
            .map_err(|_| "DoT read body timeout".to_string())?
            .map_err(|e| e.to_string())?;
        Ok(buf)
    }

    #[cfg(feature = "doq")]
    async fn forward_doq(
        &self,
        endpoint: &str,
        query_wire: &[u8],
        bootstrap_ips: &[IpAddr],
        timeout: Duration,
    ) -> Result<Vec<u8>, String> {
        let (host, addr) = self.parse_host_port_addr(endpoint, 853, bootstrap_ips).await?;
        let mut tls_cfg = (*self.tls_client_cfg).clone();
        tls_cfg.alpn_protocols = vec![b"doq".to_vec()];
        let quic_crypto = quinn::crypto::rustls::QuicClientConfig::try_from(tls_cfg)
            .map_err(|e| format!("DoQ crypto config error: {e}"))?;
        let client_cfg = quinn::ClientConfig::new(Arc::new(quic_crypto));
        let bind_addr: SocketAddr = if addr.is_ipv4() {
            "0.0.0.0:0".parse().unwrap()
        } else {
            "[::]:0".parse().unwrap()
        };
        let mut ep = quinn::Endpoint::client(bind_addr).map_err(|e| format!("DoQ bind err: {e}"))?;
        ep.set_default_client_config(client_cfg);
        let conn = tokio::time::timeout(timeout, ep.connect(addr, &host).map_err(|e| e.to_string())?)
            .await
            .map_err(|_| "DoQ connect timeout".to_string())?
            .map_err(|e| format!("DoQ connect err: {e}"))?;
        let (mut send, mut recv) = conn.open_bi().await.map_err(|e| format!("DoQ open_bi: {e}"))?;
        // RFC 9250: DoQ message ID MUST be 0
        let mut framed = Vec::with_capacity(2 + query_wire.len());
        framed.extend_from_slice(&(query_wire.len() as u16).to_be_bytes());
        framed.extend_from_slice(query_wire);
        if framed.len() >= 4 {
            framed[2] = 0;
            framed[3] = 0;
        }
        send.write_all(&framed).await.map_err(|e| e.to_string())?;
        let _ = send.finish();

        let resp_bytes = tokio::time::timeout(timeout, recv.read_to_end(65536))
            .await
            .map_err(|_| "DoQ read timeout".to_string())?
            .map_err(|e| format!("DoQ read err: {e}"))?;
        conn.close(0u32.into(), b"done");
        if resp_bytes.len() < 2 {
            return Err("DoQ short response".to_string());
        }
        let msg_len = u16::from_be_bytes([resp_bytes[0], resp_bytes[1]]) as usize;
        if resp_bytes.len() < 2 + msg_len {
            return Err("DoQ truncated response".to_string());
        }
        let mut body = resp_bytes[2..2 + msg_len].to_vec();
        // Restore caller's tx_id
        if body.len() >= 2 && query_wire.len() >= 2 {
            body[0] = query_wire[0];
            body[1] = query_wire[1];
        }
        Ok(body)
    }

    #[cfg(not(feature = "doq"))]
    async fn forward_doq(
        &self,
        _endpoint: &str,
        _query_wire: &[u8],
        _bootstrap_ips: &[IpAddr],
        _timeout: Duration,
    ) -> Result<Vec<u8>, String> {
        Err("DoQ support is disabled in this build (--no-default-features)".to_string())
    }

    pub async fn test_upstreams(&self, upstreams: &[String]) -> Vec<UpstreamTestResult> {
        let st = self.state.load_full();
        let query = match build_a_query("example.com", 0x1337) {
            Ok(q) => q,
            Err(e) => {
                return upstreams
                    .iter()
                    .map(|u| UpstreamTestResult {
                        upstream: u.clone(),
                        ok: false,
                        latency_ms: None,
                        error: Some(e.clone()),
                    })
                    .collect();
            }
        };
        let mut out = Vec::with_capacity(upstreams.len());
        for line in upstreams {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let Some(parsed) = parse_upstream_line(trimmed) else {
                out.push(UpstreamTestResult {
                    upstream: trimmed.to_string(),
                    ok: false,
                    latency_ms: None,
                    error: Some("Invalid upstream syntax".to_string()),
                });
                continue;
            };
            if parsed.proto == UpstreamProto::NxDomain {
                out.push(UpstreamTestResult {
                    upstream: trimmed.to_string(),
                    ok: true,
                    latency_ms: Some(0),
                    error: None,
                });
                continue;
            }
            let start = Instant::now();
            match self.forward_one(&parsed, &query, &st).await {
                Ok(_) => out.push(UpstreamTestResult {
                    upstream: trimmed.to_string(),
                    ok: true,
                    latency_ms: Some(start.elapsed().as_millis() as u64),
                    error: None,
                }),
                Err(e) => out.push(UpstreamTestResult {
                    upstream: trimmed.to_string(),
                    ok: false,
                    latency_ms: None,
                    error: Some(e),
                }),
            }
        }
        out
    }
}

pub fn parse_upstream_line(line: &str) -> Option<ParsedUpstream> {
    let trimmed = line.trim();
    if trimmed.is_empty() || (trimmed.starts_with('#') && trimmed != "#") {
        return None;
    }

    let (domains, addr_part) = if let Some(rest) = trimmed.strip_prefix("[/") {
        let end = rest.find(']')?;
        let dom_raw = &rest[..end];
        let target = rest[end + 1..].trim();
        let domains = if dom_raw == "/" {
            vec![String::new()] // [//] unqualified
        } else {
            dom_raw
                .split('/')
                .map(|s| s.trim().trim_end_matches('.').to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .collect()
        };
        (domains, target)
    } else {
        (Vec::new(), trimmed)
    };

    if addr_part.is_empty() {
        return None;
    }

    let lower = addr_part.to_ascii_lowercase();
    let proto = if addr_part == "#" {
        UpstreamProto::NxDomain
    } else if lower.starts_with("https://") {
        UpstreamProto::Doh
    } else if lower.starts_with("tls://") {
        UpstreamProto::Dot
    } else if lower.starts_with("quic://") {
        UpstreamProto::Doq
    } else if lower.starts_with("tcp://") {
        UpstreamProto::Tcp
    } else {
        UpstreamProto::Udp
    };

    Some(ParsedUpstream {
        raw: trimmed.to_string(),
        domains,
        proto,
        addr: addr_part.to_string(),
    })
}

pub fn is_private_ptr_domain(domain_lower: &str) -> bool {
    domain_lower.ends_with(".in-addr.arpa")
        && (domain_lower.ends_with(".10.in-addr.arpa")
            || domain_lower.ends_with(".168.192.in-addr.arpa")
            || domain_lower.ends_with(".1.127.in-addr.arpa")
            || (16..=31).any(|o| domain_lower.ends_with(&format!(".{o}.172.in-addr.arpa"))))
}

pub fn attach_ecs_subnet(msg: &mut Message, ecs_ip: IpAddr) -> String {
    let prefix = match ecs_ip {
        IpAddr::V4(_) => 24u8,
        IpAddr::V6(_) => 56u8,
    };
    let masked = match ecs_ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            IpAddr::V4(Ipv4Addr::new(o[0], o[1], o[2], 0))
        }
        IpAddr::V6(v6) => {
            let s = v6.segments();
            IpAddr::V6(std::net::Ipv6Addr::new(s[0], s[1], s[2], s[3] & 0xff00, 0, 0, 0, 0))
        }
    };
    let subnet = ClientSubnet::new(masked, prefix, 0);
    let mut edns = msg.extensions().clone().unwrap_or_else(Edns::new);
    edns.options_mut().insert(EdnsOption::Subnet(subnet));
    msg.set_edns(edns);
    format!("{masked}/{prefix}")
}

pub fn build_a_query(domain: &str, tx_id: u16) -> Result<Vec<u8>, String> {
    let mut msg = Message::new();
    msg.set_id(tx_id);
    msg.set_message_type(MessageType::Query);
    msg.set_op_code(OpCode::Query);
    msg.set_recursion_desired(true);
    let fqdn = if domain.ends_with('.') {
        domain.to_string()
    } else {
        format!("{domain}.")
    };
    let name = Name::from_str(&fqdn).map_err(|e| e.to_string())?;
    msg.add_query(Query::query(name, RecordType::A));
    msg.to_vec().map_err(|e| e.to_string())
}

fn build_nxdomain_wire(query_wire: &[u8]) -> Result<Vec<u8>, String> {
    let req = Message::from_vec(query_wire).map_err(|e| e.to_string())?;
    let mut resp = Message::new();
    resp.set_id(req.id());
    resp.set_message_type(MessageType::Response);
    resp.set_op_code(req.op_code());
    resp.set_recursion_desired(req.recursion_desired());
    resp.set_recursion_available(true);
    resp.set_response_code(ResponseCode::NXDomain);
    if let Some(q) = req.queries().first() {
        resp.add_query(q.clone());
    }
    resp.to_vec().map_err(|e| e.to_string())
}

fn extract_first_ip(wire: &[u8]) -> Option<IpAddr> {
    let msg = Message::from_vec(wire).ok()?;
    for rec in msg.answers() {
        match rec.data() {
            RData::A(ip) => return Some(IpAddr::V4(ip.0)),
            RData::AAAA(ip) => return Some(IpAddr::V6(ip.0)),
            _ => {}
        }
    }
    None
}

fn extract_all_ips(wire: &[u8]) -> Vec<IpAddr> {
    let Ok(msg) = Message::from_vec(wire) else {
        return Vec::new();
    };
    let mut ips = Vec::new();
    for rec in msg.answers() {
        match rec.data() {
            RData::A(ip) => ips.push(IpAddr::V4(ip.0)),
            RData::AAAA(ip) => ips.push(IpAddr::V6(ip.0)),
            _ => {}
        }
    }
    ips
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_upstream_routing_and_selects_longest_suffix() {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let mut cfg = DnsConfig::default();
        cfg.upstream_dns = vec![
            "# comment line".into(),
            "https://cloudflare-dns.com/dns-query".into(),
            "[/cn/baidu.com/]223.5.5.5".into(),
            "[/sub.cn/]tls://dns.alidns.com".into(),
            "[/ads.test/]#".into(),
            "[//]192.168.1.1".into(),
        ];
        let router = UpstreamRouter::new(&cfg);

        let (u1, pinned1) = router.select_upstreams("www.example.com", &[]);
        assert!(!pinned1);
        assert_eq!(u1[0].proto, UpstreamProto::Doh);

        let (u2, pinned2) = router.select_upstreams("foo.cn", &[]);
        assert!(pinned2);
        assert_eq!(u2[0].addr, "223.5.5.5");

        let (u3, pinned3) = router.select_upstreams("a.sub.cn", &[]);
        assert!(pinned3);
        assert_eq!(u3[0].proto, UpstreamProto::Dot);

        let (u4, _) = router.select_upstreams("x.ads.test", &[]);
        assert_eq!(u4[0].proto, UpstreamProto::NxDomain);

        let (u5, pinned5) = router.select_upstreams("nas", &[]);
        assert!(pinned5);
        assert_eq!(u5[0].addr, "192.168.1.1");
    }

    #[test]
    fn attaches_ecs_subnet_option() {
        let q = build_a_query("example.com", 0x1234).unwrap();
        let mut msg = Message::from_vec(&q).unwrap();
        let bucket = attach_ecs_subnet(&mut msg, "203.0.113.42".parse().unwrap());
        assert_eq!(bucket, "203.0.113.0/24");
        let wire = msg.to_vec().unwrap();
        let decoded = Message::from_vec(&wire).unwrap();
        assert!(decoded.extensions().is_some());
    }
}
