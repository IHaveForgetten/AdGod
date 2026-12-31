use crate::config::models::{ApiToken, AuthConfig};
use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chrono::Utc;
use dashmap::DashMap;
use rand::RngCore;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use uuid::Uuid;

pub const SESSION_COOKIE_NAME: &str = "adgod_session";

#[derive(Debug, Clone)]
pub enum AuthIdentity {
    Admin(String),
    Token { name: String, read_only: bool },
}

impl AuthIdentity {
    pub fn is_admin(&self) -> bool {
        match self {
            AuthIdentity::Admin(_) => true,
            AuthIdentity::Token { read_only, .. } => !read_only,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            AuthIdentity::Admin(n) => n,
            AuthIdentity::Token { name, .. } => name,
        }
    }
}

struct SessionEntry {
    username: String,
    expires_at: Instant,
}

struct LoginAttempt {
    failures: u32,
    locked_until: Option<Instant>,
    last_attempt: Instant,
}

#[derive(Clone)]
pub struct AuthManager {
    sessions: Arc<DashMap<String, SessionEntry>>,
    attempts: Arc<DashMap<IpAddr, LoginAttempt>>,
}

impl Default for AuthManager {
    fn default() -> Self {
        Self::new()
    }
}

impl AuthManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(DashMap::new()),
            attempts: Arc::new(DashMap::new()),
        }
    }

    pub fn hash_secret(secret: &str) -> Result<String, String> {
        let salt = SaltString::generate(&mut OsRng);
        let argon2 = Argon2::default();
        argon2
            .hash_password(secret.as_bytes(), &salt)
            .map(|h| h.to_string())
            .map_err(|e| format!("Password hash error: {e}"))
    }

    pub fn verify_secret(secret: &str, hash: &str) -> bool {
        let Ok(parsed) = PasswordHash::new(hash) else {
            return false;
        };
        Argon2::default()
            .verify_password(secret.as_bytes(), &parsed)
            .is_ok()
    }

    pub fn verify_user(&self, auth: &AuthConfig, username: &str, password: &str) -> bool {
        if let Some(u) = auth.users.iter().find(|u| u.name == username) {
            Self::verify_secret(password, &u.password_hash)
        } else {
            false
        }
    }

    pub fn create_session(&self, username: &str, ttl_hours: u64) -> String {
        let mut raw = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut raw);
        let token = hex_encode(&raw);
        let ttl = Duration::from_secs(ttl_hours.max(1) * 3600);
        self.sessions.insert(
            token.clone(),
            SessionEntry {
                username: username.to_string(),
                expires_at: Instant::now() + ttl,
            },
        );
        token
    }

    pub fn delete_session(&self, token: &str) {
        self.sessions.remove(token);
    }

    pub fn check_login_allowed(&self, ip: IpAddr) -> bool {
        if let Some(a) = self.attempts.get(&ip) {
            if let Some(until) = a.locked_until {
                if until > Instant::now() {
                    return false;
                }
            }
        }
        true
    }

    pub fn record_login_failure(&self, ip: IpAddr) {
        let now = Instant::now();
        let mut entry = self.attempts.entry(ip).or_insert(LoginAttempt {
            failures: 0,
            locked_until: None,
            last_attempt: now,
        });
        if now.duration_since(entry.last_attempt) > Duration::from_secs(600) {
            entry.failures = 0;
            entry.locked_until = None;
        }
        entry.last_attempt = now;
        entry.failures += 1;
        if entry.failures >= 6 {
            entry.locked_until = Some(now + Duration::from_secs(300));
        }
    }

    pub fn clear_login_failures(&self, ip: IpAddr) {
        self.attempts.remove(&ip);
    }

    pub fn generate_api_token(name: &str, read_only: bool) -> Result<(String, ApiToken), String> {
        let mut raw = [0u8; 24];
        rand::thread_rng().fill_bytes(&mut raw);
        let secret = format!("agh_{}", hex_encode(&raw));
        let prefix = secret[..12].to_string();
        let hash = Self::hash_secret(&secret)?;
        let entry = ApiToken {
            id: Uuid::new_v4().to_string(),
            name: name.trim().to_string(),
            token_hash: hash,
            prefix,
            read_only,
            created_at: Utc::now().to_rfc3339(),
        };
        Ok((secret, entry))
    }

    pub fn authenticate(
        &self,
        auth: &AuthConfig,
        cookie_header: Option<&str>,
        auth_header: Option<&str>,
    ) -> Option<AuthIdentity> {
        // 1. Session cookie
        if let Some(cookies) = cookie_header {
            for part in cookies.split(';') {
                let mut it = part.trim().splitn(2, '=');
                if it.next() == Some(SESSION_COOKIE_NAME) {
                    if let Some(tok) = it.next() {
                        if let Some(sess) = self.sessions.get(tok.trim()) {
                            if sess.expires_at > Instant::now() {
                                return Some(AuthIdentity::Admin(sess.username.clone()));
                            }
                        }
                    }
                }
            }
        }

        // 2. Authorization header (Bearer token or Basic Auth)
        if let Some(hdr) = auth_header {
            let trimmed = hdr.trim();
            if let Some(bearer) = trimmed.strip_prefix("Bearer ").or_else(|| trimmed.strip_prefix("bearer ")) {
                let tok = bearer.trim();
                for entry in &auth.api_tokens {
                    if tok.starts_with(&entry.prefix) && Self::verify_secret(tok, &entry.token_hash) {
                        return Some(AuthIdentity::Token {
                            name: entry.name.clone(),
                            read_only: entry.read_only,
                        });
                    }
                }
            } else if let Some(b64) = trimmed.strip_prefix("Basic ").or_else(|| trimmed.strip_prefix("basic ")) {
                if let Ok(decoded) = B64.decode(b64.trim()) {
                    if let Ok(creds) = String::from_utf8(decoded) {
                        if let Some((user, pass)) = creds.split_once(':') {
                            if self.verify_user(auth, user, pass) {
                                return Some(AuthIdentity::Admin(user.to_string()));
                            }
                        }
                    }
                }
            }
        }

        None
    }
}

pub fn is_private_lan_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || (v4.octets()[0] == 100 && (64..=127).contains(&v4.octets()[1])) // CGNAT / Tailscale
        }
        IpAddr::V6(v6) => {
            v6.is_loopback()
                || (v6.segments()[0] & 0xfe00) == 0xfc00 // ULA fc00::/7
                || (v6.segments()[0] & 0xffc0) == 0xfe80 // link-local fe80::/10
        }
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_verifies_sessions_tokens_and_lan_ip() {
        let mgr = AuthManager::new();
        let hash = AuthManager::hash_secret("Str0ngPass!").unwrap();
        assert!(AuthManager::verify_secret("Str0ngPass!", &hash));
        assert!(!AuthManager::verify_secret("wrong", &hash));

        let (plain_tok, api_tok) = AuthManager::generate_api_token("desktop", true).unwrap();
        let auth_cfg = AuthConfig {
            users: vec![crate::config::models::AuthUser {
                name: "admin".into(),
                password_hash: hash,
            }],
            api_tokens: vec![api_tok],
            lan_info_public: true,
            lan_stats_public: false,
        };

        let sess = mgr.create_session("admin", 2);
        let id1 = mgr
            .authenticate(&auth_cfg, Some(&format!("{SESSION_COOKIE_NAME}={sess}")), None)
            .unwrap();
        assert!(id1.is_admin());

        let id2 = mgr
            .authenticate(&auth_cfg, None, Some(&format!("Bearer {plain_tok}")))
            .unwrap();
        assert!(!id2.is_admin());

        let basic = B64.encode("admin:Str0ngPass!");
        let id3 = mgr
            .authenticate(&auth_cfg, None, Some(&format!("Basic {basic}")))
            .unwrap();
        assert!(id3.is_admin());

        assert!(is_private_lan_ip("127.0.0.1".parse().unwrap()));
        assert!(is_private_lan_ip("192.168.1.10".parse().unwrap()));
        assert!(is_private_lan_ip("100.64.0.1".parse().unwrap()));
        assert!(!is_private_lan_ip("8.8.8.8".parse().unwrap()));
    }
}
