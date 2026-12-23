use crate::config::models::{DnsProtocol, DnsServerPreset};
use hickory_proto::op::{Message, MessageType, OpCode, Query};
use hickory_proto::rr::{Name, RecordType};
use std::net::{IpAddr, SocketAddr};
use std::str::FromStr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};
use tokio_rustls::TlsConnector;

pub async fn forward_query(
    server: &DnsServerPreset,
    query_wire: &[u8],
    proxy_url: Option<&str>,
) -> Result<Vec<u8>, String> {
    match server.protocol {
        DnsProtocol::Doh => forward_doh(server, query_wire, proxy_url).await,
        DnsProtocol::Dot => forward_dot(server, query_wire).await,
        DnsProtocol::Udp => forward_udp(server, query_wire).await,
    }
}

async fn forward_doh(
    server: &DnsServerPreset,
    query_wire: &[u8],
    proxy_url: Option<&str>,
) -> Result<Vec<u8>, String> {
    if let Some(p_url) = proxy_url {
        if let Ok(proxy) = reqwest::Proxy::all(p_url) {
            if let Ok(client) = reqwest::Client::builder()
                .proxy(proxy)
                .timeout(Duration::from_secs(5))
                .build()
            {
                if let Ok(resp) = client
                    .post(&server.endpoint)
                    .header("content-type", "application/dns-message")
                    .header("accept", "application/dns-message")
                    .body(query_wire.to_vec())
                    .send()
                    .await
                {
                    if resp.status().is_success() {
                        if let Ok(bytes) = resp.bytes().await {
                            return Ok(bytes.to_vec());
                        }
                    }
                }
            }
        }
    }

    let mut builder = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5));
    // Bootstrap IP prevents circular DNS lookups when resolving the DoH endpoint itself
    if let (Ok(parsed), Some(ip_str)) = (url::Url::parse(&server.endpoint), &server.bootstrap_ip) {
        if let (Some(host), Ok(ip)) = (parsed.host_str(), ip_str.parse::<IpAddr>()) {
            let port = parsed.port_or_known_default().unwrap_or(443);
            builder = builder.resolve(host, SocketAddr::new(ip, port));
        }
    }
    let client = builder.build().map_err(|e| format!("DoH client err: {e}"))?;
    let resp = client
        .post(&server.endpoint)
        .header("content-type", "application/dns-message")
        .header("accept", "application/dns-message")
        .body(query_wire.to_vec())
        .send()
        .await
        .map_err(|e| format!("DoH request failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("DoH HTTP {}", resp.status()));
    }
    resp.bytes()
        .await
        .map(|b| b.to_vec())
        .map_err(|e| format!("DoH read error: {e}"))
}

async fn forward_dot(server: &DnsServerPreset, query_wire: &[u8]) -> Result<Vec<u8>, String> {
    let host_raw = server
        .endpoint
        .trim()
        .trim_start_matches("tls://")
        .split('/')
        .next()
        .unwrap_or("");
    let (host, port) = if let Some((h, p)) = host_raw.rsplit_once(':') {
        (h, p.parse::<u16>().unwrap_or(853))
    } else {
        (host_raw, 853u16)
    };

    let target_addr: SocketAddr = if let Some(ip_str) = &server.bootstrap_ip {
        if let Ok(ip) = ip_str.parse::<IpAddr>() {
            SocketAddr::new(ip, port)
        } else {
            tokio::net::lookup_host((host, port))
                .await
                .map_err(|e| format!("DoT lookup failed: {e}"))?
                .next()
                .ok_or_else(|| "DoT host has no addresses".to_string())?
        }
    } else {
        tokio::net::lookup_host((host, port))
            .await
            .map_err(|e| format!("DoT lookup failed: {e}"))?
            .next()
            .ok_or_else(|| "DoT host has no addresses".to_string())?
    };

    let mut root_store = RootCertStore::empty();
    root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let tls_cfg = ClientConfig::builder()
        .with_root_certificates(root_store)
        .with_no_client_auth();
    let connector = TlsConnector::from(Arc::new(tls_cfg));
    let server_name =
        ServerName::try_from(host.to_string()).map_err(|_| "Invalid DoT server name".to_string())?;

    let tcp = tokio::time::timeout(Duration::from_secs(4), TcpStream::connect(target_addr))
        .await
        .map_err(|_| "DoT TCP connect timeout".to_string())?
        .map_err(|e| format!("DoT TCP connect error: {e}"))?;
    let mut tls = tokio::time::timeout(Duration::from_secs(4), connector.connect(server_name, tcp))
        .await
        .map_err(|_| "DoT TLS timeout".to_string())?
        .map_err(|e| format!("DoT TLS error: {e}"))?;

    let len = (query_wire.len() as u16).to_be_bytes();
    tls.write_all(&len).await.map_err(|e| e.to_string())?;
    tls.write_all(query_wire).await.map_err(|e| e.to_string())?;
    tls.flush().await.map_err(|e| e.to_string())?;

    let mut resp_len_buf = [0u8; 2];
    tokio::time::timeout(Duration::from_secs(4), tls.read_exact(&mut resp_len_buf))
        .await
        .map_err(|_| "DoT read length timeout".to_string())?
        .map_err(|e| format!("DoT read length err: {e}"))?;
    let resp_len = u16::from_be_bytes(resp_len_buf) as usize;
    let mut buf = vec![0u8; resp_len];
    tokio::time::timeout(Duration::from_secs(4), tls.read_exact(&mut buf))
        .await
        .map_err(|_| "DoT read body timeout".to_string())?
        .map_err(|e| format!("DoT read body err: {e}"))?;
    Ok(buf)
}

async fn forward_udp(server: &DnsServerPreset, query_wire: &[u8]) -> Result<Vec<u8>, String> {
    let endpoint = server.endpoint.trim().trim_start_matches("udp://");
    let addr: SocketAddr = if endpoint.contains(':') {
        endpoint.parse().map_err(|e| format!("Invalid UDP DNS addr: {e}"))?
    } else {
        format!("{endpoint}:53")
            .parse()
            .map_err(|e| format!("Invalid UDP DNS addr: {e}"))?
    };

    let bind_addr = if addr.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    let sock = UdpSocket::bind(bind_addr).await.map_err(|e| e.to_string())?;
    sock.send_to(query_wire, addr).await.map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 4096];
    let (n, _) = tokio::time::timeout(Duration::from_secs(4), sock.recv_from(&mut buf))
        .await
        .map_err(|_| "UDP DNS timeout".to_string())?
        .map_err(|e| e.to_string())?;
    buf.truncate(n);
    Ok(buf)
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

pub async fn measure_server_latency(
    server: &DnsServerPreset,
    proxy_url: Option<&str>,
) -> Result<u64, String> {
    let query = build_a_query("example.com", 0x1337)?;
    let start = Instant::now();
    let _ = forward_query(server, &query, proxy_url).await?;
    Ok(start.elapsed().as_millis() as u64)
}
