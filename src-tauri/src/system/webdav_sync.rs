use crate::config::models::{
    AppSettings, DnsFilterList, DnsProtocol, DnsServerPreset, FilterCategory, FilterSubscription,
    UserRuleEntry, WebDavSettings, WebDavSyncScope,
};
use crate::proxy::outbound::active_internal_proxy_url;
use crate::system::webdav::{
    auth_or_status_error, build_remote_dir_url, decrypt_backup_payload, encrypt_backup_payload,
    ensure_remote_dir, is_encrypted_envelope, normalize_remote_dir, redact_secret,
    send_webdav_request, validate_server_url, validate_webdav_settings, BACKUP_SOURCE_APP,
    DEFAULT_KDF_ITERATIONS, ERR_PASSWORD_REQUIRED_PREFIX, MAX_BACKUP_DOWNLOAD_BYTES,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use url::Url;
use uuid::Uuid;

pub const SYNC_FORMAT: &str = "adgod-sync-state";
pub const SYNC_VERSION: u32 = 1;
pub const SYNC_PLAIN_FILE: &str = "adgod-sync-state.json";
pub const SYNC_ENC_FILE: &str = "adgod-sync-state.adgod.enc.json";
pub const SYNC_BASELINE_FILE: &str = "webdav_sync_baseline.json";
pub const EPOCH_FALLBACK_TS: &str = "1970-01-01T00:00:01.000Z";
pub const DEFAULT_TOMBSTONE_RETENTION_DAYS: u32 = 90;

fn default_true() -> bool {
    true
}

fn is_false(v: &bool) -> bool {
    !*v
}

fn default_tombstone_retention_days() -> u32 {
    DEFAULT_TOMBSTONE_RETENTION_DAYS
}

fn default_sync_version() -> u32 {
    SYNC_VERSION
}

pub fn format_sync_ts(dt: DateTime<Utc>) -> String {
    dt.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}

pub fn generate_device_id(source_app: &str) -> String {
    let raw = Uuid::new_v4().simple().to_string();
    format!("{source_app}-{}", &raw[..8])
}

pub fn remote_fingerprint(server_url: &str, remote_dir: &str) -> Result<String, String> {
    let norm_server = validate_server_url(server_url)?;
    let norm_dir = normalize_remote_dir(remote_dir)?;
    Ok(format!("{norm_server}|{norm_dir}"))
}

pub fn baseline_path(data_dir: &Path) -> PathBuf {
    data_dir.join(SYNC_BASELINE_FILE)
}

pub fn is_auto_sync_due(cfg: &WebDavSettings, now: DateTime<Utc>) -> bool {
    if !cfg.enabled || !cfg.sync_enabled || cfg.server_url.trim().is_empty() {
        return false;
    }
    let interval_mins = cfg.sync_interval_minutes.max(5) as i64;
    match cfg.last_sync_at.as_deref() {
        None => true,
        Some(ts) => match DateTime::parse_from_rfc3339(ts) {
            Ok(dt) => (now - dt.with_timezone(&Utc)) >= chrono::Duration::minutes(interval_mins),
            Err(_) => true,
        },
    }
}

// ---------------------------------------------------------------------------
// Canonical keys (strictly aligned with PROTOCOL.md §11.3)
// ---------------------------------------------------------------------------

pub fn subscription_key(url: &str, id: &str) -> String {
    let u = url.trim().to_ascii_lowercase();
    if u.is_empty() {
        format!("id:{}", id.trim().to_ascii_lowercase())
    } else {
        u
    }
}

pub fn user_rule_key(rule: &str) -> String {
    rule.trim().to_string()
}

pub fn allowlist_key(domain: &str) -> String {
    domain.trim().to_ascii_lowercase()
}

pub fn dns_filter_key(url: &str, id: &str) -> String {
    subscription_key(url, id)
}

pub fn dns_user_rule_key(rule: &str) -> String {
    rule.trim().to_string()
}

pub fn dns_upstream_key(protocol: &str, endpoint: &str) -> String {
    format!(
        "{}|{}",
        protocol.trim().to_ascii_lowercase(),
        endpoint.trim()
    )
}

// ---------------------------------------------------------------------------
// SyncStateDocument schema (camelCase, PROTOCOL.md §11.3)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncItem<T> {
    pub value: T,
    pub updated_at: String,
    pub updated_by: String,
    #[serde(default)]
    pub deleted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncScalar<T> {
    pub value: T,
    pub updated_at: String,
    pub updated_by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncSubscriptionValue {
    pub id: String,
    pub name: String,
    pub url: String,
    pub category: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncUserRuleValue {
    #[serde(default)]
    pub id: String,
    pub rule: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub comment: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncDnsFilterValue {
    pub id: String,
    pub name: String,
    pub url: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncDnsUpstreamValue {
    pub id: String,
    pub name: String,
    pub protocol: String,
    pub endpoint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bootstrap_ip: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub allow_insecure_tls: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SyncSubscriptionsSection {
    pub items: BTreeMap<String, SyncItem<SyncSubscriptionValue>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SyncUserRulesSection {
    pub items: BTreeMap<String, SyncItem<SyncUserRuleValue>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SyncAllowlistSection {
    pub items: BTreeMap<String, SyncItem<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inverted: Option<SyncScalar<bool>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SyncDnsFiltersSection {
    pub items: BTreeMap<String, SyncItem<SyncDnsFilterValue>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SyncDnsUserRulesSection {
    pub items: BTreeMap<String, SyncItem<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SyncDnsUpstreamsSection {
    pub items: BTreeMap<String, SyncItem<SyncDnsUpstreamValue>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SyncStealthSection {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<SyncScalar<bool>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_trackers: Option<SyncScalar<bool>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strip_tracking_params: Option<SyncScalar<bool>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_dnt: Option<SyncScalar<bool>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hide_referer: Option<SyncScalar<bool>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block_webrtc: Option<SyncScalar<bool>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SyncSections {
    pub subscriptions: SyncSubscriptionsSection,
    pub user_rules: SyncUserRulesSection,
    pub allowlist: SyncAllowlistSection,
    pub dns_filters: SyncDnsFiltersSection,
    pub dns_user_rules: SyncDnsUserRulesSection,
    pub dns_upstreams: SyncDnsUpstreamsSection,
    pub stealth: SyncStealthSection,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncStateDocument {
    pub format: String,
    #[serde(default = "default_sync_version")]
    pub sync_version: u32,
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub updated_by: String,
    #[serde(default)]
    pub source_app: String,
    #[serde(default = "default_tombstone_retention_days")]
    pub tombstone_retention_days: u32,
    #[serde(default)]
    pub sections: SyncSections,
}

impl SyncStateDocument {
    pub fn empty(device_id: &str, now: &str) -> Self {
        Self {
            format: SYNC_FORMAT.to_string(),
            sync_version: SYNC_VERSION,
            revision: 0,
            updated_at: now.to_string(),
            updated_by: device_id.to_string(),
            source_app: BACKUP_SOURCE_APP.to_string(),
            tombstone_retention_days: DEFAULT_TOMBSTONE_RETENTION_DAYS,
            sections: SyncSections::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncBaselineFile {
    pub remote_fingerprint: String,
    pub state: SyncStateDocument,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebDavSyncResult {
    pub ok: bool,
    pub revision: u64,
    pub encrypted: bool,
    pub uploaded: bool,
    pub applied_local: bool,
    pub pulled_changes: usize,
    pub pushed_changes: usize,
    pub tombstones_pruned: usize,
    pub synced_at: String,
    pub remote_file_name: String,
    pub needs_password: bool,
    pub error: Option<String>,
}

pub struct SyncExecutionOutcome {
    pub result: WebDavSyncResult,
    pub device_id: String,
    pub etag: Option<String>,
    pub updated_settings: Option<AppSettings>,
}

// ---------------------------------------------------------------------------
// Baseline persistence
// ---------------------------------------------------------------------------

pub fn load_baseline(data_dir: &Path, fingerprint: &str) -> Option<SyncStateDocument> {
    let path = baseline_path(data_dir);
    let raw = fs::read_to_string(path).ok()?;
    let parsed: SyncBaselineFile = serde_json::from_str(raw.trim_start_matches('\u{FEFF}')).ok()?;
    if parsed.remote_fingerprint != fingerprint {
        return None;
    }
    if parsed.state.format != SYNC_FORMAT || parsed.state.sync_version != SYNC_VERSION {
        return None;
    }
    Some(parsed.state)
}

pub fn save_baseline(
    data_dir: &Path,
    fingerprint: &str,
    state: &SyncStateDocument,
) -> Result<(), String> {
    fs::create_dir_all(data_dir).map_err(|e| format!("创建数据目录失败: {e}"))?;
    let path = baseline_path(data_dir);
    let tmp = data_dir.join("webdav_sync_baseline.json.tmp");
    let wrapper = SyncBaselineFile {
        remote_fingerprint: fingerprint.to_string(),
        state: state.clone(),
    };
    let json = serde_json::to_string_pretty(&wrapper)
        .map_err(|e| format!("序列化同步基线失败: {e}"))?;
    fs::write(&tmp, json).map_err(|e| format!("写入同步基线临时文件失败: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("提交同步基线失败: {e}"))?;
    Ok(())
}

pub fn delete_baseline(data_dir: &Path) -> Result<(), String> {
    let path = baseline_path(data_dir);
    if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("删除本地同步基线失败: {e}"))?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Category / Protocol conversion helpers
// ---------------------------------------------------------------------------

fn category_to_str(cat: &FilterCategory) -> &'static str {
    match cat {
        FilterCategory::Ads => "ads",
        FilterCategory::Privacy => "privacy",
        FilterCategory::Annoyances => "annoyances",
        FilterCategory::Social => "social",
        FilterCategory::Regional => "regional",
        FilterCategory::Custom => "custom",
    }
}

fn str_to_category(raw: &str) -> FilterCategory {
    match raw.trim().to_ascii_lowercase().as_str() {
        "ads" => FilterCategory::Ads,
        "privacy" => FilterCategory::Privacy,
        "annoyances" => FilterCategory::Annoyances,
        "social" => FilterCategory::Social,
        "regional" => FilterCategory::Regional,
        _ => FilterCategory::Custom,
    }
}

fn dns_proto_to_str(proto: &DnsProtocol) -> &'static str {
    match proto {
        DnsProtocol::Doh => "doh",
        DnsProtocol::Dot => "dot",
        DnsProtocol::Udp => "udp",
    }
}

fn str_to_desktop_dns_proto(raw: &str) -> Option<DnsProtocol> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "doh" => Some(DnsProtocol::Doh),
        "dot" => Some(DnsProtocol::Dot),
        "udp" => Some(DnsProtocol::Udp),
        _ => None, // e.g., doq kept in cloud but skipped locally
    }
}

fn is_allowed_filter_url(raw: &str) -> bool {
    let lower = raw.trim().to_ascii_lowercase();
    lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("builtin://")
}

fn is_builtin_url(url: &str) -> bool {
    url.trim().to_ascii_lowercase().starts_with("builtin://")
}

// ---------------------------------------------------------------------------
// Three-way diff + LWW-Element-Set merge + 90d tombstone GC
// ---------------------------------------------------------------------------

fn build_local_items<V: Clone + PartialEq>(
    current_map: BTreeMap<String, V>,
    baseline_items: Option<&BTreeMap<String, SyncItem<V>>>,
    remote_items: Option<&BTreeMap<String, SyncItem<V>>>,
    now: &str,
    device_id: &str,
) -> BTreeMap<String, SyncItem<V>> {
    build_local_items_with_guard(current_map, baseline_items, remote_items, now, device_id, |_| {
        false
    })
}

fn build_local_items_with_guard<V: Clone + PartialEq>(
    current_map: BTreeMap<String, V>,
    baseline_items: Option<&BTreeMap<String, SyncItem<V>>>,
    remote_items: Option<&BTreeMap<String, SyncItem<V>>>,
    now: &str,
    device_id: &str,
    keep_tombstone_if_disabled: impl Fn(&V) -> bool,
) -> BTreeMap<String, SyncItem<V>> {
    let mut out = BTreeMap::new();

    match baseline_items {
        None => {
            // First sync (no baseline)
            for (k, v) in current_map {
                let exists_in_remote = remote_items.map(|r| r.contains_key(&k)).unwrap_or(false);
                let ts = if exists_in_remote {
                    // Anti-resurrection rule (§11.4): existing remote entries/tombstones win
                    EPOCH_FALLBACK_TS
                } else {
                    now
                };
                out.insert(
                    k,
                    SyncItem {
                        value: v,
                        updated_at: ts.to_string(),
                        updated_by: device_id.to_string(),
                        deleted: false,
                    },
                );
            }
        }
        Some(base) => {
            for (k, v) in &current_map {
                if let Some(b) = base.get(k) {
                    if !b.deleted && b.value == *v {
                        out.insert(k.clone(), b.clone());
                        continue;
                    }
                    // Built-in filters are kept locally with enabled=false when tombstoned remotely;
                    // do NOT treat that retained disabled entry as a local re-add over the tombstone!
                    if b.deleted && keep_tombstone_if_disabled(v) {
                        out.insert(k.clone(), b.clone());
                        continue;
                    }
                }
                // Added locally, re-added over tombstone, or modified value
                out.insert(
                    k.clone(),
                    SyncItem {
                        value: v.clone(),
                        updated_at: now.to_string(),
                        updated_by: device_id.to_string(),
                        deleted: false,
                    },
                );
            }
            for (k, b) in base {
                if current_map.contains_key(k) {
                    continue;
                }
                if !b.deleted {
                    // Deleted locally since baseline -> generate tombstone
                    out.insert(
                        k.clone(),
                        SyncItem {
                            value: b.value.clone(),
                            updated_at: now.to_string(),
                            updated_by: device_id.to_string(),
                            deleted: true,
                        },
                    );
                } else {
                    // Keep existing baseline tombstone
                    out.insert(k.clone(), b.clone());
                }
            }
        }
    }

    out
}

fn build_local_scalar<T: Clone + PartialEq>(
    current_val: T,
    baseline: Option<&SyncScalar<T>>,
    remote_exists: bool,
    now: &str,
    device_id: &str,
) -> SyncScalar<T> {
    match baseline {
        None => SyncScalar {
            value: current_val,
            updated_at: if remote_exists {
                EPOCH_FALLBACK_TS.to_string()
            } else {
                now.to_string()
            },
            updated_by: device_id.to_string(),
        },
        Some(b) => {
            if b.value == current_val {
                b.clone()
            } else {
                SyncScalar {
                    value: current_val,
                    updated_at: now.to_string(),
                    updated_by: device_id.to_string(),
                }
            }
        }
    }
}

fn pick_winning_item<V: Clone>(local: &SyncItem<V>, remote: &SyncItem<V>) -> SyncItem<V> {
    match (
        local.updated_at.as_str(),
        local.updated_by.as_str(),
    )
        .cmp(&(remote.updated_at.as_str(), remote.updated_by.as_str()))
    {
        std::cmp::Ordering::Greater => local.clone(),
        std::cmp::Ordering::Less => remote.clone(),
        std::cmp::Ordering::Equal => {
            // Tie-breaker: deleted == true wins (§11.4)
            if local.deleted {
                local.clone()
            } else {
                remote.clone()
            }
        }
    }
}

fn merge_items<V: Clone>(
    local: &BTreeMap<String, SyncItem<V>>,
    remote: &BTreeMap<String, SyncItem<V>>,
) -> BTreeMap<String, SyncItem<V>> {
    let mut merged = BTreeMap::new();
    for (k, r_item) in remote {
        if let Some(l_item) = local.get(k) {
            merged.insert(k.clone(), pick_winning_item(l_item, r_item));
        } else {
            merged.insert(k.clone(), r_item.clone());
        }
    }
    for (k, l_item) in local {
        if !merged.contains_key(k) {
            merged.insert(k.clone(), l_item.clone());
        }
    }
    merged
}

fn merge_scalar<T: Clone>(
    local: Option<&SyncScalar<T>>,
    remote: Option<&SyncScalar<T>>,
) -> Option<SyncScalar<T>> {
    match (local, remote) {
        (None, None) => None,
        (Some(l), None) => Some(l.clone()),
        (None, Some(r)) => Some(r.clone()),
        (Some(l), Some(r)) => match (l.updated_at.as_str(), l.updated_by.as_str())
            .cmp(&(r.updated_at.as_str(), r.updated_by.as_str()))
        {
            std::cmp::Ordering::Greater => Some(l.clone()),
            _ => Some(r.clone()),
        },
    }
}

fn prune_tombstones<V>(
    items: &mut BTreeMap<String, SyncItem<V>>,
    now_dt: DateTime<Utc>,
    retention_days: u32,
) -> usize {
    let max_age = chrono::Duration::days(retention_days as i64);
    let mut pruned = 0usize;
    items.retain(|_, item| {
        if !item.deleted {
            return true;
        }
        if let Ok(ts) = DateTime::parse_from_rfc3339(&item.updated_at) {
            if (now_dt - ts.with_timezone(&Utc)) > max_age {
                pruned += 1;
                return false;
            }
        }
        true
    });
    pruned
}

fn count_item_diffs<V: PartialEq>(
    before: Option<&BTreeMap<String, SyncItem<V>>>,
    after: &BTreeMap<String, SyncItem<V>>,
) -> usize {
    let mut count = 0usize;
    match before {
        None => after.len(),
        Some(prev) => {
            for (k, a) in after {
                if prev.get(k) != Some(a) {
                    count += 1;
                }
            }
            for k in prev.keys() {
                if !after.contains_key(k) {
                    count += 1;
                }
            }
            count
        }
    }
}

fn count_scalar_diff<T: PartialEq>(
    before: Option<&SyncScalar<T>>,
    after: Option<&SyncScalar<T>>,
) -> usize {
    if before != after { 1 } else { 0 }
}

fn section_baseline_or_none<'a>(
    baseline: Option<&'a SyncStateDocument>,
    has_prior_data: bool,
) -> Option<&'a SyncStateDocument> {
    if has_prior_data {
        baseline
    } else {
        None
    }
}

pub fn build_and_merge_sync_state(
    settings: &AppSettings,
    scope: &WebDavSyncScope,
    baseline: Option<&SyncStateDocument>,
    remote: Option<&SyncStateDocument>,
    now_dt: DateTime<Utc>,
    device_id: &str,
) -> (SyncStateDocument, SyncStateDocument, bool, usize, usize) {
    let now = format_sync_ts(now_dt);
    let retention_days = remote
        .map(|r| r.tombstone_retention_days.max(1))
        .unwrap_or(DEFAULT_TOMBSTONE_RETENTION_DAYS);

    let mut merged_sections = remote.map(|r| r.sections.clone()).unwrap_or_default();
    let mut next_baseline_sections = baseline.map(|b| b.sections.clone()).unwrap_or_default();
    let mut tombstones_pruned = 0usize;
    let mut pushed_changes = 0usize;

    // 1. Subscriptions
    if scope.subscriptions {
        let mut local_map = BTreeMap::new();
        for s in &settings.ad_blocker.subscriptions {
            let key = subscription_key(&s.url, &s.id);
            local_map.insert(
                key,
                SyncSubscriptionValue {
                    id: s.id.trim().to_string(),
                    name: s.name.trim().to_string(),
                    url: s.url.trim().to_string(),
                    category: category_to_str(&s.category).to_string(),
                    enabled: s.enabled,
                },
            );
        }
        let base_items = section_baseline_or_none(
            baseline,
            baseline
                .map(|b| !b.sections.subscriptions.items.is_empty())
                .unwrap_or(false),
        )
        .map(|b| &b.sections.subscriptions.items);
        let remote_items = remote.map(|r| &r.sections.subscriptions.items);
        let local_items = build_local_items_with_guard(
            local_map,
            base_items,
            remote_items,
            &now,
            device_id,
            |v| is_builtin_url(&v.url) && !v.enabled,
        );
        let mut merged_items = merge_items(&local_items, remote_items.unwrap_or(&BTreeMap::new()));
        tombstones_pruned += prune_tombstones(&mut merged_items, now_dt, retention_days);
        pushed_changes += count_item_diffs(remote_items, &merged_items);
        merged_sections.subscriptions.items = merged_items.clone();
        next_baseline_sections.subscriptions.items = merged_items;
    }

    // 2. User Rules
    if scope.user_rules {
        let mut local_map = BTreeMap::new();
        for r in &settings.ad_blocker.user_rules {
            let key = user_rule_key(&r.rule);
            if key.is_empty() {
                continue;
            }
            local_map.insert(
                key.clone(),
                SyncUserRuleValue {
                    id: r.id.trim().to_string(),
                    rule: key,
                    enabled: r.enabled,
                    comment: r.comment.clone(),
                },
            );
        }
        let base_items = section_baseline_or_none(
            baseline,
            baseline
                .map(|b| !b.sections.user_rules.items.is_empty())
                .unwrap_or(false),
        )
        .map(|b| &b.sections.user_rules.items);
        let remote_items = remote.map(|r| &r.sections.user_rules.items);
        let local_items = build_local_items(local_map, base_items, remote_items, &now, device_id);
        let mut merged_items = merge_items(&local_items, remote_items.unwrap_or(&BTreeMap::new()));
        tombstones_pruned += prune_tombstones(&mut merged_items, now_dt, retention_days);
        pushed_changes += count_item_diffs(remote_items, &merged_items);
        merged_sections.user_rules.items = merged_items.clone();
        next_baseline_sections.user_rules.items = merged_items;
    }

    // 3. Allowlist (including inverted scalar)
    if scope.allowlist {
        let mut local_map = BTreeMap::new();
        for dom in &settings.ad_blocker.allowlist {
            let key = allowlist_key(dom);
            if key.is_empty() {
                continue;
            }
            local_map.insert(key.clone(), key);
        }
        let has_base = baseline
            .map(|b| !b.sections.allowlist.items.is_empty() || b.sections.allowlist.inverted.is_some())
            .unwrap_or(false);
        let base_section = section_baseline_or_none(baseline, has_base).map(|b| &b.sections.allowlist);
        let remote_items = remote.map(|r| &r.sections.allowlist.items);
        let local_items = build_local_items(
            local_map,
            base_section.map(|s| &s.items),
            remote_items,
            &now,
            device_id,
        );
        let mut merged_items = merge_items(&local_items, remote_items.unwrap_or(&BTreeMap::new()));
        tombstones_pruned += prune_tombstones(&mut merged_items, now_dt, retention_days);

        let local_inv = build_local_scalar(
            settings.ad_blocker.allowlist_inverted,
            base_section.and_then(|s| s.inverted.as_ref()),
            remote.is_some(),
            &now,
            device_id,
        );
        let merged_inv = merge_scalar(
            Some(&local_inv),
            remote.and_then(|r| r.sections.allowlist.inverted.as_ref()),
        );
        pushed_changes += count_item_diffs(remote_items, &merged_items);
        pushed_changes += count_scalar_diff(
            remote.and_then(|r| r.sections.allowlist.inverted.as_ref()),
            merged_inv.as_ref(),
        );
        merged_sections.allowlist = SyncAllowlistSection {
            items: merged_items.clone(),
            inverted: merged_inv.clone(),
        };
        next_baseline_sections.allowlist = SyncAllowlistSection {
            items: merged_items,
            inverted: merged_inv,
        };
    }

    // 4. DNS Filters
    if scope.dns_filters {
        let mut local_map = BTreeMap::new();
        for f in &settings.dns.dns_filters {
            let key = dns_filter_key(&f.url, &f.id);
            local_map.insert(
                key,
                SyncDnsFilterValue {
                    id: f.id.trim().to_string(),
                    name: f.name.trim().to_string(),
                    url: f.url.trim().to_string(),
                    enabled: f.enabled,
                },
            );
        }
        let base_items = section_baseline_or_none(
            baseline,
            baseline
                .map(|b| !b.sections.dns_filters.items.is_empty())
                .unwrap_or(false),
        )
        .map(|b| &b.sections.dns_filters.items);
        let remote_items = remote.map(|r| &r.sections.dns_filters.items);
        let local_items = build_local_items_with_guard(
            local_map,
            base_items,
            remote_items,
            &now,
            device_id,
            |v| is_builtin_url(&v.url) && !v.enabled,
        );
        let mut merged_items = merge_items(&local_items, remote_items.unwrap_or(&BTreeMap::new()));
        tombstones_pruned += prune_tombstones(&mut merged_items, now_dt, retention_days);
        pushed_changes += count_item_diffs(remote_items, &merged_items);
        merged_sections.dns_filters.items = merged_items.clone();
        next_baseline_sections.dns_filters.items = merged_items;
    }

    // 5. DNS User Rules
    if scope.dns_user_rules {
        let mut local_map = BTreeMap::new();
        for rule in &settings.dns.dns_user_rules {
            let key = dns_user_rule_key(rule);
            if key.is_empty() {
                continue;
            }
            local_map.insert(key.clone(), key);
        }
        let base_items = section_baseline_or_none(
            baseline,
            baseline
                .map(|b| !b.sections.dns_user_rules.items.is_empty())
                .unwrap_or(false),
        )
        .map(|b| &b.sections.dns_user_rules.items);
        let remote_items = remote.map(|r| &r.sections.dns_user_rules.items);
        let local_items = build_local_items(local_map, base_items, remote_items, &now, device_id);
        let mut merged_items = merge_items(&local_items, remote_items.unwrap_or(&BTreeMap::new()));
        tombstones_pruned += prune_tombstones(&mut merged_items, now_dt, retention_days);
        pushed_changes += count_item_diffs(remote_items, &merged_items);
        merged_sections.dns_user_rules.items = merged_items.clone();
        next_baseline_sections.dns_user_rules.items = merged_items;
    }

    // 6. DNS Upstreams (default false; Desktop NEVER tombstones or deletes `doq`!)
    if scope.dns_upstreams {
        let mut local_map = BTreeMap::new();
        for srv in &settings.dns.servers {
            let proto = dns_proto_to_str(&srv.protocol);
            let ep = srv.endpoint.trim();
            if ep.is_empty() {
                continue;
            }
            let key = dns_upstream_key(proto, ep);
            local_map.insert(
                key,
                SyncDnsUpstreamValue {
                    id: srv.id.trim().to_string(),
                    name: srv.name.trim().to_string(),
                    protocol: proto.to_string(),
                    endpoint: ep.to_string(),
                    bootstrap_ip: srv.bootstrap_ip.clone(),
                    allow_insecure_tls: srv.allow_insecure_tls,
                },
            );
        }
        // Filter out unsupported protocols (e.g. `doq`) from baseline diff so Desktop
        // NEVER generates a tombstone deleting `doq` upstreams owned by Android/Home!
        let supported_base: Option<BTreeMap<String, SyncItem<SyncDnsUpstreamValue>>> =
            section_baseline_or_none(
                baseline,
                baseline
                    .map(|b| {
                        b.sections
                            .dns_upstreams
                            .items
                            .values()
                            .any(|it| str_to_desktop_dns_proto(&it.value.protocol).is_some())
                    })
                    .unwrap_or(false),
            )
            .map(|b| {
                b.sections
                    .dns_upstreams
                    .items
                    .iter()
                    .filter(|(_, it)| str_to_desktop_dns_proto(&it.value.protocol).is_some())
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect()
            });
        let remote_items = remote.map(|r| &r.sections.dns_upstreams.items);
        let local_items = build_local_items(
            local_map,
            supported_base.as_ref(),
            remote_items,
            &now,
            device_id,
        );
        let mut merged_items = merge_items(&local_items, remote_items.unwrap_or(&BTreeMap::new()));
        // Also ensure any unsupported-protocol baseline items remain preserved if remote omitted nothing
        // (If remote explicitly has a tombstone for `doq`, remote already won in merged_items.)
        if let Some(b) = baseline {
            for (k, item) in &b.sections.dns_upstreams.items {
                if str_to_desktop_dns_proto(&item.value.protocol).is_none()
                    && !merged_items.contains_key(k)
                    && !item.deleted
                {
                    merged_items.insert(k.clone(), item.clone());
                }
            }
        }
        tombstones_pruned += prune_tombstones(&mut merged_items, now_dt, retention_days);
        pushed_changes += count_item_diffs(remote_items, &merged_items);
        merged_sections.dns_upstreams.items = merged_items.clone();
        next_baseline_sections.dns_upstreams.items = merged_items;
    }

    // 7. Stealth (6 shared booleans)
    if scope.stealth {
        let has_base = baseline
            .map(|b| {
                let s = &b.sections.stealth;
                s.enabled.is_some()
                    || s.block_trackers.is_some()
                    || s.strip_tracking_params.is_some()
                    || s.send_dnt.is_some()
                    || s.hide_referer.is_some()
                    || s.block_webrtc.is_some()
            })
            .unwrap_or(false);
        let base_s = section_baseline_or_none(baseline, has_base).map(|b| &b.sections.stealth);
        let rem_s = remote.map(|r| &r.sections.stealth);
        let rem_exists = remote.is_some();

        macro_rules! merge_stealth_field {
            ($field:ident) => {{
                let l = build_local_scalar(
                    settings.stealth.$field,
                    base_s.and_then(|s| s.$field.as_ref()),
                    rem_exists,
                    &now,
                    device_id,
                );
                let m = merge_scalar(Some(&l), rem_s.and_then(|s| s.$field.as_ref()));
                pushed_changes += count_scalar_diff(rem_s.and_then(|s| s.$field.as_ref()), m.as_ref());
                m
            }};
        }

        let merged_stealth = SyncStealthSection {
            enabled: merge_stealth_field!(enabled),
            block_trackers: merge_stealth_field!(block_trackers),
            strip_tracking_params: merge_stealth_field!(strip_tracking_params),
            send_dnt: merge_stealth_field!(send_dnt),
            hide_referer: merge_stealth_field!(hide_referer),
            block_webrtc: merge_stealth_field!(block_webrtc),
        };
        merged_sections.stealth = merged_stealth.clone();
        next_baseline_sections.stealth = merged_stealth;
    }

    let changed_vs_remote = match remote {
        None => true,
        Some(r) => {
            serde_json::to_value(&merged_sections).ok() != serde_json::to_value(&r.sections).ok()
        }
    };

    let next_rev = if changed_vs_remote {
        remote.map(|r| r.revision).unwrap_or(0) + 1
    } else {
        remote.map(|r| r.revision).unwrap_or(0)
    };

    let merged_doc = SyncStateDocument {
        format: SYNC_FORMAT.to_string(),
        sync_version: SYNC_VERSION,
        revision: next_rev,
        updated_at: if changed_vs_remote {
            now.clone()
        } else {
            remote.map(|r| r.updated_at.clone()).unwrap_or(now.clone())
        },
        updated_by: if changed_vs_remote {
            device_id.to_string()
        } else {
            remote
                .map(|r| r.updated_by.clone())
                .unwrap_or_else(|| device_id.to_string())
        },
        source_app: if changed_vs_remote {
            BACKUP_SOURCE_APP.to_string()
        } else {
            remote
                .map(|r| r.source_app.clone())
                .unwrap_or_else(|| BACKUP_SOURCE_APP.to_string())
        },
        tombstone_retention_days: retention_days,
        sections: merged_sections,
    };

    let baseline_doc = SyncStateDocument {
        format: SYNC_FORMAT.to_string(),
        sync_version: SYNC_VERSION,
        revision: next_rev,
        updated_at: merged_doc.updated_at.clone(),
        updated_by: merged_doc.updated_by.clone(),
        source_app: merged_doc.source_app.clone(),
        tombstone_retention_days: retention_days,
        sections: next_baseline_sections,
    };

    (
        merged_doc,
        baseline_doc,
        changed_vs_remote,
        pushed_changes,
        tombstones_pruned,
    )
}

// ---------------------------------------------------------------------------
// Apply merged state back to local Desktop AppSettings (with isolation red line)
// ---------------------------------------------------------------------------

pub fn apply_merged_to_settings(
    settings: &mut AppSettings,
    scope: &WebDavSyncScope,
    merged: &SyncStateDocument,
) -> (bool, usize) {
    let mut pulled_changes = 0usize;

    let preserved_webdav = settings.webdav.clone();
    let preserved_network = settings.network.clone();
    let preserved_outbound = settings.outbound_proxy.clone();
    let preserved_autostart = settings.general.autostart;
    let preserved_apps = settings.apps.clone();

    // 1. Subscriptions (built-in entries protected from tombstone deletion -> disable only)
    if scope.subscriptions {
        let mut to_remove_indices: Vec<usize> = Vec::new();
        let mut handled_keys: HashSet<String> = HashSet::new();

        for (idx, sub) in settings.ad_blocker.subscriptions.iter_mut().enumerate() {
            let key = subscription_key(&sub.url, &sub.id);
            handled_keys.insert(key.clone());
            if let Some(item) = merged.sections.subscriptions.items.get(&key) {
                let is_builtin = sub.builtin || is_builtin_url(&sub.url);
                if item.deleted {
                    if is_builtin {
                        if sub.enabled {
                            sub.enabled = false;
                            pulled_changes += 1;
                        }
                    } else {
                        to_remove_indices.push(idx);
                        pulled_changes += 1;
                    }
                } else {
                    if sub.enabled != item.value.enabled {
                        sub.enabled = item.value.enabled;
                        pulled_changes += 1;
                    }
                    if !is_builtin {
                        let next_name = item.value.name.trim();
                        if !next_name.is_empty() && sub.name != next_name {
                            sub.name = next_name.to_string();
                            pulled_changes += 1;
                        }
                        let next_cat = str_to_category(&item.value.category);
                        if sub.category != next_cat {
                            sub.category = next_cat;
                            pulled_changes += 1;
                        }
                    }
                }
            }
        }
        for idx in to_remove_indices.into_iter().rev() {
            settings.ad_blocker.subscriptions.remove(idx);
        }
        for (key, item) in &merged.sections.subscriptions.items {
            if item.deleted || handled_keys.contains(key) {
                continue;
            }
            let url = item.value.url.trim();
            if url.is_empty() || !is_allowed_filter_url(url) {
                continue;
            }
            let id = if item.value.id.trim().is_empty() {
                format!("sub-{}", Uuid::new_v4().simple())
            } else {
                item.value.id.trim().to_string()
            };
            settings.ad_blocker.subscriptions.push(FilterSubscription {
                id,
                name: if item.value.name.trim().is_empty() {
                    url.to_string()
                } else {
                    item.value.name.trim().to_string()
                },
                description: "跨端同步订阅过滤器".into(),
                category: str_to_category(&item.value.category),
                url: url.to_string(),
                enabled: item.value.enabled,
                builtin: is_builtin_url(url),
                rule_count: 0,
                last_updated: None,
                last_error: None,
            });
            pulled_changes += 1;
        }
    }

    // 2. User Rules
    if scope.user_rules {
        let mut to_remove_indices: Vec<usize> = Vec::new();
        let mut handled_keys: HashSet<String> = HashSet::new();

        for (idx, r) in settings.ad_blocker.user_rules.iter_mut().enumerate() {
            let key = user_rule_key(&r.rule);
            handled_keys.insert(key.clone());
            if let Some(item) = merged.sections.user_rules.items.get(&key) {
                if item.deleted {
                    to_remove_indices.push(idx);
                    pulled_changes += 1;
                } else {
                    if r.enabled != item.value.enabled {
                        r.enabled = item.value.enabled;
                        pulled_changes += 1;
                    }
                    if r.comment != item.value.comment {
                        r.comment = item.value.comment.clone();
                        pulled_changes += 1;
                    }
                }
            }
        }
        for idx in to_remove_indices.into_iter().rev() {
            settings.ad_blocker.user_rules.remove(idx);
        }
        for (key, item) in &merged.sections.user_rules.items {
            if item.deleted || handled_keys.contains(key) {
                continue;
            }
            let rule_text = user_rule_key(&item.value.rule);
            if rule_text.is_empty() {
                continue;
            }
            settings.ad_blocker.user_rules.push(UserRuleEntry {
                id: if item.value.id.trim().is_empty() {
                    Uuid::new_v4().to_string()
                } else {
                    item.value.id.trim().to_string()
                },
                rule: rule_text,
                enabled: item.value.enabled,
                comment: item.value.comment.clone(),
            });
            pulled_changes += 1;
        }
    }

    // 3. Allowlist
    if scope.allowlist {
        let mut next_allow: Vec<String> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut removed = 0usize;
        let mut added = 0usize;

        for dom in &settings.ad_blocker.allowlist {
            let key = allowlist_key(dom);
            if key.is_empty() {
                continue;
            }
            let deleted = merged
                .sections
                .allowlist
                .items
                .get(&key)
                .map(|it| it.deleted)
                .unwrap_or(false);
            if deleted {
                removed += 1;
                continue;
            }
            if seen.insert(key.clone()) {
                next_allow.push(dom.trim().to_string());
            }
        }
        for (key, item) in &merged.sections.allowlist.items {
            if item.deleted {
                continue;
            }
            let norm = allowlist_key(&item.value);
            if norm.is_empty() || seen.contains(&norm) {
                continue;
            }
            seen.insert(norm.clone());
            next_allow.push(key.clone());
            added += 1;
        }
        if removed > 0 || added > 0 {
            settings.ad_blocker.allowlist = next_allow;
            pulled_changes += removed + added;
        }
        if let Some(ref inv) = merged.sections.allowlist.inverted {
            if settings.ad_blocker.allowlist_inverted != inv.value {
                settings.ad_blocker.allowlist_inverted = inv.value;
                pulled_changes += 1;
            }
        }
    }

    // 4. DNS Filters (built-in entries protected from tombstone deletion -> disable only)
    if scope.dns_filters {
        let mut to_remove_indices: Vec<usize> = Vec::new();
        let mut handled_keys: HashSet<String> = HashSet::new();

        for (idx, df) in settings.dns.dns_filters.iter_mut().enumerate() {
            let key = dns_filter_key(&df.url, &df.id);
            handled_keys.insert(key.clone());
            if let Some(item) = merged.sections.dns_filters.items.get(&key) {
                let is_builtin = df.builtin || is_builtin_url(&df.url);
                if item.deleted {
                    if is_builtin {
                        if df.enabled {
                            df.enabled = false;
                            pulled_changes += 1;
                        }
                    } else {
                        to_remove_indices.push(idx);
                        pulled_changes += 1;
                    }
                } else {
                    if df.enabled != item.value.enabled {
                        df.enabled = item.value.enabled;
                        pulled_changes += 1;
                    }
                    if !is_builtin {
                        let next_name = item.value.name.trim();
                        if !next_name.is_empty() && df.name != next_name {
                            df.name = next_name.to_string();
                            pulled_changes += 1;
                        }
                    }
                }
            }
        }
        for idx in to_remove_indices.into_iter().rev() {
            settings.dns.dns_filters.remove(idx);
        }
        for (key, item) in &merged.sections.dns_filters.items {
            if item.deleted || handled_keys.contains(key) {
                continue;
            }
            let url = item.value.url.trim();
            if url.is_empty() || !is_allowed_filter_url(url) {
                continue;
            }
            let id = if item.value.id.trim().is_empty() {
                format!("dns-{}", Uuid::new_v4().simple())
            } else {
                item.value.id.trim().to_string()
            };
            settings.dns.dns_filters.push(DnsFilterList {
                id,
                name: if item.value.name.trim().is_empty() {
                    url.to_string()
                } else {
                    item.value.name.trim().to_string()
                },
                url: url.to_string(),
                enabled: item.value.enabled,
                builtin: is_builtin_url(url),
                rule_count: 0,
                last_updated: None,
            });
            pulled_changes += 1;
        }
    }

    // 5. DNS User Rules
    if scope.dns_user_rules {
        let mut next_rules: Vec<String> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut removed = 0usize;
        let mut added = 0usize;

        for rule in &settings.dns.dns_user_rules {
            let key = dns_user_rule_key(rule);
            if key.is_empty() {
                continue;
            }
            let deleted = merged
                .sections
                .dns_user_rules
                .items
                .get(&key)
                .map(|it| it.deleted)
                .unwrap_or(false);
            if deleted {
                removed += 1;
                continue;
            }
            if seen.insert(key.clone()) {
                next_rules.push(key);
            }
        }
        for (key, item) in &merged.sections.dns_user_rules.items {
            if item.deleted {
                continue;
            }
            let norm = dns_user_rule_key(&item.value);
            if norm.is_empty() || seen.contains(&norm) {
                continue;
            }
            seen.insert(norm.clone());
            next_rules.push(key.clone());
            added += 1;
        }
        if removed > 0 || added > 0 {
            settings.dns.dns_user_rules = next_rules;
            pulled_changes += removed + added;
        }
    }

    // 6. DNS Upstreams (only apply doh/dot/udp locally; ignore doq locally)
    if scope.dns_upstreams {
        let mut to_remove_indices: Vec<usize> = Vec::new();
        let mut handled_keys: HashSet<String> = HashSet::new();
        let mut remaining_servers = settings.dns.servers.len();

        for (idx, srv) in settings.dns.servers.iter_mut().enumerate() {
            let key = dns_upstream_key(dns_proto_to_str(&srv.protocol), &srv.endpoint);
            handled_keys.insert(key.clone());
            if let Some(item) = merged.sections.dns_upstreams.items.get(&key) {
                if item.deleted {
                    if remaining_servers > 1 && settings.dns.selected_server_id != srv.id {
                        to_remove_indices.push(idx);
                        remaining_servers -= 1;
                        pulled_changes += 1;
                    }
                } else {
                    let next_name = item.value.name.trim();
                    if !next_name.is_empty() && srv.name != next_name {
                        srv.name = next_name.to_string();
                        pulled_changes += 1;
                    }
                    if srv.bootstrap_ip != item.value.bootstrap_ip {
                        srv.bootstrap_ip = item.value.bootstrap_ip.clone();
                        pulled_changes += 1;
                    }
                    let allow_insecure = if srv.protocol == DnsProtocol::Udp {
                        false
                    } else {
                        item.value.allow_insecure_tls
                    };
                    if srv.allow_insecure_tls != allow_insecure {
                        srv.allow_insecure_tls = allow_insecure;
                        pulled_changes += 1;
                    }
                }
            }
        }
        for idx in to_remove_indices.into_iter().rev() {
            settings.dns.servers.remove(idx);
        }
        for (key, item) in &merged.sections.dns_upstreams.items {
            if item.deleted || handled_keys.contains(key) {
                continue;
            }
            let Some(proto) = str_to_desktop_dns_proto(&item.value.protocol) else {
                continue; // Keep `doq` in cloud/baseline only
            };
            let ep = item.value.endpoint.trim();
            if ep.is_empty() {
                continue;
            }
            let mut id = if item.value.id.trim().is_empty() {
                format!("sync-dns-{}", Uuid::new_v4().simple())
            } else {
                item.value.id.trim().to_string()
            };
            if settings.dns.servers.iter().any(|s| s.id == id) {
                id = format!("{id}-{}", &Uuid::new_v4().simple().to_string()[..6]);
            }
            settings.dns.servers.push(DnsServerPreset {
                id,
                name: if item.value.name.trim().is_empty() {
                    ep.to_string()
                } else {
                    item.value.name.trim().to_string()
                },
                provider: "Synced".into(),
                description: "跨端同步 DNS 上游".into(),
                protocol: proto.clone(),
                endpoint: ep.to_string(),
                bootstrap_ip: item.value.bootstrap_ip.clone(),
                custom: true,
                last_latency_ms: None,
                allow_insecure_tls: if proto == DnsProtocol::Udp {
                    false
                } else {
                    item.value.allow_insecure_tls
                },
            });
            pulled_changes += 1;
        }
    }

    // 7. Stealth (6 shared booleans only)
    if scope.stealth {
        macro_rules! apply_stealth_bool {
            ($field:ident) => {
                if let Some(ref sc) = merged.sections.stealth.$field {
                    if settings.stealth.$field != sc.value {
                        settings.stealth.$field = sc.value;
                        pulled_changes += 1;
                    }
                }
            };
        }
        apply_stealth_bool!(enabled);
        apply_stealth_bool!(block_trackers);
        apply_stealth_bool!(strip_tracking_params);
        apply_stealth_bool!(send_dnt);
        apply_stealth_bool!(hide_referer);
        apply_stealth_bool!(block_webrtc);
    }

    // Hard isolation invariants (§11.5)
    settings.webdav = preserved_webdav;
    settings.network = preserved_network;
    settings.outbound_proxy = preserved_outbound;
    settings.general.autostart = preserved_autostart;
    settings.apps = preserved_apps;

    (pulled_changes > 0, pulled_changes)
}

// ---------------------------------------------------------------------------
// Remote HTTP transport with encryption anti-fork & ETag/If-Match 412 retry
// ---------------------------------------------------------------------------

fn build_sync_file_url(server_url: &str, remote_dir: &str, file_name: &str) -> Result<Url, String> {
    if file_name != SYNC_PLAIN_FILE && file_name != SYNC_ENC_FILE {
        return Err("非法同步文件名".into());
    }
    let mut url = build_remote_dir_url(server_url, remote_dir)?;
    {
        let mut segs = url
            .path_segments_mut()
            .map_err(|_| "WebDAV URL 不支持路径段".to_string())?;
        segs.pop_if_empty();
        segs.push(file_name);
    }
    Ok(url)
}

async fn get_sync_file(
    valid: &WebDavSettings,
    proxy_url: Option<&str>,
    file_name: &str,
) -> Result<Option<(String, Option<String>)>, String> {
    let url = build_sync_file_url(&valid.server_url, &valid.remote_dir, file_name)?;
    let resp = send_webdav_request(valid, proxy_url, reqwest::Method::GET, &url, &[], None, false)
        .await?;
    let status = resp.status();
    if status.as_u16() == 404 {
        return Ok(None);
    }
    if !status.is_success() {
        return Err(auth_or_status_error(&format!("读取同步文件 {file_name}"), status));
    }
    let etag = resp
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if let Some(len) = resp.content_length() {
        if len > MAX_BACKUP_DOWNLOAD_BYTES as u64 {
            return Err("远程同步文件过大（超过 32 MiB 限制）".into());
        }
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| redact_secret(&format!("读取同步文件内容失败: {e}"), valid))?;
    if bytes.len() > MAX_BACKUP_DOWNLOAD_BYTES {
        return Err("远程同步文件过大（超过 32 MiB 限制）".into());
    }
    let text = String::from_utf8(bytes.to_vec())
        .map_err(|_| "远程同步文件不是有效的 UTF-8 文本".to_string())?;
    Ok(Some((text, etag)))
}

enum PutSyncOutcome {
    Ok { etag: Option<String> },
    PreconditionFailed,
    PreconditionUnsupported,
}

async fn put_sync_file(
    valid: &WebDavSettings,
    proxy_url: Option<&str>,
    file_name: &str,
    payload: Vec<u8>,
    if_match: Option<&str>,
) -> Result<PutSyncOutcome, String> {
    let url = build_sync_file_url(&valid.server_url, &valid.remote_dir, file_name)?;
    let mut headers = vec![("Content-Type", "application/json; charset=utf-8")];
    if let Some(etag) = if_match.map(str::trim).filter(|s| !s.is_empty()) {
        headers.push(("If-Match", etag));
    }
    let resp = send_webdav_request(
        valid,
        proxy_url,
        reqwest::Method::PUT,
        &url,
        &headers,
        Some(payload),
        false,
    )
    .await?;
    let status = resp.status();
    let code = status.as_u16();
    if matches!(code, 200 | 201 | 204) {
        let etag = resp
            .headers()
            .get("etag")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        Ok(PutSyncOutcome::Ok { etag })
    } else if code == 412 {
        Ok(PutSyncOutcome::PreconditionFailed)
    } else if code == 501 && if_match.is_some() {
        Ok(PutSyncOutcome::PreconditionUnsupported)
    } else {
        Err(auth_or_status_error(&format!("上传同步文件 {file_name}"), status))
    }
}

async fn try_delete_plain_after_migration(valid: &WebDavSettings, proxy_url: Option<&str>) {
    if let Ok(url) = build_sync_file_url(&valid.server_url, &valid.remote_dir, SYNC_PLAIN_FILE) {
        let _ = send_webdav_request(
            valid,
            proxy_url,
            reqwest::Method::DELETE,
            &url,
            &[],
            None,
            false,
        )
        .await;
    }
}

fn parse_sync_document(raw: &str) -> Result<SyncStateDocument, String> {
    let cleaned = raw.trim_start_matches('\u{FEFF}').trim();
    let doc: SyncStateDocument =
        serde_json::from_str(cleaned).map_err(|e| format!("解析同步文档失败: {e}"))?;
    if doc.format != SYNC_FORMAT {
        return Err(format!("不支持的同步文档格式：{}", doc.format));
    }
    if doc.sync_version != SYNC_VERSION {
        return Err(format!("不支持的同步文档版本：{}", doc.sync_version));
    }
    Ok(doc)
}

pub async fn run_sync(
    data_dir: &Path,
    settings: &AppSettings,
    cfg: &WebDavSettings,
    password_override: Option<&str>,
) -> Result<SyncExecutionOutcome, String> {
    let valid = validate_webdav_settings(cfg, true)?;
    let proxy_url = active_internal_proxy_url(settings);
    let fingerprint = remote_fingerprint(&valid.server_url, &valid.remote_dir)?;
    let device_id = if valid.sync_device_id.trim().is_empty() {
        generate_device_id(BACKUP_SOURCE_APP)
    } else {
        valid.sync_device_id.trim().to_string()
    };

    let effective_enc_pwd = password_override
        .filter(|s| !s.is_empty())
        .unwrap_or(&valid.encryption_password);
    let want_encrypted = !effective_enc_pwd.is_empty();
    let target_file = if want_encrypted {
        SYNC_ENC_FILE
    } else {
        SYNC_PLAIN_FILE
    };

    let baseline = load_baseline(data_dir, &fingerprint);

    for attempt in 0..2u8 {
        // 1. Fetch remote with strict encryption anti-fork rules (§11.2)
        let (remote_doc, remote_etag, migrated_from_plain): (
            Option<SyncStateDocument>,
            Option<String>,
            bool,
        ) = if want_encrypted {
            match get_sync_file(&valid, proxy_url.as_deref(), SYNC_ENC_FILE).await? {
                Some((raw, etag)) => {
                    let plain = decrypt_backup_payload(&raw, effective_enc_pwd)?;
                    (Some(parse_sync_document(&plain)?), etag, false)
                }
                None => {
                    match get_sync_file(&valid, proxy_url.as_deref(), SYNC_PLAIN_FILE).await? {
                        Some((raw, _)) => {
                            let plain = if is_encrypted_envelope(&raw) {
                                decrypt_backup_payload(&raw, effective_enc_pwd)?
                            } else {
                                raw
                            };
                            (Some(parse_sync_document(&plain)?), None, true)
                        }
                        None => (None, None, false),
                    }
                }
            }
        } else {
            // Probe encrypted file first so we NEVER fork plaintext over an encrypted sync state
            if get_sync_file(&valid, proxy_url.as_deref(), SYNC_ENC_FILE)
                .await?
                .is_some()
            {
                return Err(format!(
                    "{ERR_PASSWORD_REQUIRED_PREFIX} 云端已存在加密同步文件 ({SYNC_ENC_FILE})，请输入加密密码"
                ));
            }
            match get_sync_file(&valid, proxy_url.as_deref(), SYNC_PLAIN_FILE).await? {
                Some((raw, etag)) => {
                    if is_encrypted_envelope(&raw) {
                        return Err(format!(
                            "{ERR_PASSWORD_REQUIRED_PREFIX} 云端同步文件已加密，请输入加密密码"
                        ));
                    }
                    (Some(parse_sync_document(&raw)?), etag, false)
                }
                None => (None, None, false),
            }
        };

        // 2. Three-way diff + LWW merge + tombstone GC
        let now_dt = Utc::now();
        let synced_at = format_sync_ts(now_dt);
        let (merged_doc, baseline_doc, changed_vs_remote, pushed_changes, tombstones_pruned) =
            build_and_merge_sync_state(
                settings,
                &valid.sync_scope,
                baseline.as_ref(),
                remote_doc.as_ref(),
                now_dt,
                &device_id,
            );

        // 3. Conditional PUT only if remote differs or migrating plaintext -> encrypted
        let need_put = remote_doc.is_none() || changed_vs_remote || migrated_from_plain;
        let mut final_etag = remote_etag.clone();
        let mut uploaded = false;

        if need_put {
            ensure_remote_dir(&valid, proxy_url.as_deref()).await?;
            let plain_json = serde_json::to_string_pretty(&merged_doc)
                .map_err(|e| format!("序列化同步状态失败: {e}"))?;
            let body_str = if want_encrypted {
                encrypt_backup_payload(
                    &plain_json,
                    effective_enc_pwd,
                    BACKUP_SOURCE_APP,
                    &synced_at,
                    DEFAULT_KDF_ITERATIONS,
                )?
            } else {
                plain_json
            };
            let body_bytes = body_str.into_bytes();

            let if_match_opt = if remote_doc.is_some() && !migrated_from_plain {
                remote_etag.as_deref()
            } else {
                None
            };

            match put_sync_file(
                &valid,
                proxy_url.as_deref(),
                target_file,
                body_bytes.clone(),
                if_match_opt,
            )
            .await?
            {
                PutSyncOutcome::Ok { etag } => {
                    uploaded = true;
                    final_etag = etag;
                }
                PutSyncOutcome::PreconditionUnsupported => {
                    // Retry once unconditionally if server returns 501 for If-Match
                    match put_sync_file(
                        &valid,
                        proxy_url.as_deref(),
                        target_file,
                        body_bytes,
                        None,
                    )
                    .await?
                    {
                        PutSyncOutcome::Ok { etag } => {
                            uploaded = true;
                            final_etag = etag;
                        }
                        PutSyncOutcome::PreconditionFailed
                        | PutSyncOutcome::PreconditionUnsupported => {
                            return Err("WebDAV 同步上传被服务器拒绝（条件头不支持）".into());
                        }
                    }
                }
                PutSyncOutcome::PreconditionFailed => {
                    if attempt == 0 {
                        tracing::info!("WebDAV sync HTTP 412 conflict; re-fetching and retrying once");
                        continue;
                    }
                    return Err("WebDAV 同步冲突 (HTTP 412)：远端持续变更，请稍后重试".into());
                }
            }

            // ONLY after encrypted PUT succeeds, remove legacy plaintext sync file
            if migrated_from_plain && uploaded {
                try_delete_plain_after_migration(&valid, proxy_url.as_deref()).await;
            }
        }

        // 4. Apply merged state to a clone of local AppSettings
        let mut next_settings = settings.clone();
        let (applied_local, pulled_changes) =
            apply_merged_to_settings(&mut next_settings, &valid.sync_scope, &merged_doc);

        // 5. Commit local baseline (keeping unchecked sections untouched vs prior baseline)
        save_baseline(data_dir, &fingerprint, &baseline_doc)?;

        let result = WebDavSyncResult {
            ok: true,
            revision: merged_doc.revision,
            encrypted: want_encrypted,
            uploaded,
            applied_local,
            pulled_changes,
            pushed_changes,
            tombstones_pruned,
            synced_at,
            remote_file_name: target_file.to_string(),
            needs_password: false,
            error: None,
        };

        return Ok(SyncExecutionOutcome {
            result,
            device_id,
            etag: final_etag,
            updated_settings: if applied_local {
                Some(next_settings)
            } else {
                None
            },
        });
    }

    Err("WebDAV 同步冲突 (HTTP 412)：重试次数已用尽".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::models::CaptureMode;
    use base64::engine::general_purpose::STANDARD as BASE64_STD;
    use base64::Engine as _;
    use http_body_util::{BodyExt, Full};
    use hyper::body::{Bytes, Incoming};
    use hyper::server::conn::http1;
    use hyper::service::service_fn;
    use hyper::{Request, Response, StatusCode};
    use hyper_util::rt::TokioIo;
    use std::sync::{Arc, Mutex};
    use tokio::net::TcpListener;
    use uuid::Uuid;

    #[derive(Default)]
    struct MockSyncServerState {
        files: BTreeMap<String, (Vec<u8>, String)>, // path -> (bytes, etag)
        dirs: HashSet<String>,
        etag_seq: u64,
        put_count: usize,
        delete_paths: Vec<String>,
        force_412_once: Option<(String, Vec<u8>)>, // simulate concurrent writer before next PUT
        return_501_on_if_match: bool,
    }

    impl MockSyncServerState {
        fn next_etag(&mut self) -> String {
            self.etag_seq += 1;
            format!("\"etag-{}\"", self.etag_seq)
        }
    }

    async fn spawn_mock_sync_server(
        state: Arc<Mutex<MockSyncServerState>>,
    ) -> (String, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let st = state.clone();
                tokio::spawn(async move {
                    let io = TokioIo::new(stream);
                    let svc = service_fn(move |req: Request<Incoming>| {
                        let st = st.clone();
                        async move {
                            let method = req.method().clone();
                            let path = req.uri().path().to_string();
                            let if_match = req
                                .headers()
                                .get("if-match")
                                .and_then(|v| v.to_str().ok())
                                .map(String::from);
                            let body = req
                                .into_body()
                                .collect()
                                .await
                                .map(|c| c.to_bytes().to_vec())
                                .unwrap_or_default();

                            let mut g = st.lock().unwrap();
                            match method.as_str() {
                                "MKCOL" => {
                                    g.dirs.insert(path.trim_end_matches('/').to_string());
                                    Ok::<_, hyper::Error>(
                                        Response::builder()
                                            .status(StatusCode::CREATED)
                                            .body(Full::new(Bytes::new()))
                                            .unwrap(),
                                    )
                                }
                                "GET" => {
                                    if let Some((data, etag)) = g.files.get(&path).cloned() {
                                        Ok(Response::builder()
                                            .status(StatusCode::OK)
                                            .header("ETag", etag)
                                            .body(Full::new(Bytes::from(data)))
                                            .unwrap())
                                    } else {
                                        Ok(Response::builder()
                                            .status(StatusCode::NOT_FOUND)
                                            .body(Full::new(Bytes::new()))
                                            .unwrap())
                                    }
                                }
                                "PUT" => {
                                    if g.return_501_on_if_match && if_match.is_some() {
                                        return Ok(Response::builder()
                                            .status(StatusCode::NOT_IMPLEMENTED)
                                            .body(Full::new(Bytes::new()))
                                            .unwrap());
                                    }
                                    if let Some((race_path, race_bytes)) = g.force_412_once.take() {
                                        let new_etag = g.next_etag();
                                        g.files.insert(race_path, (race_bytes, new_etag));
                                        return Ok(Response::builder()
                                            .status(StatusCode::PRECONDITION_FAILED)
                                            .body(Full::new(Bytes::new()))
                                            .unwrap());
                                    }
                                    if let Some(ref want_etag) = if_match {
                                        let cur_etag = g.files.get(&path).map(|(_, e)| e.as_str());
                                        if cur_etag != Some(want_etag.as_str()) {
                                            return Ok(Response::builder()
                                                .status(StatusCode::PRECONDITION_FAILED)
                                                .body(Full::new(Bytes::new()))
                                                .unwrap());
                                        }
                                    }
                                    g.put_count += 1;
                                    let new_etag = g.next_etag();
                                    g.files.insert(path, (body, new_etag.clone()));
                                    Ok(Response::builder()
                                        .status(StatusCode::CREATED)
                                        .header("ETag", new_etag)
                                        .body(Full::new(Bytes::new()))
                                        .unwrap())
                                }
                                "DELETE" => {
                                    g.delete_paths.push(path.clone());
                                    if g.files.remove(&path).is_some() {
                                        Ok(Response::builder()
                                            .status(StatusCode::NO_CONTENT)
                                            .body(Full::new(Bytes::new()))
                                            .unwrap())
                                    } else {
                                        Ok(Response::builder()
                                            .status(StatusCode::NOT_FOUND)
                                            .body(Full::new(Bytes::new()))
                                            .unwrap())
                                    }
                                }
                                _ => Ok(Response::builder()
                                    .status(StatusCode::METHOD_NOT_ALLOWED)
                                    .body(Full::new(Bytes::new()))
                                    .unwrap()),
                            }
                        }
                    });
                    let _ = http1::Builder::new().serve_connection(io, svc).await;
                });
            }
        });
        (format!("http://127.0.0.1:{}", addr.port()), handle)
    }

    #[test]
    fn first_sync_anti_resurrection_preserves_remote_tombstones_and_adds_unique_local_rule() {
        let now = DateTime::parse_from_rfc3339("2026-12-31T16:00:00.000Z")
            .unwrap()
            .with_timezone(&Utc);
        let mut settings = AppSettings::default();
        settings.ad_blocker.allowlist = vec!["deleted-on-cloud.example".into(), "new-local.example".into()];
        settings.stealth.enabled = true; // default true

        // Remote has tombstone for deleted-on-cloud.example and stealth.enabled = false
        let mut remote = SyncStateDocument::empty("android-11223344", "2026-12-30T10:00:00.000Z");
        remote.revision = 5;
        remote.sections.allowlist.items.insert(
            "deleted-on-cloud.example".into(),
            SyncItem {
                value: "deleted-on-cloud.example".into(),
                updated_at: "2026-12-30T10:00:00.000Z".into(),
                updated_by: "android-11223344".into(),
                deleted: true,
            },
        );
        remote.sections.stealth.enabled = Some(SyncScalar {
            value: false,
            updated_at: "2026-12-30T10:00:00.000Z".into(),
            updated_by: "android-11223344".into(),
        });

        let scope = WebDavSyncScope::default();
        let (merged, _, changed, _, _) =
            build_and_merge_sync_state(&settings, &scope, None, Some(&remote), now, "desktop-aabbccdd");

        assert!(changed);
        // Remote tombstone MUST win over new device default list (anti-resurrection!)
        assert!(merged.sections.allowlist.items["deleted-on-cloud.example"].deleted);
        // Unique local item MUST join the cloud union
        assert!(!merged.sections.allowlist.items["new-local.example"].deleted);
        // Cloud scalar MUST win over new device default scalar
        assert_eq!(merged.sections.stealth.enabled.as_ref().unwrap().value, false);

        let (applied, _) = apply_merged_to_settings(&mut settings, &scope, &merged);
        assert!(applied);
        assert!(!settings.ad_blocker.allowlist.iter().any(|d| d == "deleted-on-cloud.example"));
        assert!(settings.ad_blocker.allowlist.iter().any(|d| d == "new-local.example"));
        assert!(!settings.stealth.enabled);
    }

    #[test]
    fn incremental_add_modify_tombstone_readd_gc_and_tie_breaker() {
        let t1 = DateTime::parse_from_rfc3339("2026-12-01T10:00:00.000Z").unwrap().with_timezone(&Utc);
        let t2 = DateTime::parse_from_rfc3339("2026-12-31T10:00:00.000Z").unwrap().with_timezone(&Utc);
        let t_old = DateTime::parse_from_rfc3339("2026-09-01T10:00:00.000Z").unwrap().with_timezone(&Utc);
        let scope = WebDavSyncScope::default();

        // 1. Seed baseline with 1 live rule, 1 rule that will be deleted, 1 expired tombstone (121d old)
        let mut settings = AppSettings::default();
        settings.ad_blocker.user_rules = vec![
            UserRuleEntry { id: "r1".into(), rule: "||keep.example^".into(), enabled: true, comment: None },
            UserRuleEntry { id: "r2".into(), rule: "||drop.example^".into(), enabled: true, comment: None },
        ];
        let (init_doc, init_base, _, _, _) =
            build_and_merge_sync_state(&settings, &scope, None, None, t1, "desktop-00000001");
        let mut remote = init_doc;
        remote.sections.user_rules.items.insert(
            "||expired.example^".into(),
            SyncItem {
                value: UserRuleEntry { id: "rx".into(), rule: "||expired.example^".into(), enabled: true, comment: None }
                    .pipe_to_sync_user_rule(),
                updated_at: format_sync_ts(t_old),
                updated_by: "home-00000002".into(),
                deleted: true,
            },
        );

        // Modify r1 comment, delete r2, add r3
        settings.ad_blocker.user_rules = vec![
            UserRuleEntry { id: "r1".into(), rule: "||keep.example^".into(), enabled: false, comment: Some("edited".into()) },
            UserRuleEntry { id: "r3".into(), rule: "||added.example^".into(), enabled: true, comment: None },
        ];
        let (merged, base2, _, _, pruned) =
            build_and_merge_sync_state(&settings, &scope, Some(&init_base), Some(&remote), t2, "desktop-00000001");

        assert_eq!(pruned, 1);
        assert!(!merged.sections.user_rules.items.contains_key("||expired.example^"));
        assert!(!merged.sections.user_rules.items["||keep.example^"].value.enabled);
        assert_eq!(merged.sections.user_rules.items["||keep.example^"].value.comment.as_deref(), Some("edited"));
        assert!(merged.sections.user_rules.items["||drop.example^"].deleted);
        assert!(!merged.sections.user_rules.items["||added.example^"].deleted);

        // Re-add dropped rule later
        let t3 = DateTime::parse_from_rfc3339("2026-12-31T12:00:00.000Z").unwrap().with_timezone(&Utc);
        settings.ad_blocker.user_rules.push(UserRuleEntry {
            id: "r2-new".into(),
            rule: "||drop.example^".into(),
            enabled: true,
            comment: None,
        });
        let (merged_readd, _, _, _, _) =
            build_and_merge_sync_state(&settings, &scope, Some(&base2), Some(&merged), t3, "desktop-00000001");
        assert!(!merged_readd.sections.user_rules.items["||drop.example^"].deleted);

        // Exact timestamp + deviceId tie-breaker: deleted == true wins
        let live = SyncItem {
            value: "a.com".to_string(),
            updated_at: "2026-12-31T12:00:00.000Z".into(),
            updated_by: "dev-1".into(),
            deleted: false,
        };
        let tomb = SyncItem {
            deleted: true,
            ..live.clone()
        };
        assert!(pick_winning_item(&live, &tomb).deleted);
        assert!(pick_winning_item(&tomb, &live).deleted);
    }

    trait IntoSyncRule {
        fn pipe_to_sync_user_rule(self) -> SyncUserRuleValue;
    }
    impl IntoSyncRule for UserRuleEntry {
        fn pipe_to_sync_user_rule(self) -> SyncUserRuleValue {
            SyncUserRuleValue {
                id: self.id,
                rule: self.rule,
                enabled: self.enabled,
                comment: self.comment,
            }
        }
    }

    #[test]
    fn preserves_unchecked_sections_doq_upstreams_and_builtin_filters() {
        let now = DateTime::parse_from_rfc3339("2026-12-31T16:00:00.000Z")
            .unwrap()
            .with_timezone(&Utc);
        let mut settings = AppSettings::default();
        let mut remote = SyncStateDocument::empty("android-99887766", "2026-12-31T10:00:00.000Z");

        // Tombstone built-in subscription & built-in DNS filter on remote
        remote.sections.subscriptions.items.insert(
            "builtin://starter_filters.txt".into(),
            SyncItem {
                value: SyncSubscriptionValue {
                    id: "builtin-starter".into(),
                    name: "AdGod Built-in".into(),
                    url: "builtin://starter_filters.txt".into(),
                    category: "ads".into(),
                    enabled: true,
                },
                updated_at: "2026-12-31T12:00:00.000Z".into(),
                updated_by: "android-99887766".into(),
                deleted: true,
            },
        );
        remote.sections.dns_filters.items.insert(
            "builtin://starter_dns_filters.txt".into(),
            SyncItem {
                value: SyncDnsFilterValue {
                    id: "builtin-dns".into(),
                    name: "AdGod Built-in DNS".into(),
                    url: "builtin://starter_dns_filters.txt".into(),
                    enabled: true,
                },
                updated_at: "2026-12-31T12:00:00.000Z".into(),
                updated_by: "android-99887766".into(),
                deleted: true,
            },
        );
        // Remote DoQ upstream (unsupported on Desktop)
        remote.sections.dns_upstreams.items.insert(
            "doq|quic://192.168.1.7:853".into(),
            SyncItem {
                value: SyncDnsUpstreamValue {
                    id: "home-doq".into(),
                    name: "Home DoQ".into(),
                    protocol: "doq".into(),
                    endpoint: "quic://192.168.1.7:853".into(),
                    bootstrap_ip: Some("192.168.1.7".into()),
                    allow_insecure_tls: true,
                },
                updated_at: "2026-12-31T12:00:00.000Z".into(),
                updated_by: "android-99887766".into(),
                deleted: false,
            },
        );
        // Remote allowlist entry while scope.allowlist == false
        remote.sections.allowlist.items.insert(
            "remote-only.example".into(),
            SyncItem {
                value: "remote-only.example".into(),
                updated_at: "2026-12-31T12:00:00.000Z".into(),
                updated_by: "android-99887766".into(),
                deleted: false,
            },
        );

        let scope = WebDavSyncScope {
            subscriptions: true,
            user_rules: false,
            allowlist: false, // unchecked! must pass through untouched
            dns_filters: true,
            dns_user_rules: false,
            dns_upstreams: true, // enabled to prove `doq` is preserved!
            stealth: false,
        };

        let (merged, baseline, _, _, _) =
            build_and_merge_sync_state(&settings, &scope, None, Some(&remote), now, "desktop-12345678");

        // Unchecked allowlist passed through verbatim
        assert!(merged.sections.allowlist.items.contains_key("remote-only.example"));
        // Unchecked allowlist NOT written to baseline (avoids mass-delete if enabled later)
        assert!(!baseline.sections.allowlist.items.contains_key("remote-only.example"));
        // DoQ preserved in merged cloud & baseline
        assert!(merged.sections.dns_upstreams.items.contains_key("doq|quic://192.168.1.7:853"));
        assert!(baseline.sections.dns_upstreams.items.contains_key("doq|quic://192.168.1.7:853"));

        apply_merged_to_settings(&mut settings, &scope, &merged);
        // Built-in subscription & DNS filter disabled (NOT deleted!)
        let builtin_sub = settings.ad_blocker.subscriptions.iter().find(|s| s.builtin).unwrap();
        assert!(!builtin_sub.enabled);
        let builtin_dns = settings.dns.dns_filters.iter().find(|f| f.builtin).unwrap();
        assert!(!builtin_dns.enabled);
        // Unchecked allowlist untouched locally
        assert!(!settings.ad_blocker.allowlist.iter().any(|d| d == "remote-only.example"));
        // DoQ NOT added to Desktop dns.servers
        assert!(!settings.dns.servers.iter().any(|s| s.id == "home-doq"));

        // Second incremental sync MUST NOT tombstone `doq`!
        let t2 = DateTime::parse_from_rfc3339("2026-12-31T17:00:00.000Z")
            .unwrap()
            .with_timezone(&Utc);
        let (merged2, _, changed2, _, _) =
            build_and_merge_sync_state(&settings, &scope, Some(&baseline), Some(&merged), t2, "desktop-12345678");
        assert!(!changed2);
        assert!(!merged2.sections.dns_upstreams.items["doq|quic://192.168.1.7:853"].deleted);
    }

    #[tokio::test]
    async fn mock_webdav_sync_anti_fork_skip_put_412_retry_501_fallback_and_isolation() {
        let tmp = std::env::temp_dir().join(format!("adgod_sync_test_{}", Uuid::new_v4()));
        fs::create_dir_all(&tmp).unwrap();

        let mock_state = Arc::new(Mutex::new(MockSyncServerState::default()));
        let (base_url, handle) = spawn_mock_sync_server(mock_state.clone()).await;

        let mut settings = AppSettings::default();
        settings.network.proxy_port = 19111;
        settings.network.capture_mode = CaptureMode::WinDivert;
        settings.outbound_proxy.manual_proxy = "http://127.0.0.1:7890".into();
        settings.ad_blocker.allowlist.push("local.example".into());
        settings.webdav = WebDavSettings {
            enabled: true,
            server_url: base_url.clone(),
            remote_dir: "/AdGod".into(),
            encryption_password: String::new(),
            sync_enabled: true,
            ..Default::default()
        };

        // 1. Initial plaintext sync uploads revision 1
        let dav_plain = settings.webdav.clone();
        let out1 = run_sync(&tmp, &settings, &dav_plain, None).await.unwrap();
        assert!(out1.result.ok);
        assert!(out1.result.uploaded);
        assert_eq!(out1.result.revision, 1);
        assert_eq!(out1.result.remote_file_name, SYNC_PLAIN_FILE);
        assert_eq!(mock_state.lock().unwrap().put_count, 1);

        // Ensure remote plaintext sync file never contains webdav credentials or syncDeviceId
        {
            let g = mock_state.lock().unwrap();
            let raw = String::from_utf8(g.files["/AdGod/adgod-sync-state.json"].0.clone()).unwrap();
            assert!(!raw.contains("syncDeviceId"));
            assert!(!raw.contains("\"webdav\""));
            assert!(!raw.contains("19111"));
        }

        // 2. Repeating sync with NO changes skips PUT!
        let out2 = run_sync(&tmp, &settings, &dav_plain, None).await.unwrap();
        assert!(out2.result.ok);
        assert!(!out2.result.uploaded);
        assert_eq!(out2.result.revision, 1);
        assert_eq!(mock_state.lock().unwrap().put_count, 1);

        // 3. Simulate HTTP 412 race from another client -> auto re-GET, re-merge, retry PUT!
        settings.ad_blocker.allowlist.push("desktop-new.example".into());
        let mut race_doc = parse_sync_document(
            &String::from_utf8(
                mock_state.lock().unwrap().files["/AdGod/adgod-sync-state.json"]
                    .0
                    .clone(),
            )
            .unwrap(),
        )
        .unwrap();
        race_doc.revision = 2;
        race_doc.sections.allowlist.items.insert(
            "android-race.example".into(),
            SyncItem {
                value: "android-race.example".into(),
                updated_at: "2099-01-01T00:00:00.000Z".into(),
                updated_by: "android-race".into(),
                deleted: false,
            },
        );
        mock_state.lock().unwrap().force_412_once = Some((
            "/AdGod/adgod-sync-state.json".into(),
            serde_json::to_vec(&race_doc).unwrap(),
        ));

        let out3 = run_sync(&tmp, &settings, &dav_plain, None).await.unwrap();
        assert!(out3.result.ok);
        assert!(out3.result.uploaded);
        assert_eq!(out3.result.revision, 3);
        let next_s = out3.updated_settings.unwrap();
        assert!(next_s.ad_blocker.allowlist.iter().any(|d| d == "desktop-new.example"));
        assert!(next_s.ad_blocker.allowlist.iter().any(|d| d == "android-race.example"));
        // Hard isolation check
        assert_eq!(next_s.network.proxy_port, 19111);
        assert_eq!(next_s.network.capture_mode, CaptureMode::WinDivert);
        assert_eq!(next_s.outbound_proxy.manual_proxy, "http://127.0.0.1:7890");
        settings = next_s;

        // 4. Server returning 501 for If-Match gracefully falls back to unconditional PUT
        mock_state.lock().unwrap().return_501_on_if_match = true;
        settings.ad_blocker.allowlist.push("fallback-501.example".into());
        let out4 = run_sync(&tmp, &settings, &dav_plain, None).await.unwrap();
        assert!(out4.result.uploaded);
        mock_state.lock().unwrap().return_501_on_if_match = false;

        // 5. Migrate plaintext -> encrypted: PUTs enc file THEN deletes legacy plaintext
        let mut dav_enc = settings.webdav.clone();
        dav_enc.encryption_password = "sync-secret-password".into();
        let out5 = run_sync(&tmp, &settings, &dav_enc, None).await.unwrap();
        assert!(out5.result.encrypted);
        assert!(out5.result.uploaded);
        assert_eq!(out5.result.remote_file_name, SYNC_ENC_FILE);
        {
            let g = mock_state.lock().unwrap();
            assert!(g.files.contains_key("/AdGod/adgod-sync-state.adgod.enc.json"));
            assert!(g.delete_paths.contains(&"/AdGod/adgod-sync-state.json".to_string()));
            assert!(!g.files.contains_key("/AdGod/adgod-sync-state.json"));
            // Sanity check AES-256-GCM envelope structure
            let raw_enc = String::from_utf8(
                g.files["/AdGod/adgod-sync-state.adgod.enc.json"].0.clone(),
            )
            .unwrap();
            assert!(is_encrypted_envelope(&raw_enc));
            let val: serde_json::Value = serde_json::from_str(&raw_enc).unwrap();
            assert_eq!(BASE64_STD.decode(val["salt"].as_str().unwrap()).unwrap().len(), 16);
            assert_eq!(BASE64_STD.decode(val["nonce"].as_str().unwrap()).unwrap().len(), 12);
        }

        // 6. Encryption anti-fork: client WITHOUT password must fail with ENCRYPTED_PASSWORD_REQUIRED:
        let err = run_sync(&tmp, &settings, &dav_plain, None)
            .await
            .err()
            .unwrap();
        assert!(err.starts_with(ERR_PASSWORD_REQUIRED_PREFIX));
        assert!(!mock_state
            .lock()
            .unwrap()
            .files
            .contains_key("/AdGod/adgod-sync-state.json"));

        // 7. Resetting baseline + passing one-time password succeeds cleanly
        delete_baseline(&tmp).unwrap();
        let out6 = run_sync(&tmp, &settings, &dav_plain, Some("sync-secret-password"))
            .await
            .unwrap();
        assert!(out6.result.ok);
        assert!(out6.result.encrypted);

        handle.abort();
        let _ = fs::remove_dir_all(&tmp);
    }
}
