use crate::dns::client::ClientIdentity;
use arc_swap::ArcSwap;
use ipnet::IpNet;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Arc;

pub const STARTER_DNS_FILTERS: &str = include_str!("../../assets/starter_dns_filters.txt");

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DnsRewriteRule {
    NxDomain,
    Refused,
    A(std::net::Ipv4Addr),
    AAAA(std::net::Ipv6Addr),
    Cname(String),
}

#[derive(Debug, Clone)]
enum ClientCond {
    Ip(IpAddr),
    Cidr(IpNet),
    Name(String), // lowercase client_id, persistent name, or MAC
}

#[derive(Debug, Clone)]
struct RuleModifiers {
    important: bool,
    clients_inc: Vec<ClientCond>,
    clients_exc: Vec<ClientCond>,
    dnstypes_inc: Vec<String>,
    dnstypes_exc: Vec<String>,
    denyallow: Vec<String>,
    dnsrewrite: Option<DnsRewriteRule>,
}

impl Default for RuleModifiers {
    fn default() -> Self {
        Self {
            important: false,
            clients_inc: Vec::new(),
            clients_exc: Vec::new(),
            dnstypes_inc: Vec::new(),
            dnstypes_exc: Vec::new(),
            denyallow: Vec::new(),
            dnsrewrite: None,
        }
    }
}

impl RuleModifiers {
    fn matches_client(&self, client: &ClientIdentity) -> bool {
        let cond_hit = |c: &ClientCond| -> bool {
            match c {
                ClientCond::Ip(ip) => client.ip == *ip,
                ClientCond::Cidr(net) => net.contains(&client.ip),
                ClientCond::Name(name) => {
                    if client
                        .client_id
                        .as_ref()
                        .map(|s| s.eq_ignore_ascii_case(name))
                        .unwrap_or(false)
                    {
                        return true;
                    }
                    if client
                        .persistent_name
                        .as_ref()
                        .map(|s| s.eq_ignore_ascii_case(name))
                        .unwrap_or(false)
                    {
                        return true;
                    }
                    if client
                        .mac
                        .as_ref()
                        .map(|s| s.eq_ignore_ascii_case(name))
                        .unwrap_or(false)
                    {
                        return true;
                    }
                    false
                }
            }
        };

        if !self.clients_inc.is_empty() && !self.clients_inc.iter().any(cond_hit) {
            return false;
        }
        if self.clients_exc.iter().any(cond_hit) {
            return false;
        }
        true
    }

    fn matches_qtype(&self, qtype_upper: &str) -> bool {
        if !self.dnstypes_inc.is_empty() && !self.dnstypes_inc.iter().any(|t| t == qtype_upper) {
            return false;
        }
        if self.dnstypes_exc.iter().any(|t| t == qtype_upper) {
            return false;
        }
        true
    }

    fn matches_denyallow(&self, domain_lower: &str) -> bool {
        if self.denyallow.is_empty() {
            return true;
        }
        !self
            .denyallow
            .iter()
            .any(|d| domain_lower == d || domain_lower.ends_with(&format!(".{d}")))
    }

    fn matches(&self, domain_lower: &str, qtype_upper: &str, client: &ClientIdentity) -> bool {
        self.matches_qtype(qtype_upper)
            && self.matches_client(client)
            && self.matches_denyallow(domain_lower)
    }
}

#[derive(Clone)]
struct CompiledRule {
    raw: String,
    list_id: String,
    is_exception: bool,
    modifiers: RuleModifiers,
}

#[derive(Clone)]
struct RegexRule {
    regex: Regex,
    rule: CompiledRule,
}

#[derive(Default)]
struct DomainRuleBuckets {
    // Fast path: plain domain block/allow rules with NO modifiers (common case in huge lists)
    plain_block: HashMap<String, String>, // domain -> list_id
    plain_allow: HashMap<String, String>, // domain -> list_id
    // Rules with modifiers keyed by domain suffix
    mod_rules: HashMap<String, Vec<CompiledRule>>,
    // Regex rules
    regex_rules: Vec<RegexRule>,
    rule_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterDecision {
    Allow {
        rule: String,
        list_id: String,
    },
    Block {
        rule: String,
        list_id: String,
    },
    Rewrite {
        rule: String,
        list_id: String,
        rewrite: DnsRewriteRule,
    },
}

#[derive(Clone)]
pub struct DnsFilterEngine {
    inner: Arc<ArcSwap<DomainRuleBuckets>>,
}

impl Default for DnsFilterEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl DnsFilterEngine {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(ArcSwap::from_pointee(DomainRuleBuckets::default())),
        }
    }

    pub fn from_sources(sources: &[(&str, &str)]) -> Self {
        let engine = Self::new();
        engine.reload(sources);
        engine
    }

    pub fn reload(&self, sources: &[(&str, &str)]) -> usize {
        let mut buckets = DomainRuleBuckets::default();
        for (list_id, content) in sources {
            let is_whitelist_list = list_id.starts_with("whitelist:");
            for line in content.lines() {
                parse_rule_line(line, list_id, is_whitelist_list, &mut buckets);
            }
        }
        let count = buckets.rule_count;
        self.inner.store(Arc::new(buckets));
        count
    }

    pub fn count_rules(content: &str) -> usize {
        let mut buckets = DomainRuleBuckets::default();
        for line in content.lines() {
            parse_rule_line(line, "count", false, &mut buckets);
        }
        buckets.rule_count
    }

    pub fn rule_count(&self) -> usize {
        self.inner.load().rule_count
    }

    /// Evaluate a query against compiled rules.
    /// Precedence:
    /// 1. `@@` with `$important`
    /// 2. Block / `$dnsrewrite` with `$important`
    /// 3. `@@` allowlist (including `@@...$dnsrewrite`)
    /// 4. Block / `$dnsrewrite`
    pub fn check_host(
        &self,
        domain: &str,
        qtype: &str,
        client: &ClientIdentity,
    ) -> Option<FilterDecision> {
        let clean = domain.trim().trim_end_matches('.').to_ascii_lowercase();
        if clean.is_empty() {
            return None;
        }
        let qtype_upper = qtype.trim().to_ascii_uppercase();
        let buckets = self.inner.load();

        let mut allow_imp: Option<FilterDecision> = None;
        let mut block_imp: Option<FilterDecision> = None;
        let mut allow_norm: Option<FilterDecision> = None;
        let mut block_norm: Option<FilterDecision> = None;

        // Walk domain and all parent suffixes
        let mut candidate = clean.as_str();
        loop {
            if let Some(rules) = buckets.mod_rules.get(candidate) {
                for r in rules {
                    if !r.modifiers.matches(&clean, &qtype_upper, client) {
                        continue;
                    }
                    if r.is_exception {
                        if r.modifiers.important {
                            if allow_imp.is_none() {
                                allow_imp = Some(FilterDecision::Allow {
                                    rule: r.raw.clone(),
                                    list_id: r.list_id.clone(),
                                });
                            }
                        } else if allow_norm.is_none() {
                            allow_norm = Some(FilterDecision::Allow {
                                rule: r.raw.clone(),
                                list_id: r.list_id.clone(),
                            });
                        }
                    } else if let Some(ref rw) = r.modifiers.dnsrewrite {
                        let dec = FilterDecision::Rewrite {
                            rule: r.raw.clone(),
                            list_id: r.list_id.clone(),
                            rewrite: rw.clone(),
                        };
                        if r.modifiers.important {
                            if block_imp.is_none() {
                                block_imp = Some(dec);
                            }
                        } else if block_norm.is_none() {
                            block_norm = Some(dec);
                        }
                    } else {
                        let dec = FilterDecision::Block {
                            rule: r.raw.clone(),
                            list_id: r.list_id.clone(),
                        };
                        if r.modifiers.important {
                            if block_imp.is_none() {
                                block_imp = Some(dec);
                            }
                        } else if block_norm.is_none() {
                            block_norm = Some(dec);
                        }
                    }
                }
            }

            if allow_norm.is_none() {
                if let Some(list_id) = buckets.plain_allow.get(candidate) {
                    allow_norm = Some(FilterDecision::Allow {
                        rule: format!("@@||{candidate}^"),
                        list_id: list_id.clone(),
                    });
                }
            }

            if block_norm.is_none() {
                if let Some(list_id) = buckets.plain_block.get(candidate) {
                    block_norm = Some(FilterDecision::Block {
                        rule: format!("||{candidate}^"),
                        list_id: list_id.clone(),
                    });
                }
            }

            if let Some(pos) = candidate.find('.') {
                candidate = &candidate[pos + 1..];
            } else {
                break;
            }
        }

        // Check regex rules if we still might be affected (important rules can override domain rules)
        if allow_imp.is_none() {
            for rr in &buckets.regex_rules {
                if !rr.regex.is_match(&clean) {
                    continue;
                }
                let r = &rr.rule;
                if !r.modifiers.matches(&clean, &qtype_upper, client) {
                    continue;
                }
                if r.is_exception {
                    if r.modifiers.important {
                        allow_imp = Some(FilterDecision::Allow {
                            rule: r.raw.clone(),
                            list_id: r.list_id.clone(),
                        });
                        break;
                    } else if allow_norm.is_none() {
                        allow_norm = Some(FilterDecision::Allow {
                            rule: r.raw.clone(),
                            list_id: r.list_id.clone(),
                        });
                    }
                } else if let Some(ref rw) = r.modifiers.dnsrewrite {
                    let dec = FilterDecision::Rewrite {
                        rule: r.raw.clone(),
                        list_id: r.list_id.clone(),
                        rewrite: rw.clone(),
                    };
                    if r.modifiers.important {
                        if block_imp.is_none() {
                            block_imp = Some(dec);
                        }
                    } else if block_norm.is_none() {
                        block_norm = Some(dec);
                    }
                } else {
                    let dec = FilterDecision::Block {
                        rule: r.raw.clone(),
                        list_id: r.list_id.clone(),
                    };
                    if r.modifiers.important {
                        if block_imp.is_none() {
                            block_imp = Some(dec);
                        }
                    } else if block_norm.is_none() {
                        block_norm = Some(dec);
                    }
                }
            }
        }

        allow_imp.or(block_imp).or(allow_norm).or(block_norm)
    }
}

fn parse_client_cond(tok: &str) -> Option<(bool, ClientCond)> {
    let t = tok.trim().trim_matches('\'').trim_matches('"');
    if t.is_empty() {
        return None;
    }
    let (neg, body) = if let Some(rest) = t.strip_prefix('~') {
        (true, rest.trim())
    } else {
        (false, t)
    };
    if body.is_empty() {
        return None;
    }
    let cond = if let Ok(ip) = body.parse::<IpAddr>() {
        ClientCond::Ip(ip)
    } else if let Ok(net) = body.parse::<IpNet>() {
        ClientCond::Cidr(net)
    } else {
        ClientCond::Name(body.to_ascii_lowercase())
    };
    Some((neg, cond))
}

fn parse_dnsrewrite_value(val: &str) -> Option<DnsRewriteRule> {
    let v = val.trim();
    if v.is_empty() {
        return None;
    }
    let parts: Vec<&str> = v.split(';').map(|s| s.trim()).collect();
    if parts.len() == 1 {
        let one = parts[0];
        let upper = one.to_ascii_uppercase();
        if upper == "NXDOMAIN" {
            return Some(DnsRewriteRule::NxDomain);
        }
        if upper == "REFUSED" {
            return Some(DnsRewriteRule::Refused);
        }
        if let Ok(ip4) = one.parse::<std::net::Ipv4Addr>() {
            return Some(DnsRewriteRule::A(ip4));
        }
        if let Ok(ip6) = one.parse::<std::net::Ipv6Addr>() {
            return Some(DnsRewriteRule::AAAA(ip6));
        }
        if one.contains('.') {
            return Some(DnsRewriteRule::Cname(one.trim_end_matches('.').to_ascii_lowercase()));
        }
        return None;
    }
    if parts.len() >= 3 {
        let rtype = parts[1].to_ascii_uppercase();
        let target = parts[2];
        return match rtype.as_str() {
            "A" => target.parse::<std::net::Ipv4Addr>().ok().map(DnsRewriteRule::A),
            "AAAA" => target.parse::<std::net::Ipv6Addr>().ok().map(DnsRewriteRule::AAAA),
            "CNAME" => Some(DnsRewriteRule::Cname(
                target.trim_end_matches('.').to_ascii_lowercase(),
            )),
            _ => None,
        };
    }
    None
}

fn split_modifiers(mod_str: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut in_quote = false;
    for ch in mod_str.chars() {
        if ch == '\'' || ch == '"' {
            in_quote = !in_quote;
            cur.push(ch);
        } else if ch == ',' && !in_quote {
            if !cur.trim().is_empty() {
                parts.push(cur.trim().to_string());
            }
            cur.clear();
        } else {
            cur.push(ch);
        }
    }
    if !cur.trim().is_empty() {
        parts.push(cur.trim().to_string());
    }
    parts
}

fn parse_modifiers(mod_str: &str) -> (RuleModifiers, bool) {
    let mut mods = RuleModifiers::default();
    let mut has_any = false;
    for item in split_modifiers(mod_str) {
        let lower = item.to_ascii_lowercase();
        if lower == "important" {
            mods.important = true;
            has_any = true;
        } else if let Some(val) = item.strip_prefix("client=").or_else(|| item.strip_prefix("CLIENT=")) {
            let clean = val.trim().trim_matches('\'').trim_matches('"');
            for entry in clean.split('|') {
                if let Some((neg, cond)) = parse_client_cond(entry) {
                    if neg {
                        mods.clients_exc.push(cond);
                    } else {
                        mods.clients_inc.push(cond);
                    }
                    has_any = true;
                }
            }
        } else if let Some(val) = lower.strip_prefix("dnstype=") {
            for entry in val.split('|') {
                let t = entry.trim();
                if let Some(neg) = t.strip_prefix('~') {
                    if !neg.is_empty() {
                        mods.dnstypes_exc.push(neg.to_ascii_uppercase());
                        has_any = true;
                    }
                } else if !t.is_empty() {
                    mods.dnstypes_inc.push(t.to_ascii_uppercase());
                    has_any = true;
                }
            }
        } else if let Some(val) = lower.strip_prefix("denyallow=") {
            for entry in val.split('|') {
                let d = entry.trim().trim_end_matches('.');
                if !d.is_empty() {
                    mods.denyallow.push(d.to_string());
                    has_any = true;
                }
            }
        } else if item.len() > 11 && item[..11].eq_ignore_ascii_case("dnsrewrite=") {
            if let Some(rw) = parse_dnsrewrite_value(&item[11..]) {
                mods.dnsrewrite = Some(rw);
                has_any = true;
            }
        }
    }
    (mods, has_any)
}

fn find_modifier_separator(s: &str) -> Option<usize> {
    // Do not split inside regex literal /.../
    if s.starts_with('/') {
        if let Some(end_slash) = s[1..].rfind('/') {
            let after = 1 + end_slash + 1;
            if s[after..].starts_with('$') {
                return Some(after);
            }
            return None;
        }
    }
    s.find('$')
}

fn parse_rule_line(
    raw_line: &str,
    list_id: &str,
    is_whitelist_list: bool,
    buckets: &mut DomainRuleBuckets,
) {
    let trimmed = raw_line.trim();
    if trimmed.is_empty() || trimmed.starts_with('!') || trimmed.starts_with('#') {
        return;
    }
    // Skip browser cosmetic / HTML filtering rules
    if trimmed.contains("##")
        || trimmed.contains("#@#")
        || trimmed.contains("#?#")
        || trimmed.contains("$$")
        || trimmed.contains("$@$")
    {
        return;
    }

    // Hosts format: 0.0.0.0 / 127.0.0.1 / :: domain1 [domain2 ...]
    if let Some(rest) = trimmed
        .strip_prefix("0.0.0.0 ")
        .or_else(|| trimmed.strip_prefix("0.0.0.0\t"))
        .or_else(|| trimmed.strip_prefix("127.0.0.1 "))
        .or_else(|| trimmed.strip_prefix("127.0.0.1\t"))
        .or_else(|| trimmed.strip_prefix(":: "))
        .or_else(|| trimmed.strip_prefix("::\t"))
    {
        let before_comment = rest.split('#').next().unwrap_or("");
        for tok in before_comment.split_whitespace() {
            let dom = tok.trim().trim_end_matches('.').to_ascii_lowercase();
            if dom.contains('.') && dom != "localhost" && dom != "localdomain" {
                if is_whitelist_list {
                    buckets.plain_allow.entry(dom).or_insert_with(|| list_id.to_string());
                } else {
                    buckets.plain_block.entry(dom).or_insert_with(|| list_id.to_string());
                }
                buckets.rule_count += 1;
            }
        }
        return;
    }

    let (mut is_exception, body_full) = if let Some(rest) = trimmed.strip_prefix("@@") {
        (true, rest)
    } else {
        (false, trimmed)
    };
    if is_whitelist_list {
        is_exception = true;
    }

    let (pattern, modifiers, has_mods) = if let Some(idx) = find_modifier_separator(body_full) {
        let (m, hm) = parse_modifiers(&body_full[idx + 1..]);
        (&body_full[..idx], m, hm)
    } else {
        (body_full, RuleModifiers::default(), false)
    };

    // Regex rule: /.../
    if pattern.starts_with('/') && pattern.ends_with('/') && pattern.len() > 2 {
        let expr = &pattern[1..pattern.len() - 1];
        if let Ok(re) = Regex::new(&format!("(?i){expr}")) {
            buckets.regex_rules.push(RegexRule {
                regex: re,
                rule: CompiledRule {
                    raw: trimmed.to_string(),
                    list_id: list_id.to_string(),
                    is_exception,
                    modifiers,
                },
            });
            buckets.rule_count += 1;
        }
        return;
    }

    // Domain rule: ||domain^ or |domain^ or plain domain
    let dom_raw = pattern
        .strip_prefix("||")
        .or_else(|| pattern.strip_prefix('|'))
        .unwrap_or(pattern);
    let domain = dom_raw
        .split('^')
        .next()
        .unwrap_or("")
        .split('/')
        .next()
        .unwrap_or("")
        .trim()
        .trim_end_matches('.')
        .trim_start_matches("*.")
        .to_ascii_lowercase();

    if !domain.contains('.') || domain.contains(' ') || domain.contains('*') {
        return;
    }

    if !has_mods {
        if is_exception {
            buckets
                .plain_allow
                .entry(domain)
                .or_insert_with(|| list_id.to_string());
        } else {
            buckets
                .plain_block
                .entry(domain)
                .or_insert_with(|| list_id.to_string());
        }
    } else {
        buckets
            .mod_rules
            .entry(domain)
            .or_default()
            .push(CompiledRule {
                raw: trimmed.to_string(),
                list_id: list_id.to_string(),
                is_exception,
                modifiers,
            });
    }
    buckets.rule_count += 1;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn client(ip: &str, id: Option<&str>, name: Option<&str>) -> ClientIdentity {
        ClientIdentity {
            ip: ip.parse().unwrap(),
            client_id: id.map(String::from),
            mac: None,
            display_name: name.unwrap_or(ip).to_string(),
            persistent_name: name.map(String::from),
        }
    }

    #[test]
    fn filter_supports_full_adguard_dns_syntax_and_precedence() {
        let rules = r#"
! Blocklist
||doubleclick.net^
@@||safe.doubleclick.net^
||forced.example.com^$important
@@||forced.example.com^
||super-allowed.example.com^$important
@@||super-allowed.example.com^$important
0.0.0.0 hosts-ad.example.com # comment
/^track-\d+\.example\.org$/
||kids-only.example.com^$client='192.168.1.50|kids-pad'
||no-aaaa.example.com^$dnstype=AAAA
||broad.example.net^$denyallow=ok.broad.example.net
||rewrite.lan^$dnsrewrite=NOERROR;A;10.0.0.88
||nx.example.com^$dnsrewrite=NXDOMAIN
||cname.example.com^$dnsrewrite=target.example.org
"#;
        let engine = DnsFilterEngine::from_sources(&[("user", rules)]);
        let normal = client("192.168.1.20", None, None);
        let kids_ip = client("192.168.1.50", None, None);
        let kids_id = client("10.0.0.5", Some("kids-pad"), None);

        assert!(matches!(
            engine.check_host("sub.doubleclick.net", "A", &normal),
            Some(FilterDecision::Block { .. })
        ));
        assert!(matches!(
            engine.check_host("safe.doubleclick.net", "A", &normal),
            Some(FilterDecision::Allow { .. })
        ));
        // $important beats normal @@
        assert!(matches!(
            engine.check_host("forced.example.com", "A", &normal),
            Some(FilterDecision::Block { .. })
        ));
        // @@$important beats $important
        assert!(matches!(
            engine.check_host("super-allowed.example.com", "A", &normal),
            Some(FilterDecision::Allow { .. })
        ));
        // hosts format
        assert!(matches!(
            engine.check_host("hosts-ad.example.com", "A", &normal),
            Some(FilterDecision::Block { .. })
        ));
        // regex
        assert!(matches!(
            engine.check_host("track-42.example.org", "A", &normal),
            Some(FilterDecision::Block { .. })
        ));
        assert!(engine.check_host("track-abc.example.org", "A", &normal).is_none());
        // $client
        assert!(engine.check_host("kids-only.example.com", "A", &normal).is_none());
        assert!(matches!(
            engine.check_host("kids-only.example.com", "A", &kids_ip),
            Some(FilterDecision::Block { .. })
        ));
        assert!(matches!(
            engine.check_host("kids-only.example.com", "A", &kids_id),
            Some(FilterDecision::Block { .. })
        ));
        // $dnstype
        assert!(engine.check_host("no-aaaa.example.com", "A", &normal).is_none());
        assert!(matches!(
            engine.check_host("no-aaaa.example.com", "AAAA", &normal),
            Some(FilterDecision::Block { .. })
        ));
        // $denyallow
        assert!(matches!(
            engine.check_host("bad.broad.example.net", "A", &normal),
            Some(FilterDecision::Block { .. })
        ));
        assert!(engine.check_host("ok.broad.example.net", "A", &normal).is_none());
        // $dnsrewrite
        assert_eq!(
            engine.check_host("rewrite.lan", "A", &normal),
            Some(FilterDecision::Rewrite {
                rule: "||rewrite.lan^$dnsrewrite=NOERROR;A;10.0.0.88".into(),
                list_id: "user".into(),
                rewrite: DnsRewriteRule::A(Ipv4Addr::new(10, 0, 0, 88)),
            })
        );
        assert!(matches!(
            engine.check_host("nx.example.com", "A", &normal),
            Some(FilterDecision::Rewrite {
                rewrite: DnsRewriteRule::NxDomain,
                ..
            })
        ));
        assert!(matches!(
            engine.check_host("cname.example.com", "A", &normal),
            Some(FilterDecision::Rewrite {
                rewrite: DnsRewriteRule::Cname(ref t),
                ..
            }) if t == "target.example.org"
        ));
    }
}
