use crate::config::models::BlockingMode;
use crate::config::ConfigStore;
use crate::dns::cache::{CacheLookup, DnsCache};
use crate::dns::client::ClientRegistry;
use crate::dns::company_db::lookup_company_owned;
use crate::dns::filter::{DnsFilterEngine, DnsRewriteRule, FilterDecision};
use crate::dns::protection::{
    check_blocked_services, check_parental, check_safe_browsing, check_safe_search,
};
use crate::dns::ratelimit::RateLimiter;
use crate::dns::rewrite::{RewriteAnswer, RewriteEngine};
use crate::dns::upstream::{attach_ecs_subnet, UpstreamRouter};
use crate::storage::querylog::{QueryLogEntry, QueryLogStore};
use crate::storage::stats_db::{StatKind, StatsDb};
use chrono::Utc;
use hickory_proto::op::{Message, MessageType, ResponseCode};
use hickory_proto::rr::rdata::{A, AAAA, CNAME};
use hickory_proto::rr::{Name, RData, Record, RecordType};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::str::FromStr;
use std::time::Instant;

#[derive(Clone)]
pub struct DnsPipeline {
    pub config: ConfigStore,
    pub filter: DnsFilterEngine,
    pub rewrite: RewriteEngine,
    pub cache: DnsCache,
    pub upstream: UpstreamRouter,
    pub clients: ClientRegistry,
    pub ratelimit: RateLimiter,
    pub stats_db: StatsDb,
    pub querylog: QueryLogStore,
}

impl DnsPipeline {
    pub fn reload_from_config(&self) {
        let cfg = self.config.snapshot();
        self.rewrite.reload(&cfg.filtering.rewrites);
        self.cache.reconfigure(
            cfg.dns.cache_enabled,
            cfg.dns.cache_size,
            cfg.dns.cache_ttl_min,
            cfg.dns.cache_ttl_max,
            cfg.dns.cache_optimistic,
        );
        self.upstream.reload(&cfg.dns);
        self.clients.reload(&cfg.clients);
        self.ratelimit
            .reload(cfg.dns.ratelimit, &cfg.dns.ratelimit_whitelist);
    }

    pub async fn handle_query(
        &self,
        query_wire: &[u8],
        client_ip: IpAddr,
        client_id: Option<&str>,
        proto: &str,
    ) -> Option<Vec<u8>> {
        let start = Instant::now();
        let req = Message::from_vec(query_wire).ok()?;
        let tx_id = req.id();
        let q = req.queries().first()?;
        let domain = q.name().to_utf8().trim_end_matches('.').to_string();
        let domain_lower = domain.to_ascii_lowercase();
        let qtype = q.query_type();
        let qtype_str = format!("{qtype:?}");
        let qtype_u16: u16 = qtype.into();
        let cfg = self.config.snapshot();

        // 1. refuse_any
        if cfg.dns.refuse_any && qtype == RecordType::ANY {
            return Some(build_rcode_response(&req, ResponseCode::Refused));
        }

        // 2. Access control (allowed/disallowed clients)
        if !self.clients.is_access_allowed(client_ip, client_id) {
            return Some(build_rcode_response(&req, ResponseCode::Refused));
        }

        // 3. Per-client rate limiting
        if !self.ratelimit.allow(client_ip) {
            return Some(build_rcode_response(&req, ResponseCode::Refused));
        }

        // 4. Resolve client identity & effective policy
        let policy = self
            .clients
            .resolve_policy(client_ip, client_id, &cfg.filtering);
        let (company, category) = lookup_company_owned(&domain_lower);
        let is_global_active = cfg.filtering.protection_enabled;
        let record_stats = cfg.statistics.enabled
            && !policy.ignore_statistics
            && !is_ignored(&domain_lower, &cfg.statistics.ignored);
        let record_log = cfg.querylog.enabled
            && !policy.ignore_querylog
            && !is_ignored(&domain_lower, &cfg.querylog.ignored);

        let finalize = |resp_wire: Vec<u8>,
                        status: &str,
                        reason: &str,
                        rule: Option<String>,
                        filter_id: Option<String>,
                        upstream: Option<String>,
                        cached: bool,
                        stat_kind: StatKind,
                        blocked: bool| {
            let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
            self.clients.record_activity(&policy.identity, blocked);
            if record_stats {
                self.stats_db.record(
                    stat_kind,
                    &company,
                    &category,
                    &policy.identity.display_name,
                    &client_ip.to_string(),
                    &domain_lower,
                    if blocked { 256 } else { 0 },
                    elapsed_ms,
                );
            }
            if record_log {
                let answers = extract_answer_strings(&resp_wire);
                let client_ip_str = if cfg.querylog.anonymize_client_ip {
                    anonymize_ip(client_ip)
                } else {
                    client_ip.to_string()
                };
                self.querylog.push(QueryLogEntry {
                    time: Utc::now().to_rfc3339(),
                    client: client_ip_str,
                    client_name: policy.identity.persistent_name.clone(),
                    client_id: policy.identity.client_id.clone(),
                    client_proto: proto.to_string(),
                    domain: domain.clone(),
                    qtype: qtype_str.clone(),
                    status: status.to_string(),
                    reason: reason.to_string(),
                    rule,
                    filter_id,
                    upstream,
                    cached,
                    answer: answers,
                    elapsed_ms: (elapsed_ms * 100.0).round() / 100.0,
                    company: company.clone(),
                    category: category.clone(),
                });
            }
            resp_wire
        };

        // 5. disable_ipv6 fast path
        if cfg.dns.disable_ipv6 && qtype == RecordType::AAAA {
            let resp = build_empty_noerror(&req);
            return Some(finalize(
                resp,
                "filtered",
                "IPv6 disabled",
                None,
                None,
                None,
                false,
                StatKind::Allowed,
                false,
            ));
        }

        // 6. Protection pipeline (Safe Browsing, Parental, Blocked Services, Safe Search)
        if is_global_active {
            if policy.safe_browsing_enabled {
                if let Some(matched) = check_safe_browsing(&domain_lower) {
                    let resp = synthesize_blocked(
                        &req,
                        cfg.dns.blocking_mode,
                        &cfg.dns.blocking_ipv4,
                        &cfg.dns.blocking_ipv6,
                        cfg.dns.blocked_response_ttl,
                    );
                    return Some(finalize(
                        resp,
                        "blocked_safebrowsing",
                        "Safe browsing",
                        Some(format!("||{matched}^")),
                        Some("safe-browsing".to_string()),
                        None,
                        false,
                        StatKind::ThreatBlocked,
                        true,
                    ));
                }
            }

            if policy.parental_enabled {
                if let Some(matched) = check_parental(&domain_lower) {
                    let resp = synthesize_blocked(
                        &req,
                        cfg.dns.blocking_mode,
                        &cfg.dns.blocking_ipv4,
                        &cfg.dns.blocking_ipv6,
                        cfg.dns.blocked_response_ttl,
                    );
                    return Some(finalize(
                        resp,
                        "blocked_parental",
                        "Parental control",
                        Some(format!("||{matched}^")),
                        Some("parental".to_string()),
                        None,
                        false,
                        StatKind::ThreatBlocked,
                        true,
                    ));
                }
            }

            if let Some((svc_id, pat)) = check_blocked_services(&domain_lower, &policy.blocked_services) {
                let resp = synthesize_blocked(
                    &req,
                    cfg.dns.blocking_mode,
                    &cfg.dns.blocking_ipv4,
                    &cfg.dns.blocking_ipv6,
                    cfg.dns.blocked_response_ttl,
                );
                return Some(finalize(
                    resp,
                    "blocked_service",
                    &format!("Blocked service: {svc_id}"),
                    Some(format!("||{pat}^")),
                    Some(format!("service:{svc_id}")),
                    None,
                    false,
                    StatKind::DnsBlocked,
                    true,
                ));
            }

            if let Some(target) = check_safe_search(&domain_lower, &policy.safe_search) {
                let resp = synthesize_cname_response(&req, target, cfg.dns.blocked_response_ttl.max(60));
                return Some(finalize(
                    resp,
                    "rewritten_safesearch",
                    "Safe search",
                    Some(format!("CNAME {target}")),
                    Some("safe-search".to_string()),
                    None,
                    false,
                    StatKind::Allowed,
                    false,
                ));
            }
        }

        // 7. Static & wildcard DNS Rewrites (always active even if ad filtering is paused)
        if let Some((pattern, answers)) = self.rewrite.lookup(&domain_lower) {
            let resp = synthesize_rewrite_answers(&req, &answers, 60);
            return Some(finalize(
                resp,
                "rewritten",
                "DNS rewrite",
                Some(pattern),
                Some("rewrite".to_string()),
                None,
                false,
                StatKind::Allowed,
                false,
            ));
        }

        // 8. AdGuard DNS filter rules
        let mut explicitly_allowed = false;
        if is_global_active && policy.filtering_enabled {
            if let Some(dec) = self.filter.check_host(&domain_lower, &qtype_str, &policy.identity) {
                match dec {
                    FilterDecision::Allow { .. } => {
                        explicitly_allowed = true;
                    }
                    FilterDecision::Rewrite {
                        rule,
                        list_id,
                        rewrite,
                    } => {
                        let resp = synthesize_rule_rewrite(&req, &rewrite, cfg.dns.blocked_response_ttl.max(30));
                        return Some(finalize(
                            resp,
                            "rewritten_rule",
                            "Filter $dnsrewrite",
                            Some(rule),
                            Some(list_id),
                            None,
                            false,
                            StatKind::Allowed,
                            false,
                        ));
                    }
                    FilterDecision::Block { rule, list_id } => {
                        let resp = synthesize_blocked(
                            &req,
                            cfg.dns.blocking_mode,
                            &cfg.dns.blocking_ipv4,
                            &cfg.dns.blocking_ipv6,
                            cfg.dns.blocked_response_ttl,
                        );
                        let kind = if category == "Advertising" {
                            StatKind::AdBlocked
                        } else if category == "Analytics" || category == "Telemetry" {
                            StatKind::TrackerBlocked
                        } else {
                            StatKind::DnsBlocked
                        };
                        return Some(finalize(
                            resp,
                            "filtered_blocklist",
                            "Filtered by rule",
                            Some(rule),
                            Some(list_id),
                            None,
                            false,
                            kind,
                            true,
                        ));
                    }
                }
            }
        }

        // 9. Build upstream wire (optionally attach ECS)
        let mut out_msg = req.clone();
        let ecs_bucket = if cfg.dns.edns_client_subnet_enabled {
            let ecs_ip = cfg
                .dns
                .edns_client_subnet_custom_ip
                .trim()
                .parse::<IpAddr>()
                .ok()
                .unwrap_or(client_ip);
            if !is_private_ip(ecs_ip) {
                attach_ecs_subnet(&mut out_msg, ecs_ip)
            } else {
                String::new()
            }
        } else {
            String::new()
        };
        if cfg.dns.enable_dnssec {
            let mut edns = out_msg.extensions().clone().unwrap_or_default();
            edns.set_dnssec_ok(true);
            out_msg.set_edns(edns);
        }
        let upstream_wire = out_msg.to_vec().unwrap_or_else(|_| query_wire.to_vec());

        // 10. Cache lookup (skip if client has custom upstreams to avoid cross-policy bleed)
        if policy.custom_upstreams.is_empty() {
            match self.cache.lookup(&domain_lower, qtype_u16, &ecs_bucket, tx_id) {
                CacheLookup::Fresh(bytes) => {
                    let (status, reason) = if explicitly_allowed {
                        ("allowed_whitelist", "Allowlisted (cached)")
                    } else {
                        ("allowed", "Cache hit")
                    };
                    return Some(finalize(
                        bytes,
                        status,
                        reason,
                        None,
                        None,
                        Some("cache".to_string()),
                        true,
                        StatKind::Allowed,
                        false,
                    ));
                }
                CacheLookup::Stale(bytes) => {
                    // Refresh asynchronously in background
                    let upstream = self.upstream.clone();
                    let cache = self.cache.clone();
                    let d_clone = domain_lower.clone();
                    let ecs_clone = ecs_bucket.clone();
                    let q_clone = upstream_wire.clone();
                    tokio::spawn(async move {
                        if let Ok((fresh, _)) = upstream.resolve(&d_clone, &q_clone, &[]).await {
                            let ttl = min_response_ttl(&fresh);
                            cache.insert(&d_clone, qtype_u16, &ecs_clone, fresh, ttl);
                        }
                    });
                    return Some(finalize(
                        bytes,
                        "allowed",
                        "Optimistic cache hit",
                        None,
                        None,
                        Some("cache-stale".to_string()),
                        true,
                        StatKind::Allowed,
                        false,
                    ));
                }
                CacheLookup::Miss => {}
            }
        }

        // 11. Forward to upstream
        match self
            .upstream
            .resolve(&domain_lower, &upstream_wire, &policy.custom_upstreams)
            .await
        {
            Ok((mut resp_wire, up_addr)) => {
                // Ensure response tx_id matches original query
                if resp_wire.len() >= 2 {
                    resp_wire[0..2].copy_from_slice(&tx_id.to_be_bytes());
                }
                if policy.custom_upstreams.is_empty() {
                    let ttl = min_response_ttl(&resp_wire);
                    self.cache
                        .insert(&domain_lower, qtype_u16, &ecs_bucket, resp_wire.clone(), ttl);
                }
                let (status, reason) = if explicitly_allowed {
                    ("allowed_whitelist", "Allowlisted")
                } else {
                    ("allowed", "Resolved")
                };
                Some(finalize(
                    resp_wire,
                    status,
                    reason,
                    None,
                    None,
                    Some(up_addr),
                    false,
                    StatKind::Allowed,
                    false,
                ))
            }
            Err(err) => {
                tracing::debug!("DNS resolve error for {domain_lower}: {err}");
                let resp = build_rcode_response(&req, ResponseCode::ServFail);
                Some(finalize(
                    resp,
                    "error",
                    &err,
                    None,
                    None,
                    None,
                    false,
                    StatKind::Allowed,
                    false,
                ))
            }
        }
    }
}

fn is_ignored(domain_lower: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|p| {
        let t = p.trim().trim_end_matches('.').to_ascii_lowercase();
        !t.is_empty() && (domain_lower == t || domain_lower.ends_with(&format!(".{t}")))
    })
}

fn is_private_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_private() || v4.is_loopback() || v4.is_link_local() || v4.is_unspecified()
        }
        IpAddr::V6(v6) => v6.is_loopback() || v6.is_unspecified(),
    }
}

pub fn anonymize_ip(ip: IpAddr) -> String {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            format!("{}.{}.{}.0", o[0], o[1], o[2])
        }
        IpAddr::V6(v6) => {
            let s = v6.segments();
            format!("{:x}:{:x}:{:x}::", s[0], s[1], s[2])
        }
    }
}

fn min_response_ttl(wire: &[u8]) -> u32 {
    Message::from_vec(wire)
        .ok()
        .and_then(|m| m.answers().iter().map(|r| r.ttl()).min())
        .unwrap_or(60)
}

fn extract_answer_strings(wire: &[u8]) -> Vec<String> {
    let Ok(msg) = Message::from_vec(wire) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for rec in msg.answers().iter().take(6) {
        out.push(format!("{:?}: {}", rec.record_type(), rec.data()));
    }
    if out.is_empty() && msg.response_code() != ResponseCode::NoError {
        out.push(format!("{:?}", msg.response_code()));
    }
    out
}

fn base_response(req: &Message) -> Message {
    let mut resp = Message::new();
    resp.set_id(req.id());
    resp.set_message_type(MessageType::Response);
    resp.set_op_code(req.op_code());
    resp.set_recursion_desired(req.recursion_desired());
    resp.set_recursion_available(true);
    if let Some(q) = req.queries().first() {
        resp.add_query(q.clone());
    }
    resp
}

pub fn build_rcode_response(req: &Message, rcode: ResponseCode) -> Vec<u8> {
    let mut resp = base_response(req);
    resp.set_response_code(rcode);
    resp.to_vec().unwrap_or_default()
}

pub fn build_empty_noerror(req: &Message) -> Vec<u8> {
    let mut resp = base_response(req);
    resp.set_response_code(ResponseCode::NoError);
    resp.to_vec().unwrap_or_default()
}

pub fn synthesize_blocked(
    req: &Message,
    mode: BlockingMode,
    custom_v4: &str,
    custom_v6: &str,
    ttl: u32,
) -> Vec<u8> {
    let mut resp = base_response(req);
    let Some(q) = req.queries().first() else {
        return resp.to_vec().unwrap_or_default();
    };
    let qtype = q.query_type();
    match mode {
        BlockingMode::Nxdomain => {
            resp.set_response_code(ResponseCode::NXDomain);
        }
        BlockingMode::Default | BlockingMode::NullIp => {
            resp.set_response_code(ResponseCode::NoError);
            match qtype {
                RecordType::A => {
                    resp.add_answer(Record::from_rdata(
                        q.name().clone(),
                        ttl.max(1),
                        RData::A(A(Ipv4Addr::UNSPECIFIED)),
                    ));
                }
                RecordType::AAAA => {
                    resp.add_answer(Record::from_rdata(
                        q.name().clone(),
                        ttl.max(1),
                        RData::AAAA(AAAA(Ipv6Addr::UNSPECIFIED)),
                    ));
                }
                _ => {
                    resp.set_response_code(ResponseCode::NoError);
                }
            }
        }
        BlockingMode::CustomIp => {
            resp.set_response_code(ResponseCode::NoError);
            match qtype {
                RecordType::A => {
                    let ip = custom_v4
                        .trim()
                        .parse::<Ipv4Addr>()
                        .unwrap_or(Ipv4Addr::UNSPECIFIED);
                    resp.add_answer(Record::from_rdata(
                        q.name().clone(),
                        ttl.max(1),
                        RData::A(A(ip)),
                    ));
                }
                RecordType::AAAA => {
                    let ip = custom_v6
                        .trim()
                        .parse::<Ipv6Addr>()
                        .unwrap_or(Ipv6Addr::UNSPECIFIED);
                    resp.add_answer(Record::from_rdata(
                        q.name().clone(),
                        ttl.max(1),
                        RData::AAAA(AAAA(ip)),
                    ));
                }
                _ => {
                    resp.set_response_code(ResponseCode::NoError);
                }
            }
        }
    }
    resp.to_vec().unwrap_or_default()
}

fn synthesize_cname_response(req: &Message, target: &str, ttl: u32) -> Vec<u8> {
    let mut resp = base_response(req);
    resp.set_response_code(ResponseCode::NoError);
    if let Some(q) = req.queries().first() {
        let fqdn = if target.ends_with('.') {
            target.to_string()
        } else {
            format!("{target}.")
        };
        if let Ok(name) = Name::from_str(&fqdn) {
            resp.add_answer(Record::from_rdata(
                q.name().clone(),
                ttl,
                RData::CNAME(CNAME(name)),
            ));
        }
    }
    resp.to_vec().unwrap_or_default()
}

fn synthesize_rewrite_answers(req: &Message, answers: &[RewriteAnswer], ttl: u32) -> Vec<u8> {
    let mut resp = base_response(req);
    resp.set_response_code(ResponseCode::NoError);
    let Some(q) = req.queries().first() else {
        return resp.to_vec().unwrap_or_default();
    };
    let qtype = q.query_type();
    for ans in answers {
        match ans {
            RewriteAnswer::Ip(IpAddr::V4(ip4)) if qtype == RecordType::A || qtype == RecordType::ANY => {
                resp.add_answer(Record::from_rdata(q.name().clone(), ttl, RData::A(A(*ip4))));
            }
            RewriteAnswer::Ip(IpAddr::V6(ip6)) if qtype == RecordType::AAAA || qtype == RecordType::ANY => {
                resp.add_answer(Record::from_rdata(
                    q.name().clone(),
                    ttl,
                    RData::AAAA(AAAA(*ip6)),
                ));
            }
            RewriteAnswer::Cname(target) => {
                let fqdn = if target.ends_with('.') {
                    target.clone()
                } else {
                    format!("{target}.")
                };
                if let Ok(name) = Name::from_str(&fqdn) {
                    resp.add_answer(Record::from_rdata(
                        q.name().clone(),
                        ttl,
                        RData::CNAME(CNAME(name)),
                    ));
                }
            }
            _ => {}
        }
    }
    resp.to_vec().unwrap_or_default()
}

fn synthesize_rule_rewrite(req: &Message, rw: &DnsRewriteRule, ttl: u32) -> Vec<u8> {
    match rw {
        DnsRewriteRule::NxDomain => build_rcode_response(req, ResponseCode::NXDomain),
        DnsRewriteRule::Refused => build_rcode_response(req, ResponseCode::Refused),
        DnsRewriteRule::A(ip4) => {
            synthesize_rewrite_answers(req, &[RewriteAnswer::Ip(IpAddr::V4(*ip4))], ttl)
        }
        DnsRewriteRule::AAAA(ip6) => {
            synthesize_rewrite_answers(req, &[RewriteAnswer::Ip(IpAddr::V6(*ip6))], ttl)
        }
        DnsRewriteRule::Cname(target) => synthesize_cname_response(req, target, ttl),
    }
}
