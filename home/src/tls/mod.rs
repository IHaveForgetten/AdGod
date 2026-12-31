use crate::config::models::TlsConfig;
use arc_swap::ArcSwap;
use rcgen::{CertificateParams, DnType, KeyPair, SanType};
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::ServerConfig;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Cursor;
use std::net::IpAddr;
use std::sync::Arc;

#[derive(Clone)]
pub struct TlsBundle {
    pub https_server_config: Arc<ServerConfig>,
    pub dot_server_config: Arc<ServerConfig>,
    #[cfg(feature = "doq")]
    pub doq_server_config: Arc<ServerConfig>,
    pub info: TlsValidationInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TlsValidationInfo {
    pub valid_cert: bool,
    pub valid_chain: bool,
    pub valid_key: bool,
    pub valid_pair: bool,
    pub subject: String,
    pub issuer: String,
    pub not_before: String,
    pub not_after: String,
    pub dns_names: Vec<String>,
    pub warning: String,
}

#[derive(Clone)]
pub struct TlsManager {
    bundle: Arc<ArcSwap<Option<TlsBundle>>>,
}

impl Default for TlsManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TlsManager {
    pub fn new() -> Self {
        Self {
            bundle: Arc::new(ArcSwap::from_pointee(None)),
        }
    }

    pub fn current_bundle(&self) -> Option<TlsBundle> {
        self.bundle.load_full().as_ref().clone()
    }

    pub fn reload_from_config(&self, cfg: &TlsConfig) -> TlsValidationInfo {
        if !cfg.enabled {
            self.bundle.store(Arc::new(None));
            return TlsValidationInfo::default();
        }
        let (cert_pem, key_pem) = load_pem_material(cfg);
        match build_tls_bundle(&cert_pem, &key_pem) {
            Ok(b) => {
                let info = b.info.clone();
                self.bundle.store(Arc::new(Some(b)));
                info
            }
            Err(err) => {
                tracing::warn!("TLS config invalid: {err}");
                self.bundle.store(Arc::new(None));
                TlsValidationInfo {
                    warning: err,
                    ..Default::default()
                }
            }
        }
    }
}

pub fn load_pem_material(cfg: &TlsConfig) -> (String, String) {
    let cert = if !cfg.certificate_chain.trim().is_empty() {
        cfg.certificate_chain.clone()
    } else if !cfg.certificate_path.trim().is_empty() {
        fs::read_to_string(cfg.certificate_path.trim()).unwrap_or_default()
    } else {
        String::new()
    };

    let key = if !cfg.private_key.trim().is_empty() {
        cfg.private_key.clone()
    } else if !cfg.private_key_path.trim().is_empty() {
        fs::read_to_string(cfg.private_key_path.trim()).unwrap_or_default()
    } else {
        String::new()
    };

    (cert, key)
}

pub fn validate_pem_material(cert_pem: &str, key_pem: &str) -> TlsValidationInfo {
    match build_tls_bundle(cert_pem, key_pem) {
        Ok(b) => b.info,
        Err(e) => TlsValidationInfo {
            warning: e,
            ..Default::default()
        },
    }
}

fn build_tls_bundle(cert_pem: &str, key_pem: &str) -> Result<TlsBundle, String> {
    if cert_pem.trim().is_empty() || key_pem.trim().is_empty() {
        return Err("Certificate chain and private key are required".to_string());
    }
    let mut cert_reader = Cursor::new(cert_pem.as_bytes());
    let certs: Vec<CertificateDer<'static>> = rustls_pemfile::certs(&mut cert_reader)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Failed to parse certificate PEM: {e}"))?;
    if certs.is_empty() {
        return Err("No certificates found in PEM".to_string());
    }

    let mut key_reader = Cursor::new(key_pem.as_bytes());
    let key: PrivateKeyDer<'static> = rustls_pemfile::private_key(&mut key_reader)
        .map_err(|e| format!("Failed to parse private key PEM: {e}"))?
        .ok_or_else(|| "No private key found in PEM".to_string())?;

    let mut https_cfg = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(certs.clone(), key.clone_key())
        .map_err(|e| format!("Certificate/key pair mismatch: {e}"))?;
    https_cfg.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];

    let mut dot_cfg = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(certs.clone(), key.clone_key())
        .map_err(|e| format!("DoT TLS error: {e}"))?;
    dot_cfg.alpn_protocols = vec![b"dot".to_vec()];

    #[cfg(feature = "doq")]
    let doq_cfg = {
        let mut c = ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(certs.clone(), key)
            .map_err(|e| format!("DoQ TLS error: {e}"))?;
        c.alpn_protocols = vec![b"doq".to_vec()];
        c
    };

    // Inspect leaf certificate metadata via rcgen x509 parser if available
    let (subject, issuer, not_before, not_after, dns_names) = parse_leaf_info(cert_pem);

    Ok(TlsBundle {
        https_server_config: Arc::new(https_cfg),
        dot_server_config: Arc::new(dot_cfg),
        #[cfg(feature = "doq")]
        doq_server_config: Arc::new(doq_cfg),
        info: TlsValidationInfo {
            valid_cert: true,
            valid_chain: certs.len() >= 1,
            valid_key: true,
            valid_pair: true,
            subject,
            issuer,
            not_before,
            not_after,
            dns_names,
            warning: String::new(),
        },
    })
}

fn parse_leaf_info(cert_pem: &str) -> (String, String, String, String, Vec<String>) {
    // Parse basic details safely without extra heavy crates
    let mut subject = String::from("AdGod Home TLS Certificate");
    let mut issuer = String::from("Self / CA");
    let mut not_before = String::new();
    let mut not_after = String::new();
    let mut dns_names = Vec::new();

    if let Ok(params) = CertificateParams::from_ca_cert_pem(cert_pem) {
        if let Some(val) = params.distinguished_name.get(&DnType::CommonName) {
            let s = format!("{val:?}");
            subject = s;
            issuer = subject.clone();
        }
        not_before = params.not_before.to_string();
        not_after = params.not_after.to_string();
        for san in params.subject_alt_names {
            match san {
                SanType::DnsName(d) => dns_names.push(d.as_str().to_string()),
                SanType::IpAddress(ip) => dns_names.push(ip.to_string()),
                _ => {}
            }
        }
    }
    (subject, issuer, not_before, not_after, dns_names)
}

/// Generate a self-signed certificate for LAN/NAS/OpenWrt DoH & DoT usage.
pub fn generate_self_signed_cert(hostname: &str, extra_ips: &[String]) -> Result<(String, String), String> {
    let host = if hostname.trim().is_empty() {
        "adgod-home.local"
    } else {
        hostname.trim()
    };
    let mut params = CertificateParams::new(vec![host.to_string(), "localhost".to_string()])
        .map_err(|e| format!("Failed to prepare cert params: {e}"))?;
    params
        .distinguished_name
        .push(DnType::CommonName, host.to_string());
    params
        .distinguished_name
        .push(DnType::OrganizationName, "AdGod Home");
    params.subject_alt_names.push(SanType::IpAddress("127.0.0.1".parse().unwrap()));
    for raw in extra_ips {
        if let Ok(ip) = raw.trim().parse::<IpAddr>() {
            params.subject_alt_names.push(SanType::IpAddress(ip));
        } else if !raw.trim().is_empty() {
            if let Ok(ia5) = raw.trim().to_string().try_into() {
                params.subject_alt_names.push(SanType::DnsName(ia5));
            }
        }
    }
    if let Ok(ifaces) = if_addrs::get_if_addrs() {
        for iface in ifaces {
            if !iface.is_loopback() {
                params.subject_alt_names.push(SanType::IpAddress(iface.ip()));
            }
        }
    }
    let key_pair = KeyPair::generate().map_err(|e| format!("Keygen failed: {e}"))?;
    let cert = params
        .self_signed(&key_pair)
        .map_err(|e| format!("Self-sign failed: {e}"))?;
    Ok((cert.pem(), key_pair.serialize_pem()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_and_validates_self_signed_tls_bundle() {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let (cert, key) = generate_self_signed_cert("home.lan", &["192.168.1.2".into()]).unwrap();
        let info = validate_pem_material(&cert, &key);
        assert!(info.valid_cert);
        assert!(info.valid_key);
        assert!(info.valid_pair);
    }
}
