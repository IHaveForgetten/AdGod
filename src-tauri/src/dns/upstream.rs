use crate::config::models::{DnsProtocol, DnsServerPreset};
use hickory_proto::op::{Message, MessageType, OpCode, Query};
use hickory_proto::rr::{Name, RecordType};
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, SocketAddr};
use std::str::FromStr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio_rustls::rustls::client::danger::{
    HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier,
};
use tokio_rustls::rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use tokio_rustls::rustls::{
    self, ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme,
};
use tokio_rustls::TlsConnector;

#[derive(Debug)]
struct NoCertVerification;

impl ServerCertVerifier for NoCertVerification {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![
            SignatureScheme::RSA_PKCS1_SHA256,
            SignatureScheme::RSA_PKCS1_SHA384,
            SignatureScheme::RSA_PKCS1_SHA512,
            SignatureScheme::ECDSA_NISTP256_SHA256,
            SignatureScheme::ECDSA_NISTP384_SHA384,
            SignatureScheme::ECDSA_NISTP521_SHA512,
            SignatureScheme::RSA_PSS_SHA256,
            SignatureScheme::RSA_PSS_SHA384,
            SignatureScheme::RSA_PSS_SHA512,
            SignatureScheme::ED25519,
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdGodHomeDnsAddresses {
    pub udp: String,
    pub tcp: String,
    pub doh: Option<String>,
    pub dot: Option<String>,
    pub doq: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdGodHomeProbeResult {
    pub endpoint_url: String,
    pub name: String,
    pub version: String,
    pub initialized: bool,
    pub protection_enabled: bool,
    pub dns_addresses: AdGodHomeDnsAddresses,
    pub auth_required_for_stats: bool,
    #[serde(default)]
    pub doq_supported: bool,
}

fn build_home_probe_candidates(raw: &str) -> Vec<String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Vec::new();
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return vec![format!("{trimmed}/api/v1/info")];
    }
    let has_explicit_port = if trimmed.starts_with('[') {
        trimmed.contains("]:")
    } else {
        trimmed.matches(':').count() == 1
    };
    if has_explicit_port {
        vec![
            format!("http://{trimmed}/api/v1/info"),
            format!("https://{trimmed}/api/v1/info"),
        ]
    } else {
        vec![
            format!("http://{trimmed}:3000/api/v1/info"),
            format!("http://{trimmed}/api/v1/info"),
            format!("https://{trimmed}/api/v1/info"),
            format!("https://{trimmed}:3000/api/v1/info"),
        ]
    }
}

pub async fn probe_adgod_home(
    address: &str,
    api_token: Option<&str>,
    allow_insecure_tls: bool,
) -> Result<AdGodHomeProbeResult, String> {
    let candidates = build_home_probe_candidates(address);
    if candidates.is_empty() {
        return Err("请输入 AdGod Home 地址或局域网 IP".into());
    }
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(4))
        .danger_accept_invalid_certs(allow_insecure_tls)
        .build()
        .map_err(|e| format!("创建探测客户端失败: {e}"))?;

    let token = api_token
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let mut last_err = String::new();

    for url in candidates {
        let mut req = client.get(&url);
        if let Some(t) = token {
            req = req.header("Authorization", format!("Bearer {t}"));
        }
        match req.send().await {
            Ok(resp) if resp.status().is_success() => {
                match resp.json::<serde_json::Value>().await {
                    Ok(v) => {
                        let base_url = url
                            .strip_suffix("/api/v1/info")
                            .unwrap_or(&url)
                            .to_string();
                        let dns_obj = &v["dnsAddresses"];
                        let udp = dns_obj["udp"].as_str().unwrap_or("").to_string();
                        let tcp = dns_obj["tcp"].as_str().unwrap_or("").to_string();
                        if udp.is_empty() && dns_obj["doh"].is_null() && dns_obj["dot"].is_null() {
                            last_err = format!("响应缺少 dnsAddresses ({base_url})");
                            continue;
                        }
                        return Ok(AdGodHomeProbeResult {
                            endpoint_url: base_url,
                            name: v["name"].as_str().unwrap_or("AdGod Home").to_string(),
                            version: v["version"].as_str().unwrap_or("").to_string(),
                            initialized: v["initialized"].as_bool().unwrap_or(true),
                            protection_enabled: v["protectionEnabled"].as_bool().unwrap_or(false),
                            dns_addresses: AdGodHomeDnsAddresses {
                                udp,
                                tcp,
                                doh: dns_obj["doh"].as_str().map(String::from),
                                dot: dns_obj["dot"].as_str().map(String::from),
                                doq: dns_obj["doq"].as_str().map(String::from),
                            },
                            auth_required_for_stats: v["authRequiredForStats"]
                                .as_bool()
                                .unwrap_or(false),
                            doq_supported: v["doqSupported"].as_bool().unwrap_or(false),
                        });
                    }
                    Err(e) => {
                        last_err = format!("解析 JSON 失败: {e}");
                    }
                }
            }
            Ok(resp) => {
                last_err = format!("HTTP {} ({url})", resp.status());
            }
            Err(e) => {
                last_err = format!("{url}: {e}");
            }
        }
    }

    Err(format!("未能连接到 AdGod Home：{last_err}"))
}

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
    let parsed_url = url::Url::parse(&server.endpoint).ok();
    let is_lan_host = parsed_url
        .as_ref()
        .and_then(|u| u.host_str())
        .map(crate::proxy::outbound::is_lan_or_loopback)
        .unwrap_or(false);

    if !is_lan_host {
        if let Some(p_url) = proxy_url {
            if let Ok(proxy) = reqwest::Proxy::all(p_url) {
                if let Ok(client) = reqwest::Client::builder()
                    .proxy(proxy)
                    .timeout(Duration::from_secs(5))
                    .danger_accept_invalid_certs(server.allow_insecure_tls)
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
    }

    let mut builder = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .danger_accept_invalid_certs(server.allow_insecure_tls);
    // Bootstrap IP prevents circular DNS lookups when resolving the DoH endpoint itself
    if let (Some(parsed), Some(ip_str)) = (parsed_url, &server.bootstrap_ip) {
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

    let tls_cfg = if server.allow_insecure_tls {
        ClientConfig::builder()
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(NoCertVerification))
            .with_no_client_auth()
    } else {
        let mut root_store = RootCertStore::empty();
        root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        ClientConfig::builder()
            .with_root_certificates(root_store)
            .with_no_client_auth()
    };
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

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;
    use http_body_util::Full;
    use hyper::body::Incoming;
    use hyper::server::conn::http1;
    use hyper::service::service_fn;
    use hyper::{Request, Response, StatusCode};
    use hyper_util::rt::TokioIo;
    use std::convert::Infallible;
    use tokio::net::TcpListener;

    #[test]
    fn legacy_dns_preset_defaults_allow_insecure_tls_false() {
        let raw = r#"{
            "id": "legacy",
            "name": "Legacy",
            "provider": "Custom",
            "description": "old",
            "protocol": "doh",
            "endpoint": "https://dns.example/dns-query",
            "bootstrapIp": null,
            "custom": true,
            "lastLatencyMs": null
        }"#;
        let parsed: DnsServerPreset = serde_json::from_str(raw).unwrap();
        assert!(!parsed.allow_insecure_tls);
    }

    #[tokio::test]
    async fn probes_adgod_home_info_public_and_bearer_token() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else { break };
                tokio::spawn(async move {
                    let io = TokioIo::new(stream);
                    let svc = service_fn(|req: Request<Incoming>| async move {
                        let auth = req
                            .headers()
                            .get("authorization")
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or("");
                        if req.uri().path() == "/api/v1/info" {
                            if auth == "Bearer secret-123" || auth.is_empty() {
                                let body = serde_json::json!({
                                    "name": "AdGod Home",
                                    "version": "1.0.1",
                                    "initialized": true,
                                    "protectionEnabled": true,
                                    "dnsAddresses": {
                                        "udp": "udp://127.0.0.1:5353",
                                        "tcp": "tcp://127.0.0.1:5353",
                                        "doh": "https://127.0.0.1:8443/dns-query",
                                        "dot": "tls://127.0.0.1:853",
                                        "doq": null
                                    },
                                    "authRequiredForStats": auth.is_empty(),
                                    "doqSupported": false
                                });
                                return Ok::<_, Infallible>(
                                    Response::builder()
                                        .status(StatusCode::OK)
                                        .header("content-type", "application/json")
                                        .body(Full::new(Bytes::from(body.to_string())))
                                        .unwrap(),
                                );
                            }
                            return Ok::<_, Infallible>(
                                Response::builder()
                                    .status(StatusCode::UNAUTHORIZED)
                                    .body(Full::new(Bytes::from_static(b"{}")))
                                    .unwrap(),
                            );
                        }
                        Ok::<_, Infallible>(
                            Response::builder()
                                .status(StatusCode::NOT_FOUND)
                                .body(Full::new(Bytes::new()))
                                .unwrap(),
                        )
                    });
                    let _ = http1::Builder::new().serve_connection(io, svc).await;
                });
            }
        });

        let ok_pub = probe_adgod_home(&format!("127.0.0.1:{port}"), None, false)
            .await
            .unwrap();
        assert_eq!(ok_pub.name, "AdGod Home");
        assert_eq!(ok_pub.version, "1.0.1");
        assert_eq!(ok_pub.dns_addresses.doh.as_deref(), Some("https://127.0.0.1:8443/dns-query"));
        assert!(ok_pub.auth_required_for_stats);

        let ok_tok = probe_adgod_home(&format!("http://127.0.0.1:{port}"), Some("secret-123"), false)
            .await
            .unwrap();
        assert!(!ok_tok.auth_required_for_stats);

        let bad_tok = probe_adgod_home(&format!("http://127.0.0.1:{port}"), Some("wrong"), false).await;
        assert!(bad_tok.is_err());
    }
}
