use crate::dns::pipeline::DnsPipeline;
use crate::tls::TlsManager;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, UdpSocket};
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use tokio_rustls::TlsAcceptor;
use tokio_util::sync::CancellationToken;

struct RunningListeners {
    cancel: CancellationToken,
    handles: Vec<JoinHandle<()>>,
}

#[derive(Clone)]
pub struct DnsServerManager {
    pipeline: DnsPipeline,
    tls: TlsManager,
    running: Arc<Mutex<Option<RunningListeners>>>,
}

impl DnsServerManager {
    pub fn new(pipeline: DnsPipeline, tls: TlsManager) -> Self {
        Self {
            pipeline,
            tls,
            running: Arc::new(Mutex::new(None)),
        }
    }

    pub async fn restart(&self) -> Result<(), String> {
        self.stop().await;
        let cfg = self.pipeline.config.snapshot();
        if !cfg.initialized {
            return Ok(());
        }

        let cancel = CancellationToken::new();
        let mut handles = Vec::new();
        let port = cfg.dns.port;
        let hosts: Vec<String> = if cfg.dns.bind_hosts.is_empty() {
            vec!["0.0.0.0".to_string()]
        } else {
            cfg.dns.bind_hosts.clone()
        };

        for host in &hosts {
            let ip: IpAddr = host
                .trim()
                .parse()
                .map_err(|e| format!("Invalid DNS bind host '{host}': {e}"))?;
            let addr = SocketAddr::new(ip, port);

            // UDP listener
            let udp_sock = UdpSocket::bind(addr)
                .await
                .map_err(|e| format!("Failed to bind DNS UDP on {addr}: {e}"))?;
            tracing::info!("DNS UDP listening on {addr}");
            let pipe_u = self.pipeline.clone();
            let tok_u = cancel.clone();
            handles.push(tokio::spawn(async move {
                let sock = Arc::new(udp_sock);
                let mut buf = vec![0u8; 4096];
                loop {
                    tokio::select! {
                        _ = tok_u.cancelled() => break,
                        res = sock.recv_from(&mut buf) => {
                            match res {
                                Ok((n, peer)) => {
                                    let q = buf[..n].to_vec();
                                    let s = sock.clone();
                                    let p = pipe_u.clone();
                                    tokio::spawn(async move {
                                        if let Some(resp) = p.handle_query(&q, peer.ip(), None, "UDP").await {
                                            let _ = s.send_to(&resp, peer).await;
                                        }
                                    });
                                }
                                Err(e) => {
                                    tracing::warn!("DNS UDP recv error on {addr}: {e}");
                                    tokio::time::sleep(Duration::from_millis(20)).await;
                                }
                            }
                        }
                    }
                }
            }));

            // TCP listener
            let tcp_listener = TcpListener::bind(addr)
                .await
                .map_err(|e| format!("Failed to bind DNS TCP on {addr}: {e}"))?;
            tracing::info!("DNS TCP listening on {addr}");
            let pipe_t = self.pipeline.clone();
            let tok_t = cancel.clone();
            handles.push(tokio::spawn(async move {
                loop {
                    tokio::select! {
                        _ = tok_t.cancelled() => break,
                        res = tcp_listener.accept() => {
                            match res {
                                Ok((stream, peer)) => {
                                    let p = pipe_t.clone();
                                    tokio::spawn(async move {
                                        handle_tcp_dns_stream(stream, peer.ip(), None, "TCP", p).await;
                                    });
                                }
                                Err(e) => {
                                    tracing::warn!("DNS TCP accept error on {addr}: {e}");
                                    tokio::time::sleep(Duration::from_millis(20)).await;
                                }
                            }
                        }
                    }
                }
            }));

            // DoT listener (optional when TLS enabled and port > 0)
            if cfg.tls.enabled && cfg.tls.port_dns_over_tls > 0 {
                if let Some(bundle) = self.tls.current_bundle() {
                    let dot_addr = SocketAddr::new(ip, cfg.tls.port_dns_over_tls);
                    match TcpListener::bind(dot_addr).await {
                        Ok(dot_listener) => {
                            tracing::info!("DNS-over-TLS (DoT) listening on {dot_addr}");
                            let acceptor = TlsAcceptor::from(bundle.dot_server_config.clone());
                            let server_name = cfg.tls.server_name.clone();
                            let pipe_d = self.pipeline.clone();
                            let tok_d = cancel.clone();
                            handles.push(tokio::spawn(async move {
                                loop {
                                    tokio::select! {
                                        _ = tok_d.cancelled() => break,
                                        res = dot_listener.accept() => {
                                            if let Ok((tcp, peer)) = res {
                                                let acc = acceptor.clone();
                                                let p = pipe_d.clone();
                                                let base_sn = server_name.clone();
                                                tokio::spawn(async move {
                                                    if let Ok(Ok(tls_stream)) = tokio::time::timeout(
                                                        Duration::from_secs(5),
                                                        acc.accept(tcp),
                                                    ).await {
                                                        let sni = tls_stream.get_ref().1.server_name().map(String::from);
                                                        let client_id = extract_client_id_from_sni(sni.as_deref(), &base_sn);
                                                        handle_tcp_dns_stream(
                                                            tls_stream,
                                                            peer.ip(),
                                                            client_id.as_deref(),
                                                            "DoT",
                                                            p,
                                                        ).await;
                                                    }
                                                });
                                            }
                                        }
                                    }
                                }
                            }));
                        }
                        Err(e) => {
                            tracing::warn!("Failed to bind DoT on {dot_addr}: {e}");
                        }
                    }
                }
            }

            // DoQ listener (QUIC, feature-gated)
            #[cfg(feature = "doq")]
            if cfg.tls.enabled && cfg.tls.port_dns_over_quic > 0 {
                if let Some(bundle) = self.tls.current_bundle() {
                    let doq_addr = SocketAddr::new(ip, cfg.tls.port_dns_over_quic);
                    match start_doq_listener(
                        doq_addr,
                        bundle.doq_server_config.clone(),
                        cfg.tls.server_name.clone(),
                        self.pipeline.clone(),
                        cancel.clone(),
                    ) {
                        Ok(h) => {
                            tracing::info!("DNS-over-QUIC (DoQ) listening on {doq_addr}");
                            handles.push(h);
                        }
                        Err(e) => {
                            tracing::warn!("Failed to start DoQ on {doq_addr}: {e}");
                        }
                    }
                }
            }
        }

        let mut slot = self.running.lock().await;
        *slot = Some(RunningListeners { cancel, handles });
        Ok(())
    }

    pub async fn stop(&self) {
        let prev = {
            let mut slot = self.running.lock().await;
            slot.take()
        };
        if let Some(running) = prev {
            running.cancel.cancel();
            for h in running.handles {
                let _ = tokio::time::timeout(Duration::from_secs(2), h).await;
            }
        }
    }
}

async fn handle_tcp_dns_stream<S>(
    mut stream: S,
    client_ip: IpAddr,
    client_id: Option<&str>,
    proto: &str,
    pipeline: DnsPipeline,
) where
    S: AsyncReadExt + AsyncWriteExt + Unpin,
{
    let mut len_buf = [0u8; 2];
    // Support pipelined/multiple queries on one TCP/DoT connection
    loop {
        match tokio::time::timeout(Duration::from_secs(10), stream.read_exact(&mut len_buf)).await {
            Ok(Ok(_)) => {}
            _ => break,
        }
        let qlen = u16::from_be_bytes(len_buf) as usize;
        if qlen == 0 || qlen > 4096 {
            break;
        }
        let mut q = vec![0u8; qlen];
        match tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut q)).await {
            Ok(Ok(_)) => {}
            _ => break,
        }
        if let Some(resp) = pipeline.handle_query(&q, client_ip, client_id, proto).await {
            let rlen = (resp.len() as u16).to_be_bytes();
            if stream.write_all(&rlen).await.is_err() || stream.write_all(&resp).await.is_err() {
                break;
            }
            let _ = stream.flush().await;
        }
    }
}

pub fn extract_client_id_from_sni(sni: Option<&str>, server_name: &str) -> Option<String> {
    let s = sni?.trim().trim_end_matches('.').to_ascii_lowercase();
    let base = server_name.trim().trim_end_matches('.').to_ascii_lowercase();
    if base.is_empty() || s == base {
        return None;
    }
    let suffix = format!(".{base}");
    if let Some(prefix) = s.strip_suffix(&suffix) {
        if !prefix.is_empty() && !prefix.contains('.') {
            return Some(prefix.to_string());
        }
    }
    None
}

#[cfg(feature = "doq")]
fn start_doq_listener(
    addr: SocketAddr,
    tls_cfg: Arc<rustls::ServerConfig>,
    server_name: String,
    pipeline: DnsPipeline,
    cancel: CancellationToken,
) -> Result<JoinHandle<()>, String> {
    let quic_crypto = quinn::crypto::rustls::QuicServerConfig::try_from((*tls_cfg).clone())
        .map_err(|e| format!("DoQ server crypto error: {e}"))?;
    let server_cfg = quinn::ServerConfig::with_crypto(Arc::new(quic_crypto));
    let endpoint =
        quinn::Endpoint::server(server_cfg, addr).map_err(|e| format!("DoQ bind error: {e}"))?;

    Ok(tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = cancel.cancelled() => {
                    endpoint.close(0u32.into(), b"shutdown");
                    break;
                }
                incoming = endpoint.accept() => {
                    let Some(inc) = incoming else { break; };
                    let p = pipeline.clone();
                    let base_sn = server_name.clone();
                    tokio::spawn(async move {
                        let Ok(conn) = inc.await else { return; };
                        let peer_ip = conn.remote_address().ip();
                        let sni = conn
                            .handshake_data()
                            .and_then(|hd| hd.downcast::<quinn::crypto::rustls::HandshakeData>().ok())
                            .and_then(|hd| hd.server_name);
                        let client_id = extract_client_id_from_sni(sni.as_deref(), &base_sn);
                        while let Ok((mut send, mut recv)) = conn.accept_bi().await {
                            let p_q = p.clone();
                            let cid = client_id.clone();
                            tokio::spawn(async move {
                                let Ok(buf) = recv.read_to_end(8192).await else { return; };
                                if buf.len() < 4 {
                                    return;
                                }
                                let qlen = u16::from_be_bytes([buf[0], buf[1]]) as usize;
                                if buf.len() < 2 + qlen {
                                    return;
                                }
                                let q = &buf[2..2 + qlen];
                                if let Some(mut resp) = p_q.handle_query(q, peer_ip, cid.as_deref(), "DoQ").await {
                                    // RFC 9250 message ID 0
                                    if resp.len() >= 2 {
                                        resp[0] = 0;
                                        resp[1] = 0;
                                    }
                                    let mut framed = Vec::with_capacity(2 + resp.len());
                                    framed.extend_from_slice(&(resp.len() as u16).to_be_bytes());
                                    framed.extend_from_slice(&resp);
                                    let _ = send.write_all(&framed).await;
                                    let _ = send.finish();
                                }
                            });
                        }
                    });
                }
            }
        }
    }))
}
