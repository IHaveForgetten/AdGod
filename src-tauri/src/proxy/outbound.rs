use crate::config::models::{
    AppSettings, OutboundMode, OutboundProtocol, OutboundProxyProfile, ProxyNode,
};
use base64::Engine as _;
use std::net::IpAddr;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboundTarget {
    pub protocol: OutboundProtocol,
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub label: String,
}

impl OutboundTarget {
    pub fn from_profile(p: &OutboundProxyProfile) -> Self {
        Self {
            protocol: p.protocol.clone(),
            host: p.host.trim().to_string(),
            port: p.port,
            username: p.username.clone().filter(|s| !s.is_empty()),
            password: p.password.clone().filter(|s| !s.is_empty()),
            label: if p.name.trim().is_empty() {
                format!("{}:{}", p.host.trim(), p.port)
            } else {
                p.name.clone()
            },
        }
    }

    pub fn from_node(node: &ProxyNode) -> Option<Self> {
        let proto = match node.protocol.to_ascii_lowercase().as_str() {
            "http" => OutboundProtocol::Http,
            "https" => OutboundProtocol::Https,
            "socks5" | "socks5h" | "socks" => OutboundProtocol::Socks5,
            _ => return None,
        };
        if node.server.trim().is_empty() || node.port == 0 {
            return None;
        }
        Some(Self {
            protocol: proto,
            host: node.server.trim().to_string(),
            port: node.port,
            username: node.username.clone().filter(|s| !s.is_empty()),
            password: node.password.clone().filter(|s| !s.is_empty()),
            label: if node.name.trim().is_empty() {
                format!("{}:{}", node.server.trim(), node.port)
            } else {
                node.name.clone()
            },
        })
    }

    pub fn parse_uri(input: &str) -> Result<Self, String> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err("代理地址不能为空".into());
        }
        let normalized = if trimmed.contains("://") {
            trimmed.to_string()
        } else {
            format!("http://{trimmed}")
        };
        let parsed = Url::parse(&normalized).map_err(|e| format!("代理地址格式无效: {e}"))?;
        let protocol = match parsed.scheme().to_ascii_lowercase().as_str() {
            "http" => OutboundProtocol::Http,
            "https" => OutboundProtocol::Https,
            "socks5" | "socks5h" | "socks" => OutboundProtocol::Socks5,
            other => return Err(format!("不支持的代理协议: {other}")),
        };
        let host = parsed
            .host_str()
            .map(|h| h.trim_matches(['[', ']']).to_string())
            .filter(|h| !h.is_empty())
            .ok_or_else(|| "缺少代理主机名".to_string())?;
        let port = parsed.port().unwrap_or(match protocol {
            OutboundProtocol::Http => 8080,
            OutboundProtocol::Https => 443,
            OutboundProtocol::Socks5 => 1080,
        });
        let username = if parsed.username().is_empty() {
            None
        } else {
            Some(parsed.username().to_string())
        };
        let password = parsed.password().map(String::from);
        let label = format!("{host}:{port}");
        Ok(Self {
            protocol,
            host,
            port,
            username,
            password,
            label,
        })
    }

    pub fn to_reqwest_url(&self) -> String {
        let scheme = match self.protocol {
            OutboundProtocol::Http => "http",
            OutboundProtocol::Https => "https",
            // Use socks5h so DNS resolution happens remotely through the SOCKS5 proxy
            OutboundProtocol::Socks5 => "socks5h",
        };
        let host_fmt = if self.host.contains(':') && !self.host.starts_with('[') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        match (&self.username, &self.password) {
            (Some(u), Some(p)) if !u.is_empty() => format!("{scheme}://{u}:{p}@{host_fmt}:{}", self.port),
            (Some(u), None) if !u.is_empty() => format!("{scheme}://{u}@{host_fmt}:{}", self.port),
            _ => format!("{scheme}://{host_fmt}:{}", self.port),
        }
    }

    pub fn is_self_loop(&self, self_host: &str, self_port: u16) -> bool {
        if self.port != self_port {
            return false;
        }
        let h = self.host.to_ascii_lowercase();
        h == "127.0.0.1"
            || h == "localhost"
            || h == "::1"
            || h == "0.0.0.0"
            || h.eq_ignore_ascii_case(self_host)
    }
}

pub fn is_lan_or_loopback(host: &str) -> bool {
    let clean = host
        .trim()
        .trim_end_matches('.')
        .trim_matches(['[', ']'])
        .to_ascii_lowercase();
    if clean == "localhost" || clean.ends_with(".local") || clean.ends_with(".lan") {
        return true;
    }
    if let Ok(ip) = clean.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(v4) => {
                v4.is_loopback()
                    || v4.is_private()
                    || v4.is_link_local()
                    || v4.is_unspecified()
            }
            IpAddr::V6(v6) => {
                v6.is_loopback() || v6.is_unspecified() || v6.is_unique_local() || v6.is_unicast_link_local()
            }
        };
    }
    false
}

fn match_domain_pattern(pattern: &str, host: &str) -> bool {
    let p = pattern.trim().trim_end_matches('.').to_ascii_lowercase();
    if p.is_empty() {
        return false;
    }
    if let Some(suffix) = p.strip_prefix("*.") {
        return host == suffix || host.ends_with(&format!(".{suffix}"));
    }
    if let Some(prefix) = p.strip_suffix(".*") {
        return host.starts_with(&format!("{prefix}."));
    }
    host == p || host.ends_with(&format!(".{p}"))
}

pub fn resolve_active_target(settings: &AppSettings) -> Option<OutboundTarget> {
    let ob = &settings.outbound_proxy;
    let self_host = &settings.network.proxy_host;
    let self_port = settings.network.proxy_port;

    if !ob.enabled || ob.mode == OutboundMode::Direct {
        return None;
    }

    let selected_node_name = ob
        .selected_node_id
        .as_deref()
        .and_then(|id| ob.nodes.iter().find(|n| n.id == id))
        .map(|n| n.name.clone());

    // Priority 1: Managed local Mihomo core
    let candidate = if ob.managed_core.enabled && ob.managed_core.mixed_port > 0 {
        Some(OutboundTarget {
            protocol: OutboundProtocol::Http,
            host: "127.0.0.1".into(),
            port: ob.managed_core.mixed_port,
            username: None,
            password: None,
            label: selected_node_name
                .map(|n| format!("Core · {n}"))
                .unwrap_or_else(|| format!("Mihomo :{}", ob.managed_core.mixed_port)),
        })
    // Priority 2: External Clash / Mihomo Controller API linked proxy port
    } else if ob.clash_api.enabled {
        let port_target = ob.clash_api.proxy_port.filter(|&p| p > 0).map(|p| {
            OutboundTarget {
                protocol: OutboundProtocol::Http,
                host: "127.0.0.1".into(),
                port: p,
                username: None,
                password: None,
                label: ob
                    .selected_group_name
                    .as_deref()
                    .and_then(|gn| ob.groups.iter().find(|g| g.name == gn))
                    .map(|g| format!("Clash · {}", g.selected))
                    .unwrap_or_else(|| format!("Clash :{p}")),
            }
        });
        port_target.or_else(|| {
            ob.auto_detected_proxy
                .as_deref()
                .and_then(|u| OutboundTarget::parse_uri(u).ok())
        })
    } else {
        match ob.mode {
            OutboundMode::Direct => return None,
            OutboundMode::AutoChain => ob
                .auto_detected_proxy
                .as_deref()
                .and_then(|u| OutboundTarget::parse_uri(u).ok())
                .or_else(|| {
                    ob.selected_node_id
                        .as_deref()
                        .and_then(|id| ob.nodes.iter().find(|n| n.id == id))
                        .and_then(OutboundTarget::from_node)
                })
                .or_else(|| {
                    ob.selected_profile_id
                        .as_deref()
                        .and_then(|id| ob.profiles.iter().find(|p| p.id == id))
                        .map(OutboundTarget::from_profile)
                }),
            OutboundMode::Global | OutboundMode::Rules => ob
                .selected_node_id
                .as_deref()
                .and_then(|id| ob.nodes.iter().find(|n| n.id == id))
                .and_then(OutboundTarget::from_node)
                .or_else(|| {
                    ob.selected_profile_id
                        .as_deref()
                        .and_then(|id| ob.profiles.iter().find(|p| p.id == id))
                        .map(OutboundTarget::from_profile)
                })
                .or_else(|| {
                    ob.auto_detected_proxy
                        .as_deref()
                        .and_then(|u| OutboundTarget::parse_uri(u).ok())
                }),
        }
    }?;

    if candidate.is_self_loop(self_host, self_port) {
        return None;
    }
    Some(candidate)
}

pub async fn test_tcp_latency(host: &str, port: u16) -> Result<u64, String> {
    if host.trim().is_empty() || port == 0 {
        return Err("节点地址或端口无效".into());
    }
    let start = Instant::now();
    let res = tokio::time::timeout(
        Duration::from_secs(4),
        TcpStream::connect((host.trim(), port)),
    )
    .await;
    match res {
        Ok(Ok(_stream)) => Ok(start.elapsed().as_millis() as u64),
        Ok(Err(e)) => Err(format!("TCP 连接失败: {e}")),
        Err(_) => Err("TCP 连接超时".into()),
    }
}

pub fn should_use_proxy(host: &str, settings: &AppSettings) -> bool {
    let ob = &settings.outbound_proxy;
    if resolve_active_target(settings).is_none() {
        return false;
    }
    let clean = host
        .trim()
        .trim_end_matches('.')
        .trim_matches(['[', ']'])
        .to_ascii_lowercase();

    if ob.bypass_lan && is_lan_or_loopback(&clean) {
        return false;
    }

    match ob.mode {
        OutboundMode::Direct => false,
        OutboundMode::AutoChain | OutboundMode::Global => {
            !ob.direct_domains.iter().any(|p| match_domain_pattern(p, &clean))
        }
        OutboundMode::Rules => {
            if ob.proxy_domains.iter().any(|p| match_domain_pattern(p, &clean)) {
                return true;
            }
            if ob.direct_domains.iter().any(|p| match_domain_pattern(p, &clean)) {
                return false;
            }
            if ob.bypass_china_cn && (clean == "cn" || clean.ends_with(".cn")) {
                return false;
            }
            true
        }
    }
}

pub fn active_internal_proxy_url(settings: &AppSettings) -> Option<String> {
    if !settings.outbound_proxy.proxy_internal_traffic {
        return None;
    }
    resolve_active_target(settings).map(|t| t.to_reqwest_url())
}

pub async fn connect_tcp_for_host(
    host: &str,
    port: u16,
    settings: &AppSettings,
) -> Result<(TcpStream, bool), String> {
    if should_use_proxy(host, settings) {
        if let Some(target) = resolve_active_target(settings) {
            let res = tokio::time::timeout(
                Duration::from_secs(10),
                connect_via_outbound(&target, host, port),
            )
            .await;
            match res {
                Ok(Ok(stream)) => return Ok((stream, true)),
                Ok(Err(e)) => {
                    tracing::warn!(
                        "Outbound proxy {} failed for {host}:{port}: {e}",
                        target.label
                    );
                    if !settings.outbound_proxy.fallback_to_direct {
                        return Err(e);
                    }
                }
                Err(_) => {
                    tracing::warn!(
                        "Outbound proxy {} timed out for {host}:{port}",
                        target.label
                    );
                    if !settings.outbound_proxy.fallback_to_direct {
                        return Err("上游代理连接超时".into());
                    }
                }
            }
        }
    }

    let stream = tokio::time::timeout(Duration::from_secs(10), TcpStream::connect((host, port)))
        .await
        .map_err(|_| format!("直连超时: {host}:{port}"))?
        .map_err(|e| format!("直连失败 {host}:{port}: {e}"))?;
    Ok((stream, false))
}

async fn connect_via_outbound(
    target: &OutboundTarget,
    host: &str,
    port: u16,
) -> Result<TcpStream, String> {
    match target.protocol {
        OutboundProtocol::Http | OutboundProtocol::Https => {
            connect_via_http_proxy(target, host, port).await
        }
        OutboundProtocol::Socks5 => connect_via_socks5_proxy(target, host, port).await,
    }
}

async fn connect_via_http_proxy(
    target: &OutboundTarget,
    host: &str,
    port: u16,
) -> Result<TcpStream, String> {
    let mut stream = TcpStream::connect((target.host.as_str(), target.port))
        .await
        .map_err(|e| format!("连接 HTTP 代理失败: {e}"))?;
    let dest = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    };
    let mut req = format!("CONNECT {dest} HTTP/1.1\r\nHost: {dest}\r\n");
    if let Some(user) = &target.username {
        let pass = target.password.as_deref().unwrap_or("");
        let token = base64::engine::general_purpose::STANDARD.encode(format!("{user}:{pass}"));
        req.push_str(&format!("Proxy-Authorization: Basic {token}\r\n"));
    }
    req.push_str("\r\n");
    stream
        .write_all(req.as_bytes())
        .await
        .map_err(|e| format!("发送 CONNECT 失败: {e}"))?;

    let mut resp_buf = Vec::with_capacity(1024);
    let mut byte = [0u8; 1];
    while resp_buf.len() < 8192 {
        let n = stream
            .read(&mut byte)
            .await
            .map_err(|e| format!("读取代理响应失败: {e}"))?;
        if n == 0 {
            return Err("代理意外断开连接".into());
        }
        resp_buf.push(byte[0]);
        if resp_buf.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    let header_str = String::from_utf8_lossy(&resp_buf);
    let first_line = header_str.lines().next().unwrap_or("");
    let status_ok = first_line
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse::<u16>().ok())
        .map(|code| (200..300).contains(&code))
        .unwrap_or(false);
    if !status_ok {
        return Err(format!("HTTP 代理拒绝 CONNECT: {first_line}"));
    }
    Ok(stream)
}

async fn connect_via_socks5_proxy(
    target: &OutboundTarget,
    host: &str,
    port: u16,
) -> Result<TcpStream, String> {
    let mut stream = TcpStream::connect((target.host.as_str(), target.port))
        .await
        .map_err(|e| format!("连接 SOCKS5 代理失败: {e}"))?;

    let has_auth = target.username.is_some();
    if has_auth {
        stream
            .write_all(&[0x05, 0x02, 0x00, 0x02])
            .await
            .map_err(|e| e.to_string())?;
    } else {
        stream
            .write_all(&[0x05, 0x01, 0x00])
            .await
            .map_err(|e| e.to_string())?;
    }

    let mut choice = [0u8; 2];
    stream
        .read_exact(&mut choice)
        .await
        .map_err(|e| format!("SOCKS5 握手读取失败: {e}"))?;
    if choice[0] != 0x05 {
        return Err("上游不是有效的 SOCKS5 服务器".into());
    }

    if choice[1] == 0x02 {
        let user = target.username.as_deref().unwrap_or("").as_bytes();
        let pass = target.password.as_deref().unwrap_or("").as_bytes();
        let mut auth = Vec::with_capacity(3 + user.len() + pass.len());
        auth.push(0x01);
        auth.push(user.len().min(255) as u8);
        auth.extend_from_slice(&user[..user.len().min(255)]);
        auth.push(pass.len().min(255) as u8);
        auth.extend_from_slice(&pass[..pass.len().min(255)]);
        stream.write_all(&auth).await.map_err(|e| e.to_string())?;
        let mut auth_resp = [0u8; 2];
        stream
            .read_exact(&mut auth_resp)
            .await
            .map_err(|e| format!("SOCKS5 认证失败: {e}"))?;
        if auth_resp[1] != 0x00 {
            return Err("SOCKS5 用户名或密码错误".into());
        }
    } else if choice[1] != 0x00 {
        return Err("SOCKS5 服务器拒绝认证方式".into());
    }

    // Send CONNECT with domain ATYP=0x03 for remote DNS
    let clean_host = host.trim_matches(['[', ']']).as_bytes();
    if clean_host.len() > 255 {
        return Err("目标域名过长".into());
    }
    let mut cmd = Vec::with_capacity(7 + clean_host.len());
    cmd.extend_from_slice(&[0x05, 0x01, 0x00, 0x03, clean_host.len() as u8]);
    cmd.extend_from_slice(clean_host);
    cmd.extend_from_slice(&port.to_be_bytes());
    stream.write_all(&cmd).await.map_err(|e| e.to_string())?;

    let mut head = [0u8; 4];
    stream
        .read_exact(&mut head)
        .await
        .map_err(|e| format!("SOCKS5 响应读取失败: {e}"))?;
    if head[1] != 0x00 {
        return Err(format!("SOCKS5 CONNECT 失败，错误码: {}", head[1]));
    }
    match head[3] {
        0x01 => {
            let mut rest = [0u8; 6];
            stream.read_exact(&mut rest).await.map_err(|e| e.to_string())?;
        }
        0x03 => {
            let mut len = [0u8; 1];
            stream.read_exact(&mut len).await.map_err(|e| e.to_string())?;
            let mut rest = vec![0u8; len[0] as usize + 2];
            stream.read_exact(&mut rest).await.map_err(|e| e.to_string())?;
        }
        0x04 => {
            let mut rest = [0u8; 18];
            stream.read_exact(&mut rest).await.map_err(|e| e.to_string())?;
        }
        _ => return Err("SOCKS5 返回未知地址类型".into()),
    }
    Ok(stream)
}

pub async fn test_outbound_target(target: &OutboundTarget) -> Result<u64, String> {
    let proxy = reqwest::Proxy::all(target.to_reqwest_url())
        .map_err(|e| format!("代理 URL 无效: {e}"))?;
    let client = reqwest::Client::builder()
        .proxy(proxy)
        .timeout(Duration::from_secs(6))
        .build()
        .map_err(|e| format!("创建测试客户端失败: {e}"))?;

    let start = Instant::now();
    let res = client.head("http://www.gstatic.com/generate_204").send().await;
    if res.is_ok() {
        return Ok(start.elapsed().as_millis() as u64);
    }
    let start2 = Instant::now();
    client
        .head("http://captive.apple.com/hotspot-detect.html")
        .send()
        .await
        .map_err(|e| format!("代理连通性测试失败: {e}"))?;
    Ok(start2.elapsed().as_millis() as u64)
}

pub async fn probe_common_local_ports(self_port: u16) -> Option<String> {
    const PORTS: &[u16] = &[7890, 7897, 10809, 10808, 1080, 1087];
    for &p in PORTS {
        if p == self_port {
            continue;
        }
        let addr = format!("127.0.0.1:{p}");
        if tokio::time::timeout(Duration::from_millis(120), TcpStream::connect(&addr))
            .await
            .map(|r| r.is_ok())
            .unwrap_or(false)
        {
            let scheme = if p == 1080 || p == 10808 {
                "socks5"
            } else {
                "http"
            };
            return Some(format!("{scheme}://127.0.0.1:{p}"));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proxy_uris_and_prevents_self_loop() {
        let p1 = OutboundTarget::parse_uri("127.0.0.1:7890").unwrap();
        assert_eq!(p1.protocol, OutboundProtocol::Http);
        assert_eq!(p1.port, 7890);
        assert_eq!(p1.to_reqwest_url(), "http://127.0.0.1:7890");
        assert!(!p1.is_self_loop("127.0.0.1", 18080));
        assert!(p1.is_self_loop("127.0.0.1", 7890));

        let p2 = OutboundTarget::parse_uri("socks5://alice:secret@proxy.example.com:1080").unwrap();
        assert_eq!(p2.protocol, OutboundProtocol::Socks5);
        assert_eq!(p2.username.as_deref(), Some("alice"));
        assert_eq!(p2.password.as_deref(), Some("secret"));
        assert_eq!(p2.to_reqwest_url(), "socks5h://alice:secret@proxy.example.com:1080");
    }

    #[test]
    fn evaluates_all_four_routing_modes() {
        let mut settings = AppSettings::default();
        settings.outbound_proxy.enabled = true;
        settings.outbound_proxy.auto_detected_proxy = Some("http://127.0.0.1:7890".into());

        // AutoChain: LAN bypassed, internet proxied
        settings.outbound_proxy.mode = OutboundMode::AutoChain;
        assert!(!should_use_proxy("127.0.0.1", &settings));
        assert!(!should_use_proxy("192.168.1.5", &settings));
        assert!(should_use_proxy("example.com", &settings));

        // Direct: never proxied
        settings.outbound_proxy.mode = OutboundMode::Direct;
        assert!(!should_use_proxy("example.com", &settings));

        // Rules: .cn direct, google.com proxied
        settings.outbound_proxy.mode = OutboundMode::Rules;
        settings.outbound_proxy.bypass_china_cn = true;
        assert!(!should_use_proxy("www.gov.cn", &settings));
        assert!(should_use_proxy("www.google.com", &settings));
        assert!(should_use_proxy("unknown-global.org", &settings));

        // Global: ignores .cn unless explicitly in direct_domains
        settings.outbound_proxy.mode = OutboundMode::Global;
        settings.outbound_proxy.direct_domains = vec!["localhost".into()];
        assert!(should_use_proxy("www.gov.cn", &settings));
        assert!(!should_use_proxy("localhost", &settings));
    }

    #[test]
    fn disabled_outbound_proxy_always_returns_none() {
        let mut settings = AppSettings::default();
        settings.outbound_proxy.enabled = false;
        settings.outbound_proxy.mode = OutboundMode::Global;
        settings.outbound_proxy.auto_detected_proxy = Some("http://127.0.0.1:7890".into());
        assert!(resolve_active_target(&settings).is_none());
        assert!(!should_use_proxy("www.google.com", &settings));

        settings.outbound_proxy.managed_core.enabled = true;
        settings.outbound_proxy.managed_core.mixed_port = 17890;
        assert!(resolve_active_target(&settings).is_none());

        settings.outbound_proxy.managed_core.enabled = false;
        settings.outbound_proxy.clash_api.enabled = true;
        settings.outbound_proxy.clash_api.proxy_port = Some(7890);
        assert!(resolve_active_target(&settings).is_none());
    }
}
