use crate::config::models::{FilterListEntry, HomeConfig, WebDavConfig, WebDavSyncScope};
use crate::config::portable::{
    PortableDnsFilter, PortableSubscription, PortableUpstream, PortableUserRule,
};
use crate::storage::filter_store::normalize_allowlist_domain;
use crate::storage::webdav::{
    build_http_client, decrypt_backup_envelope, ensure_remote_dir, is_encrypted_payload,
    join_named_file_url, map_http_status_err, normalize_remote_dir, sanitize_reqwest_err,
    validate_server_url, with_auth, EncryptedBackupEnvelope, WebDavError, MAX_BACKUP_BYTES,
    SOURCE_APP,
};
use crate::web::AppState;
use chrono::{DateTime, Duration as ChronoDuration, SecondsFormat, Utc};
use reqwest::{header, Client, StatusCode};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use url::Url;
use uuid::Uuid;

pub const SYNC_FILE_PLAIN: &str = "adgod-sync-state.json";
pub const SYNC_FILE_ENC: &str = "adgod-sync-state.adgod.enc.json";
pub const SYNC_FORMAT: &str = "adgod-sync-state";
pub const SYNC_VERSION: u32 = 1;
pub const DEFAULT_TOMBSTONE_RETENTION_DAYS: u32 = 90;
pub const EPOCH_SENTINEL: &str = "1970-01-01T00:00:01.000Z";
pub const BASELINE_FILE_NAME: &str = "webdav_sync_baseline.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncItem<T> {
    pub value: T,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub updated_by: String,
    #[serde(default)]
    pub deleted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncScalar<T> {
    pub value: T,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub updated_by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct SyncListSection<T> {
    pub items: BTreeMap<String, SyncItem<T>>,
}

impl<T> Default for SyncListSection<T> {
    fn default() -> Self {
        Self {
            items: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct SyncAllowlistSection {
    pub items: BTreeMap<String, SyncItem<String>>,
    pub inverted: Option<SyncScalar<bool>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct SyncStealthSection {
    pub enabled: Option<SyncScalar<bool>>,
    pub block_trackers: Option<SyncScalar<bool>>,
    pub strip_tracking_params: Option<SyncScalar<bool>>,
    pub send_dnt: Option<SyncScalar<bool>>,
    pub hide_referer: Option<SyncScalar<bool>>,
    pub block_webrtc: Option<SyncScalar<bool>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct SyncSections {
    pub subscriptions: SyncListSection<PortableSubscription>,
    pub user_rules: SyncListSection<PortableUserRule>,
    pub allowlist: SyncAllowlistSection,
    pub dns_filters: SyncListSection<PortableDnsFilter>,
    pub dns_user_rules: SyncListSection<String>,
    pub dns_upstreams: SyncListSection<PortableUpstream>,
    pub stealth: SyncStealthSection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SyncStateDocument {
    pub format: String,
    pub sync_version: u32,
    pub revision: u64,
    pub updated_at: String,
    pub updated_by: String,
    pub source_app: String,
    pub tombstone_retention_days: u32,
    pub sections: SyncSections,
}

impl Default for SyncStateDocument {
    fn default() -> Self {
        Self {
            format: SYNC_FORMAT.to_string(),
            sync_version: SYNC_VERSION,
            revision: 0,
            updated_at: EPOCH_SENTINEL.to_string(),
            updated_by: String::new(),
            source_app: SOURCE_APP.to_string(),
            tombstone_retention_days: DEFAULT_TOMBSTONE_RETENTION_DAYS,
            sections: SyncSections::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncBaselineFile {
    pub remote_fingerprint: String,
    #[serde(default)]
    pub synced_scope: Option<WebDavSyncScope>,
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

impl WebDavSyncResult {
    pub fn err(msg: impl Into<String>, needs_password: bool, remote_file_name: &str) -> Self {
        Self {
            ok: false,
            revision: 0,
            encrypted: remote_file_name.ends_with(".adgod.enc.json"),
            uploaded: false,
            applied_local: false,
            pulled_changes: 0,
            pushed_changes: 0,
            tombstones_pruned: 0,
            synced_at: now_sync_ts(),
            remote_file_name: remote_file_name.to_string(),
            needs_password,
            error: Some(msg.into()),
        }
    }
}

pub fn now_sync_ts() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub fn ensure_device_id(existing: &str) -> (String, bool) {
    let trimmed = existing.trim();
    if !trimmed.is_empty() {
        return (trimmed.to_string(), false);
    }
    let mut bytes = [0u8; 4];
    let rng = SystemRandom::new();
    let _ = rng.fill(&mut bytes);
    let id = format!(
        "{SOURCE_APP}-{:02x}{:02x}{:02x}{:02x}",
        bytes[0], bytes[1], bytes[2], bytes[3]
    );
    (id, true)
}

pub fn compute_remote_fingerprint(server_url: &str, remote_dir: &str) -> Result<String, String> {
    let url = validate_server_url(server_url)?;
    let norm_url = url.as_str().trim_end_matches('/').to_string();
    let norm_dir = normalize_remote_dir(remote_dir)?;
    Ok(format!("{norm_url}|{norm_dir}"))
}

pub fn baseline_path(work_dir: &Path) -> PathBuf {
    work_dir.join(BASELINE_FILE_NAME)
}

pub fn load_baseline(work_dir: &Path, expected_fingerprint: &str) -> Option<SyncBaselineFile> {
    let path = baseline_path(work_dir);
    let raw = fs::read_to_string(path).ok()?;
    let parsed: SyncBaselineFile = serde_json::from_str(&raw).ok()?;
    if parsed.remote_fingerprint != expected_fingerprint {
        return None;
    }
    if parsed.state.sync_version != SYNC_VERSION {
        return None;
    }
    Some(parsed)
}

pub fn save_baseline(
    work_dir: &Path,
    remote_fingerprint: &str,
    state: &SyncStateDocument,
    scope: &WebDavSyncScope,
) -> Result<(), String> {
    let _ = fs::create_dir_all(work_dir);
    let path = baseline_path(work_dir);
    let tmp = work_dir.join(format!("{BASELINE_FILE_NAME}.tmp"));
    let mut sanitized_state = state.clone();
    // Never store unsynced passthrough sections in local baseline to avoid false tombstones when later enabled
    if !scope.dns_filters {
        sanitized_state.sections.dns_filters.items.clear();
    }
    if !scope.dns_user_rules {
        sanitized_state.sections.dns_user_rules.items.clear();
    }
    if !scope.dns_upstreams {
        sanitized_state.sections.dns_upstreams.items.clear();
    }
    let payload = SyncBaselineFile {
        remote_fingerprint: remote_fingerprint.to_string(),
        synced_scope: Some(scope.clone()),
        state: sanitized_state,
    };
    let json = serde_json::to_vec_pretty(&payload)
        .map_err(|e| format!("Failed to serialize sync baseline: {e}"))?;
    fs::write(&tmp, &json).map_err(|e| format!("Failed to write sync baseline tmp: {e}"))?;
    if let Err(e) = fs::rename(&tmp, &path) {
        let _ = fs::remove_file(&path);
        fs::rename(&tmp, &path)
            .map_err(|_| format!("Failed to replace sync baseline (initial error: {e})"))?;
    }
    Ok(())
}

pub fn delete_baseline_file(work_dir: &Path) {
    let _ = fs::remove_file(baseline_path(work_dir));
}

// ── Canonical Keys (PROTOCOL.md §11.3) ──────────────────────────────────────

pub fn dns_filter_key(url: &str, id: &str) -> String {
    let u = url.trim().to_ascii_lowercase();
    if !u.is_empty() {
        u
    } else {
        format!("id:{}", id.trim().to_ascii_lowercase())
    }
}

pub fn dns_user_rule_key(rule: &str) -> String {
    rule.trim().to_string()
}

pub fn classify_upstream_protocol(line: &str) -> String {
    let trimmed = line.trim();
    let lower = trimmed.to_ascii_lowercase();
    let raw = if lower.starts_with("[/") {
        trimmed
            .find(']')
            .map(|idx| trimmed[idx + 1..].trim())
            .unwrap_or(trimmed)
    } else {
        trimmed
    };
    let raw_lower = raw.to_ascii_lowercase();
    if raw_lower.starts_with("https://") {
        "doh".to_string()
    } else if raw_lower.starts_with("tls://") {
        "dot".to_string()
    } else if raw_lower.starts_with("quic://") {
        "doq".to_string()
    } else if raw_lower.starts_with("tcp://") {
        "tcp".to_string()
    } else {
        "udp".to_string()
    }
}

pub fn dns_upstream_key(protocol: &str, endpoint: &str) -> String {
    format!("{}|{}", protocol.trim().to_ascii_lowercase(), endpoint.trim())
}

fn short_hash_hex(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:08x}")[..8].to_string()
}

// ── Merge Engine (Pure, Unit-Testable) ──────────────────────────────────────

pub struct MergeOutcome {
    pub merged: SyncStateDocument,
    pub need_upload: bool,
    pub pushed_changes: usize,
    pub pulled_changes: usize,
    pub tombstones_pruned: usize,
    pub applied_local: bool,
}

fn item_wins_over<T>(a: &SyncItem<T>, b: &SyncItem<T>) -> bool {
    match a.updated_at.cmp(&b.updated_at) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => match a.updated_by.cmp(&b.updated_by) {
            std::cmp::Ordering::Greater => true,
            std::cmp::Ordering::Less => false,
            std::cmp::Ordering::Equal => a.deleted && !b.deleted,
        },
    }
}

fn merge_list_section<T: Clone>(
    local: &SyncListSection<T>,
    remote: &SyncListSection<T>,
) -> SyncListSection<T> {
    let mut out = BTreeMap::new();
    for (k, lv) in &local.items {
        if let Some(rv) = remote.items.get(k) {
            if item_wins_over(lv, rv) {
                out.insert(k.clone(), lv.clone());
            } else {
                out.insert(k.clone(), rv.clone());
            }
        } else {
            out.insert(k.clone(), lv.clone());
        }
    }
    for (k, rv) in &remote.items {
        if !out.contains_key(k) {
            out.insert(k.clone(), rv.clone());
        }
    }
    SyncListSection { items: out }
}

fn prune_expired_tombstones<T>(
    section: &mut SyncListSection<T>,
    now: DateTime<Utc>,
    retention_days: u32,
) -> usize {
    let cutoff = now - ChronoDuration::days(retention_days as i64);
    let before = section.items.len();
    section.items.retain(|_, item| {
        if !item.deleted {
            return true;
        }
        let Ok(ts) = DateTime::parse_from_rfc3339(&item.updated_at) else {
            return true;
        };
        ts.with_timezone(&Utc) > cutoff
    });
    before.saturating_sub(section.items.len())
}

fn filter_values_equal(a: &PortableDnsFilter, b: &PortableDnsFilter) -> bool {
    a.id.trim() == b.id.trim()
        && a.name.trim() == b.name.trim()
        && a.url.trim() == b.url.trim()
        && a.enabled == b.enabled
}

fn is_builtin_filter_entry(f: &FilterListEntry) -> bool {
    f.builtin || f.url.trim().to_ascii_lowercase().starts_with("builtin://")
}

fn build_local_dns_filters(
    local_filters: &[FilterListEntry],
    baseline: Option<&SyncListSection<PortableDnsFilter>>,
    remote: Option<&SyncListSection<PortableDnsFilter>>,
    now: &str,
    device_id: &str,
) -> SyncListSection<PortableDnsFilter> {
    let mut items = BTreeMap::new();
    let mut seen_keys = HashSet::new();

    for f in local_filters {
        let key = dns_filter_key(&f.url, &f.id);
        if key.is_empty() || !seen_keys.insert(key.clone()) {
            continue;
        }
        let current_val = PortableDnsFilter {
            id: f.id.trim().to_string(),
            name: f.name.trim().to_string(),
            url: f.url.trim().to_string(),
            enabled: f.enabled,
        };
        if let Some(b_item) = baseline.and_then(|b| b.items.get(&key)) {
            if !b_item.deleted {
                if filter_values_equal(&current_val, &b_item.value) {
                    items.insert(key, b_item.clone());
                } else {
                    items.insert(
                        key,
                        SyncItem {
                            value: current_val,
                            updated_at: now.to_string(),
                            updated_by: device_id.to_string(),
                            deleted: false,
                        },
                    );
                }
            } else if is_builtin_filter_entry(f) && !f.enabled {
                // Keep remote tombstone for degraded disabled builtin filter (prevent resurrection)
                items.insert(key, b_item.clone());
            } else {
                // Re-added / re-enabled locally
                items.insert(
                    key,
                    SyncItem {
                        value: current_val,
                        updated_at: now.to_string(),
                        updated_by: device_id.to_string(),
                        deleted: false,
                    },
                );
            }
        } else {
            // First sync (baseline == None) or newly added local entry
            let ts = if baseline.is_none() && remote.map(|r| r.items.contains_key(&key)).unwrap_or(false) {
                EPOCH_SENTINEL.to_string()
            } else {
                now.to_string()
            };
            items.insert(
                key,
                SyncItem {
                    value: current_val,
                    updated_at: ts,
                    updated_by: device_id.to_string(),
                    deleted: false,
                },
            );
        }
    }

    if let Some(b) = baseline {
        for (key, b_item) in &b.items {
            if items.contains_key(key) {
                continue;
            }
            if !b_item.deleted {
                items.insert(
                    key.clone(),
                    SyncItem {
                        value: b_item.value.clone(),
                        updated_at: now.to_string(),
                        updated_by: device_id.to_string(),
                        deleted: true,
                    },
                );
            } else {
                items.insert(key.clone(), b_item.clone());
            }
        }
    }

    SyncListSection { items }
}

fn build_local_dns_user_rules(
    local_rules: &[String],
    baseline: Option<&SyncListSection<String>>,
    remote: Option<&SyncListSection<String>>,
    now: &str,
    device_id: &str,
) -> SyncListSection<String> {
    let mut items = BTreeMap::new();
    let mut seen_keys = HashSet::new();

    for raw in local_rules {
        let key = dns_user_rule_key(raw);
        if key.is_empty() || !seen_keys.insert(key.clone()) {
            continue;
        }
        if let Some(b_item) = baseline.and_then(|b| b.items.get(&key)) {
            if !b_item.deleted && b_item.value.trim() == key {
                items.insert(key, b_item.clone());
            } else {
                items.insert(
                    key.clone(),
                    SyncItem {
                        value: key,
                        updated_at: now.to_string(),
                        updated_by: device_id.to_string(),
                        deleted: false,
                    },
                );
            }
        } else {
            let ts = if baseline.is_none() && remote.map(|r| r.items.contains_key(&key)).unwrap_or(false) {
                EPOCH_SENTINEL.to_string()
            } else {
                now.to_string()
            };
            items.insert(
                key.clone(),
                SyncItem {
                    value: key,
                    updated_at: ts,
                    updated_by: device_id.to_string(),
                    deleted: false,
                },
            );
        }
    }

    if let Some(b) = baseline {
        for (key, b_item) in &b.items {
            if items.contains_key(key) {
                continue;
            }
            if !b_item.deleted {
                items.insert(
                    key.clone(),
                    SyncItem {
                        value: b_item.value.clone(),
                        updated_at: now.to_string(),
                        updated_by: device_id.to_string(),
                        deleted: true,
                    },
                );
            } else {
                items.insert(key.clone(), b_item.clone());
            }
        }
    }

    SyncListSection { items }
}

fn build_local_dns_upstreams(
    local_upstreams: &[String],
    bootstrap_dns: &[String],
    baseline: Option<&SyncListSection<PortableUpstream>>,
    remote: Option<&SyncListSection<PortableUpstream>>,
    now: &str,
    device_id: &str,
) -> SyncListSection<PortableUpstream> {
    let mut items = BTreeMap::new();
    let mut seen_keys = HashSet::new();

    for raw in local_upstreams {
        let ep = raw.trim();
        if ep.is_empty() || ep.starts_with('#') {
            continue;
        }
        let proto = classify_upstream_protocol(ep);
        let key = dns_upstream_key(&proto, ep);
        if !seen_keys.insert(key.clone()) {
            continue;
        }
        if let Some(b_item) = baseline.and_then(|b| b.items.get(&key)) {
            if !b_item.deleted {
                // Home stores only endpoint strings; preserve baseline metadata (name/id/bootstrapIp)
                items.insert(key, b_item.clone());
            } else {
                items.insert(
                    key.clone(),
                    SyncItem {
                        value: PortableUpstream {
                            id: b_item.value.id.clone(),
                            name: b_item.value.name.clone(),
                            protocol: proto,
                            endpoint: ep.to_string(),
                            bootstrap_ip: b_item
                                .value
                                .bootstrap_ip
                                .clone()
                                .or_else(|| bootstrap_dns.first().cloned()),
                        },
                        updated_at: now.to_string(),
                        updated_by: device_id.to_string(),
                        deleted: false,
                    },
                );
            }
        } else {
            let existing_remote = baseline.is_none() && remote.map(|r| r.items.contains_key(&key)).unwrap_or(false);
            let ts = if existing_remote {
                EPOCH_SENTINEL.to_string()
            } else {
                now.to_string()
            };
            let val = if existing_remote {
                remote.and_then(|r| r.items.get(&key)).map(|i| i.value.clone())
            } else {
                None
            }
            .unwrap_or_else(|| PortableUpstream {
                id: format!("home-upstream-{}", short_hash_hex(&key)),
                name: ep.to_string(),
                protocol: proto,
                endpoint: ep.to_string(),
                bootstrap_ip: bootstrap_dns.first().cloned(),
            });
            items.insert(
                key,
                SyncItem {
                    value: val,
                    updated_at: ts,
                    updated_by: device_id.to_string(),
                    deleted: false,
                },
            );
        }
    }

    if let Some(b) = baseline {
        for (key, b_item) in &b.items {
            if items.contains_key(key) {
                continue;
            }
            if !b_item.deleted {
                items.insert(
                    key.clone(),
                    SyncItem {
                        value: b_item.value.clone(),
                        updated_at: now.to_string(),
                        updated_by: device_id.to_string(),
                        deleted: true,
                    },
                );
            } else {
                items.insert(key.clone(), b_item.clone());
            }
        }
    }

    SyncListSection { items }
}

fn count_section_item_diffs<T: Serialize>(
    remote: &SyncListSection<T>,
    merged: &SyncListSection<T>,
) -> usize {
    let mut diffs = 0usize;
    for (k, mv) in &merged.items {
        match remote.items.get(k) {
            Some(rv) => {
                if serde_json::to_value(rv).ok() != serde_json::to_value(mv).ok() {
                    diffs += 1;
                }
            }
            None => diffs += 1,
        }
    }
    for k in remote.items.keys() {
        if !merged.items.contains_key(k) {
            diffs += 1;
        }
    }
    diffs
}

fn apply_dns_filters_to_home(
    current: &[FilterListEntry],
    merged: &SyncListSection<PortableDnsFilter>,
) -> (Vec<FilterListEntry>, usize) {
    let mut existing_by_key: BTreeMap<String, FilterListEntry> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    for f in current {
        let key = dns_filter_key(&f.url, &f.id);
        if !existing_by_key.contains_key(&key) {
            order.push(key.clone());
            existing_by_key.insert(key, f.clone());
        }
    }

    let mut next_list: Vec<FilterListEntry> = Vec::new();
    let mut used_keys: HashSet<String> = HashSet::new();
    let mut changes = 0usize;

    // Update existing local entries in original order
    for key in order {
        let local_entry = existing_by_key.remove(&key).unwrap();
        let is_builtin = is_builtin_filter_entry(&local_entry);
        match merged.items.get(&key) {
            Some(item) if !item.deleted => {
                let mut updated = local_entry.clone();
                if !item.value.name.trim().is_empty() {
                    updated.name = item.value.name.trim().to_string();
                }
                if !item.value.url.trim().is_empty() && !is_builtin {
                    updated.url = item.value.url.trim().to_string();
                }
                updated.enabled = item.value.enabled;
                if updated.name != local_entry.name
                    || updated.url != local_entry.url
                    || updated.enabled != local_entry.enabled
                {
                    changes += 1;
                }
                next_list.push(updated);
                used_keys.insert(key);
            }
            Some(_) => {
                // Tombstoned in merged state
                if is_builtin {
                    // Built-in protection (§11.4 step 3): keep definition, degrade to disabled
                    let mut degraded = local_entry.clone();
                    if degraded.enabled {
                        degraded.enabled = false;
                        changes += 1;
                    }
                    next_list.push(degraded);
                    used_keys.insert(key);
                } else {
                    changes += 1;
                }
            }
            None => {
                // Not in merged (only possible if tombstoned & GC'd externally); keep if builtin
                if is_builtin {
                    next_list.push(local_entry);
                } else {
                    changes += 1;
                }
            }
        }
    }

    // Append new remote entries
    for (key, item) in &merged.items {
        if item.deleted || used_keys.contains(key) {
            continue;
        }
        let is_builtin = item
            .value
            .url
            .trim()
            .to_ascii_lowercase()
            .starts_with("builtin://");
        next_list.push(FilterListEntry {
            id: if item.value.id.trim().is_empty() {
                Uuid::new_v4().to_string()
            } else {
                item.value.id.trim().to_string()
            },
            name: if item.value.name.trim().is_empty() {
                item.value.url.trim().to_string()
            } else {
                item.value.name.trim().to_string()
            },
            url: item.value.url.trim().to_string(),
            enabled: item.value.enabled,
            builtin: is_builtin,
            rules_count: 0,
            last_updated: if is_builtin {
                Some("内置".to_string())
            } else {
                None
            },
            last_error: None,
            etag: None,
        });
        changes += 1;
    }

    (next_list, changes)
}

fn apply_dns_user_rules_to_home(
    current: &[String],
    merged: &SyncListSection<String>,
) -> (Vec<String>, usize) {
    let cur_norm: Vec<String> = current
        .iter()
        .map(|r| r.trim().to_string())
        .filter(|r| !r.is_empty())
        .collect();
    let cur_set: HashSet<String> = cur_norm.iter().cloned().collect();

    let mut next: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    // Preserve local order for surviving rules
    for r in &cur_norm {
        if let Some(item) = merged.items.get(r) {
            if !item.deleted && seen.insert(r.clone()) {
                next.push(r.clone());
            }
        }
    }
    // Append new remote rules deterministically
    for (k, item) in &merged.items {
        if !item.deleted {
            let clean = k.trim();
            if !clean.is_empty() && seen.insert(clean.to_string()) {
                next.push(clean.to_string());
            }
        }
    }

    let next_set: HashSet<String> = next.iter().cloned().collect();
    let removed = cur_set.difference(&next_set).count();
    let added = next_set.difference(&cur_set).count();
    (next, removed + added)
}

fn apply_dns_upstreams_to_home(
    current_upstreams: &[String],
    current_bootstrap: &[String],
    merged: &SyncListSection<PortableUpstream>,
) -> (Vec<String>, Vec<String>, usize) {
    let mut cur_keys: Vec<(String, String)> = Vec::new();
    let mut cur_set: HashSet<String> = HashSet::new();
    for raw in current_upstreams {
        let ep = raw.trim();
        if ep.is_empty() || ep.starts_with('#') {
            continue;
        }
        let key = dns_upstream_key(&classify_upstream_protocol(ep), ep);
        if cur_set.insert(key.clone()) {
            cur_keys.push((key, ep.to_string()));
        }
    }

    let mut next: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for (key, ep) in &cur_keys {
        if let Some(item) = merged.items.get(key) {
            if !item.deleted && seen.insert(key.clone()) {
                next.push(ep.clone());
            }
        }
    }
    let mut next_bootstrap = current_bootstrap.to_vec();
    let mut bootstrap_changes = 0usize;
    for (key, item) in &merged.items {
        if !item.deleted {
            let ep = item.value.endpoint.trim();
            if !ep.is_empty() && seen.insert(key.clone()) {
                next.push(ep.to_string());
            }
            if let Some(ref bip) = item.value.bootstrap_ip {
                let bt = bip.trim();
                if !bt.is_empty() && !next_bootstrap.iter().any(|x| x.trim() == bt) {
                    next_bootstrap.push(bt.to_string());
                    bootstrap_changes += 1;
                }
            }
        }
    }

    let removed = cur_set.difference(&seen).count();
    let added = seen.difference(&cur_set).count();
    (next, next_bootstrap, removed + added + bootstrap_changes)
}

fn compute_synced_allowlist(allowlist: &SyncAllowlistSection) -> Vec<String> {
    let inverted = allowlist
        .inverted
        .as_ref()
        .map(|s| s.value)
        .unwrap_or(false);
    if inverted {
        return Vec::new();
    }
    let mut set = std::collections::BTreeSet::new();
    for item in allowlist.items.values() {
        if item.deleted {
            continue;
        }
        if let Some(norm) = normalize_allowlist_domain(&item.value) {
            set.insert(norm);
        }
    }
    set.into_iter().collect()
}

pub fn compute_sync_merge(
    home_cfg: &mut HomeConfig,
    scope: &WebDavSyncScope,
    baseline: Option<&SyncStateDocument>,
    baseline_scope: Option<&WebDavSyncScope>,
    remote: Option<&SyncStateDocument>,
    now_dt: DateTime<Utc>,
    device_id: &str,
) -> MergeOutcome {
    let now = now_dt.to_rfc3339_opts(SecondsFormat::Millis, true);
    let retention_days = remote
        .map(|r| r.tombstone_retention_days)
        .filter(|d| *d > 0)
        .unwrap_or(DEFAULT_TOMBSTONE_RETENTION_DAYS);

    let empty_sections = SyncSections::default();
    let rem_sec = remote.map(|r| &r.sections).unwrap_or(&empty_sections);
    let mut tombstones_pruned = 0usize;

    // Passthrough HTTP-only sections verbatim from remote (Home never mutates or GCs them)
    let mut merged_sections = SyncSections {
        subscriptions: rem_sec.subscriptions.clone(),
        user_rules: rem_sec.user_rules.clone(),
        allowlist: rem_sec.allowlist.clone(),
        dns_filters: rem_sec.dns_filters.clone(),
        dns_user_rules: rem_sec.dns_user_rules.clone(),
        dns_upstreams: rem_sec.dns_upstreams.clone(),
        stealth: rem_sec.stealth.clone(),
    };

    let mut pushed_changes = 0usize;
    let mut pulled_changes = 0usize;
    let mut applied_local = false;

    // Only trust a section's baseline if the previous sync actually had that section enabled
    let b_dns_filters = baseline
        .filter(|_| baseline_scope.map(|s| s.dns_filters).unwrap_or(false))
        .map(|b| &b.sections.dns_filters);
    let b_dns_user_rules = baseline
        .filter(|_| baseline_scope.map(|s| s.dns_user_rules).unwrap_or(false))
        .map(|b| &b.sections.dns_user_rules);
    let b_dns_upstreams = baseline
        .filter(|_| baseline_scope.map(|s| s.dns_upstreams).unwrap_or(false))
        .map(|b| &b.sections.dns_upstreams);

    // 1. dnsFilters (bidirectional when scope.dns_filters == true)
    if scope.dns_filters {
        let local_sec = build_local_dns_filters(
            &home_cfg.filtering.filters,
            b_dns_filters,
            remote.map(|r| &r.sections.dns_filters),
            &now,
            device_id,
        );
        let mut merged_sec = merge_list_section(&local_sec, &rem_sec.dns_filters);
        tombstones_pruned += prune_expired_tombstones(&mut merged_sec, now_dt, retention_days);
        pushed_changes += count_section_item_diffs(&rem_sec.dns_filters, &merged_sec);
        let (next_filters, delta) =
            apply_dns_filters_to_home(&home_cfg.filtering.filters, &merged_sec);
        if delta > 0 {
            home_cfg.filtering.filters = next_filters;
            pulled_changes += delta;
            applied_local = true;
        }
        merged_sections.dns_filters = merged_sec;
    }

    // 2. dnsUserRules (bidirectional when scope.dns_user_rules == true)
    if scope.dns_user_rules {
        let local_sec = build_local_dns_user_rules(
            &home_cfg.filtering.user_rules,
            b_dns_user_rules,
            remote.map(|r| &r.sections.dns_user_rules),
            &now,
            device_id,
        );
        let mut merged_sec = merge_list_section(&local_sec, &rem_sec.dns_user_rules);
        tombstones_pruned += prune_expired_tombstones(&mut merged_sec, now_dt, retention_days);
        pushed_changes += count_section_item_diffs(&rem_sec.dns_user_rules, &merged_sec);
        let (next_rules, delta) =
            apply_dns_user_rules_to_home(&home_cfg.filtering.user_rules, &merged_sec);
        if delta > 0 {
            home_cfg.filtering.user_rules = next_rules;
            pulled_changes += delta;
            applied_local = true;
        }
        merged_sections.dns_user_rules = merged_sec;
    }

    // 3. dnsUpstreams (bidirectional only when scope.dns_upstreams == true; default false)
    if scope.dns_upstreams {
        let local_sec = build_local_dns_upstreams(
            &home_cfg.dns.upstream_dns,
            &home_cfg.dns.bootstrap_dns,
            b_dns_upstreams,
            remote.map(|r| &r.sections.dns_upstreams),
            &now,
            device_id,
        );
        let mut merged_sec = merge_list_section(&local_sec, &rem_sec.dns_upstreams);
        tombstones_pruned += prune_expired_tombstones(&mut merged_sec, now_dt, retention_days);
        pushed_changes += count_section_item_diffs(&rem_sec.dns_upstreams, &merged_sec);
        let (next_up, next_boot, delta) = apply_dns_upstreams_to_home(
            &home_cfg.dns.upstream_dns,
            &home_cfg.dns.bootstrap_dns,
            &merged_sec,
        );
        if delta > 0 {
            home_cfg.dns.upstream_dns = next_up;
            home_cfg.dns.bootstrap_dns = next_boot;
            pulled_changes += delta;
            applied_local = true;
        }
        merged_sections.dns_upstreams = merged_sec;
    }

    // 4. allowlist (read-only landing when scope.allowlist && !inverted; cloud section passed through verbatim)
    if scope.allowlist {
        let next_allow = compute_synced_allowlist(&rem_sec.allowlist);
        let mut prev_norm = home_cfg
            .filtering
            .synced_allowlist
            .iter()
            .filter_map(|d| normalize_allowlist_domain(d))
            .collect::<Vec<_>>();
        prev_norm.sort();
        prev_norm.dedup();
        if next_allow != prev_norm {
            let prev_set: HashSet<&String> = prev_norm.iter().collect();
            let next_set: HashSet<&String> = next_allow.iter().collect();
            pulled_changes +=
                prev_set.difference(&next_set).count() + next_set.difference(&prev_set).count();
            home_cfg.filtering.synced_allowlist = next_allow;
            applied_local = true;
        }
    }

    let sections_equal = match remote {
        Some(r) => {
            serde_json::to_value(&merged_sections).ok()
                == serde_json::to_value(&r.sections).ok()
        }
        None => false,
    };

    let need_upload = remote.is_none() || !sections_equal;
    let next_revision = if need_upload {
        remote.map(|r| r.revision).unwrap_or(0) + 1
    } else {
        remote.map(|r| r.revision).unwrap_or(0)
    };

    let merged = if !need_upload {
        remote.cloned().unwrap_or_default()
    } else {
        SyncStateDocument {
            format: SYNC_FORMAT.to_string(),
            sync_version: SYNC_VERSION,
            revision: next_revision,
            updated_at: now,
            updated_by: device_id.to_string(),
            source_app: SOURCE_APP.to_string(),
            tombstone_retention_days: retention_days,
            sections: merged_sections,
        }
    };

    MergeOutcome {
        merged,
        need_upload,
        pushed_changes,
        pulled_changes,
        tombstones_pruned,
        applied_local,
    }
}

// ── Network Fetch / Put with Anti-Forking & ETag/If-Match ───────────────────

struct RemoteFetch {
    doc: Option<SyncStateDocument>,
    etag: Option<String>,
    remote_file_name: &'static str,
    encrypted: bool,
    migrating_from_plain: bool,
}

async fn get_optional_file(
    client: &Client,
    cfg: &WebDavConfig,
    url: Url,
) -> Result<Option<(Vec<u8>, Option<String>)>, WebDavError> {
    let resp = with_auth(client.get(url), cfg)
        .send()
        .await
        .map_err(|e| sanitize_reqwest_err("GET sync", e))?;
    let st = resp.status();
    if st == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !st.is_success() {
        return Err(map_http_status_err(st, "GET sync"));
    }
    if let Some(len) = resp.content_length() {
        if len as usize > MAX_BACKUP_BYTES {
            return Err(WebDavError::BadRequest(
                "Remote sync state exceeds 16 MB safety limit".to_string(),
            ));
        }
    }
    let etag = resp
        .headers()
        .get(header::ETAG)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| sanitize_reqwest_err("GET sync body", e))?;
    if bytes.len() > MAX_BACKUP_BYTES {
        return Err(WebDavError::BadRequest(
            "Remote sync state exceeds 16 MB safety limit".to_string(),
        ));
    }
    Ok(Some((bytes.to_vec(), etag)))
}

async fn decode_sync_doc(bytes: Vec<u8>, pwd: &str) -> Result<SyncStateDocument, WebDavError> {
    let plaintext = if is_encrypted_payload(&bytes) {
        if pwd.is_empty() {
            return Err(WebDavError::NeedsPassword(
                "Remote sync state is encrypted; enter the encryption password".to_string(),
            ));
        }
        let env: EncryptedBackupEnvelope = serde_json::from_slice(&bytes)
            .map_err(|e| WebDavError::BadRequest(format!("Invalid encrypted sync envelope: {e}")))?;
        let p = pwd.to_string();
        tokio::task::spawn_blocking(move || decrypt_backup_envelope(&env, &p))
            .await
            .map_err(|e| WebDavError::Remote(format!("Sync decryption task failed: {e}")))??
    } else {
        bytes
    };
    let doc: SyncStateDocument = serde_json::from_slice(&plaintext)
        .map_err(|e| WebDavError::BadRequest(format!("Invalid SyncStateDocument JSON: {e}")))?;
    if doc.format != SYNC_FORMAT {
        return Err(WebDavError::BadRequest(format!(
            "Unexpected sync document format: {}",
            doc.format
        )));
    }
    if doc.sync_version != SYNC_VERSION {
        return Err(WebDavError::BadRequest(format!(
            "Unsupported syncVersion: {} (expected {SYNC_VERSION})",
            doc.sync_version
        )));
    }
    Ok(doc)
}

async fn fetch_remote_sync_state(
    client: &Client,
    cfg: &WebDavConfig,
    server_url: &Url,
    effective_pwd: &str,
) -> Result<RemoteFetch, WebDavError> {
    let enc_url = join_named_file_url(server_url, &cfg.remote_dir, SYNC_FILE_ENC)
        .map_err(WebDavError::BadRequest)?;
    let plain_url = join_named_file_url(server_url, &cfg.remote_dir, SYNC_FILE_PLAIN)
        .map_err(WebDavError::BadRequest)?;

    if !effective_pwd.is_empty() {
        if let Some((bytes, etag)) = get_optional_file(client, cfg, enc_url).await? {
            let doc = decode_sync_doc(bytes, effective_pwd).await?;
            return Ok(RemoteFetch {
                doc: Some(doc),
                etag,
                remote_file_name: SYNC_FILE_ENC,
                encrypted: true,
                migrating_from_plain: false,
            });
        }
        // Encrypted file not found yet; check plaintext for seamless migration
        if let Some((bytes, _plain_etag)) = get_optional_file(client, cfg, plain_url).await? {
            let doc = decode_sync_doc(bytes, effective_pwd).await?;
            return Ok(RemoteFetch {
                doc: Some(doc),
                etag: None, // Target .adgod.enc.json does not exist yet
                remote_file_name: SYNC_FILE_ENC,
                encrypted: true,
                migrating_from_plain: true,
            });
        }
        Ok(RemoteFetch {
            doc: None,
            etag: None,
            remote_file_name: SYNC_FILE_ENC,
            encrypted: true,
            migrating_from_plain: false,
        })
    } else {
        // Anti-forking (§11.2): MUST probe encrypted file first; never silently create plaintext fork
        if get_optional_file(client, cfg, enc_url).await?.is_some() {
            return Err(WebDavError::NeedsPassword(
                "Remote sync state is encrypted; enter the encryption password".to_string(),
            ));
        }
        if let Some((bytes, etag)) = get_optional_file(client, cfg, plain_url).await? {
            let doc = decode_sync_doc(bytes, "").await?;
            return Ok(RemoteFetch {
                doc: Some(doc),
                etag,
                remote_file_name: SYNC_FILE_PLAIN,
                encrypted: false,
                migrating_from_plain: false,
            });
        }
        Ok(RemoteFetch {
            doc: None,
            etag: None,
            remote_file_name: SYNC_FILE_PLAIN,
            encrypted: false,
            migrating_from_plain: false,
        })
    }
}

enum PutOutcome {
    Ok(Option<String>),
    PreconditionFailed,
}

async fn put_sync_document(
    client: &Client,
    cfg: &WebDavConfig,
    server_url: &Url,
    target_file: &str,
    doc: &SyncStateDocument,
    encrypt_pwd: &str,
    if_match: Option<&str>,
) -> Result<PutOutcome, WebDavError> {
    let plain_json = serde_json::to_vec_pretty(doc)
        .map_err(|e| WebDavError::Remote(format!("Failed to serialize sync state JSON: {e}")))?;

    let payload_bytes = if !encrypt_pwd.is_empty() {
        let pwd = encrypt_pwd.to_string();
        let exp = doc.updated_at.clone();
        let env = tokio::task::spawn_blocking(move || {
            crate::storage::webdav::encrypt_backup_payload(&plain_json, &pwd, SOURCE_APP, &exp)
        })
        .await
        .map_err(|e| WebDavError::Remote(format!("Sync encryption task failed: {e}")))?
        .map_err(WebDavError::Remote)?;
        serde_json::to_vec_pretty(&env)
            .map_err(|e| WebDavError::Remote(format!("Failed to serialize sync envelope: {e}")))?
    } else {
        plain_json
    };

    let target_url = join_named_file_url(server_url, &cfg.remote_dir, target_file)
        .map_err(WebDavError::BadRequest)?;

    let mut use_if_match = if_match.map(|s| s.trim()).filter(|s| !s.is_empty());
    for attempt in 0..=1 {
        let mut req = with_auth(client.put(target_url.clone()), cfg)
            .header(header::CONTENT_TYPE, "application/json; charset=utf-8")
            .body(payload_bytes.clone());
        if let Some(etag) = use_if_match {
            req = req.header(header::IF_MATCH, etag);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| sanitize_reqwest_err("PUT sync", e))?;
        let st = resp.status();
        if st == StatusCode::PRECONDITION_FAILED {
            return Ok(PutOutcome::PreconditionFailed);
        }
        if st == StatusCode::NOT_IMPLEMENTED && use_if_match.is_some() && attempt == 0 {
            use_if_match = None;
            continue;
        }
        if st.is_success() || st == StatusCode::CREATED || st == StatusCode::NO_CONTENT {
            let new_etag = resp
                .headers()
                .get(header::ETAG)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            return Ok(PutOutcome::Ok(new_etag));
        }
        return Err(map_http_status_err(st, "PUT sync"));
    }
    Err(WebDavError::Remote("WebDAV PUT sync failed".to_string()))
}

pub async fn reset_sync_baseline(state: &AppState) -> Result<(), WebDavError> {
    let _guard = state
        .webdav_lock
        .try_lock()
        .map_err(|_| WebDavError::Conflict("A WebDAV operation is already in progress".to_string()))?;
    delete_baseline_file(state.filter_store.work_dir());
    state
        .sync_dirty_ms
        .store(0, std::sync::atomic::Ordering::Release);
    state
        .config
        .update(|c| {
            c.webdav.last_sync_at = None;
            c.webdav.last_sync_status = None;
            c.webdav.last_sync_error = None;
            c.webdav.last_sync_revision = 0;
            c.webdav.last_sync_etag = None;
        })
        .await
        .map_err(WebDavError::Remote)?;
    Ok(())
}

pub fn should_run_auto_sync(cfg: &WebDavConfig, initialized: bool, now: DateTime<Utc>) -> bool {
    if !initialized
        || !cfg.enabled
        || !cfg.sync_enabled
        || cfg.sync_interval_minutes == 0
        || cfg.server_url.trim().is_empty()
    {
        return false;
    }
    let Some(ref last) = cfg.last_sync_at else {
        return true;
    };
    let Ok(parsed) = DateTime::parse_from_rfc3339(last) else {
        return true;
    };
    let elapsed = now.signed_duration_since(parsed.with_timezone(&Utc));
    elapsed.num_seconds() >= (cfg.sync_interval_minutes as i64) * 60
}

pub async fn run_sync_and_persist(
    state: &AppState,
    encryption_password_override: Option<&str>,
) -> Result<WebDavSyncResult, WebDavError> {
    let _guard = state
        .webdav_lock
        .try_lock()
        .map_err(|_| WebDavError::Conflict("A WebDAV operation is already in progress".to_string()))?;

    let res = execute_sync_locked(state, encryption_password_override).await;
    match &res {
        Ok(ok) => {
            let synced_at = ok.synced_at.clone();
            let rev = ok.revision;
            let _ = state
                .config
                .update(|c| {
                    c.webdav.last_sync_at = Some(synced_at);
                    c.webdav.last_sync_status = Some("ok".to_string());
                    c.webdav.last_sync_error = None;
                    c.webdav.last_sync_revision = rev;
                })
                .await;
        }
        Err(e) => {
            let msg = e.message().to_string();
            let _ = state
                .config
                .update(|c| {
                    c.webdav.last_sync_status = Some("error".to_string());
                    c.webdav.last_sync_error = Some(msg);
                })
                .await;
        }
    }
    res
}

async fn execute_sync_locked(
    state: &AppState,
    encryption_password_override: Option<&str>,
) -> Result<WebDavSyncResult, WebDavError> {
    let initial_snap = state.config.snapshot();
    let mut cfg = initial_snap.webdav.clone();
    let upstream_proxy = initial_snap.dns.upstream_proxy.clone();

    let server_url = validate_server_url(&cfg.server_url).map_err(WebDavError::BadRequest)?;
    let fp = compute_remote_fingerprint(&cfg.server_url, &cfg.remote_dir)
        .map_err(WebDavError::BadRequest)?;

    let (device_id, created_device_id) = ensure_device_id(&cfg.sync_device_id);
    if created_device_id {
        cfg.sync_device_id = device_id.clone();
        let did = device_id.clone();
        state
            .config
            .update(|c| {
                if c.webdav.sync_device_id.trim().is_empty() {
                    c.webdav.sync_device_id = did;
                }
            })
            .await
            .map_err(WebDavError::Remote)?;
    }

    let effective_pwd = encryption_password_override
        .filter(|s| !s.is_empty())
        .unwrap_or(&cfg.encryption_password)
        .to_string();

    let client = build_http_client(&server_url, cfg.allow_insecure_tls, &upstream_proxy)?;
    let work_dir = state.filter_store.work_dir();
    let baseline = load_baseline(work_dir, &fp);

    let mut final_outcome: Option<(MergeOutcome, RemoteFetch, Option<String>, bool, HomeConfig)> =
        None;

    for attempt in 0..=1 {
        let fetched = fetch_remote_sync_state(&client, &cfg, &server_url, &effective_pwd).await?;
        let mut working_cfg = state.config.get();
        let outcome = compute_sync_merge(
            &mut working_cfg,
            &cfg.sync_scope,
            baseline.as_ref().map(|b| &b.state),
            baseline.as_ref().and_then(|b| b.synced_scope.as_ref()),
            fetched.doc.as_ref(),
            Utc::now(),
            &device_id,
        );

        let must_upload = outcome.need_upload || fetched.migrating_from_plain;
        let mut uploaded = false;
        let mut new_etag = fetched.etag.clone();

        if must_upload {
            ensure_remote_dir(&client, &cfg, &server_url).await?;
            let if_match = if !fetched.migrating_from_plain && fetched.doc.is_some() {
                fetched.etag.as_deref()
            } else {
                None
            };
            match put_sync_document(
                &client,
                &cfg,
                &server_url,
                fetched.remote_file_name,
                &outcome.merged,
                &effective_pwd,
                if_match,
            )
            .await?
            {
                PutOutcome::Ok(etag) => {
                    uploaded = true;
                    new_etag = etag;
                    // Only remove old plaintext file after encrypted PUT succeeds (§11.2)
                    if fetched.migrating_from_plain {
                        if let Ok(plain_url) =
                            join_named_file_url(&server_url, &cfg.remote_dir, SYNC_FILE_PLAIN)
                        {
                            let del_res = with_auth(client.delete(plain_url), &cfg).send().await;
                            if let Err(e) = del_res {
                                tracing::warn!(
                                    "Failed to delete legacy plaintext sync file after encryption migration: {}",
                                    e.without_url()
                                );
                            }
                        }
                    }
                }
                PutOutcome::PreconditionFailed => {
                    if attempt == 0 {
                        tracing::info!("WebDAV sync ETag conflict (412); refetching and re-merging");
                        continue;
                    }
                    return Err(WebDavError::Conflict(
                        "Remote sync state changed concurrently (HTTP 412); please retry".to_string(),
                    ));
                }
            }
        }

        final_outcome = Some((outcome, fetched, new_etag, uploaded, working_cfg));
        break;
    }

    let (outcome, fetched, new_etag, uploaded, merged_home_cfg) = final_outcome
        .ok_or_else(|| WebDavError::Conflict("Sync failed after retry".to_string()))?;

    // Persist local config changes strictly limited to allowed sync fields (§11.5 isolation)
    let saved_etag = new_etag.clone();
    let rev = outcome.merged.revision;
    let synced_at = now_sync_ts();
    let applied_local = outcome.applied_local;

    let saved = state
        .config
        .update(|c| {
            if applied_local {
                if cfg.sync_scope.dns_filters {
                    c.filtering.filters = merged_home_cfg.filtering.filters;
                }
                if cfg.sync_scope.dns_user_rules {
                    c.filtering.user_rules = merged_home_cfg.filtering.user_rules;
                }
                if cfg.sync_scope.allowlist {
                    c.filtering.synced_allowlist = merged_home_cfg.filtering.synced_allowlist;
                }
                if cfg.sync_scope.dns_upstreams {
                    c.dns.upstream_dns = merged_home_cfg.dns.upstream_dns;
                    c.dns.bootstrap_dns = merged_home_cfg.dns.bootstrap_dns;
                }
            }
            c.webdav.last_sync_etag = saved_etag;
            c.webdav.last_sync_revision = rev;
        })
        .await
        .map_err(WebDavError::Remote)?;

    if applied_local {
        state
            .filter_store
            .compile_into(&saved.filtering, &state.pipeline.filter);
        state.pipeline.reload_from_config();
    }

    save_baseline(work_dir, &fp, &outcome.merged, &cfg.sync_scope).map_err(WebDavError::Remote)?;

    Ok(WebDavSyncResult {
        ok: true,
        revision: outcome.merged.revision,
        encrypted: fetched.encrypted,
        uploaded,
        applied_local,
        pulled_changes: outcome.pulled_changes,
        pushed_changes: outcome.pushed_changes,
        tombstones_pruned: outcome.tombstones_pruned,
        synced_at,
        remote_file_name: fetched.remote_file_name.to_string(),
        needs_password: false,
        error: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_ts(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s)
            .unwrap()
            .with_timezone(&Utc)
    }

    #[test]
    fn first_sync_anti_resurrection_and_passthrough_http_sections() {
        let mut cfg = HomeConfig::default();
        cfg.filtering.user_rules = vec![
            "||default-blocked.example^".into(),
            "||custom-home.example^".into(),
        ];

        let mut remote = SyncStateDocument {
            revision: 5,
            updated_at: "2026-12-30T10:00:00.000Z".into(),
            updated_by: "desktop-11111111".into(),
            source_app: "desktop".into(),
            ..Default::default()
        };
        // Desktop previously deleted default-blocked.example
        remote.sections.dns_user_rules.items.insert(
            "||default-blocked.example^".into(),
            SyncItem {
                value: "||default-blocked.example^".into(),
                updated_at: "2026-12-29T00:00:00.000Z".into(),
                updated_by: "desktop-11111111".into(),
                deleted: true,
            },
        );
        // Desktop HTTP-only sections must be passed through verbatim
        remote.sections.subscriptions.items.insert(
            "https://easylist.example/list.txt".into(),
            SyncItem {
                value: PortableSubscription {
                    id: "el".into(),
                    name: "EasyList".into(),
                    url: "https://easylist.example/list.txt".into(),
                    category: "ads".into(),
                    enabled: true,
                },
                updated_at: "2026-12-28T00:00:00.000Z".into(),
                updated_by: "desktop-11111111".into(),
                deleted: false,
            },
        );
        remote.sections.user_rules.items.insert(
            "example.com##.ad".into(),
            SyncItem {
                value: PortableUserRule {
                    id: "r1".into(),
                    rule: "example.com##.ad".into(),
                    enabled: true,
                    comment: None,
                },
                updated_at: "2026-12-28T00:00:00.000Z".into(),
                updated_by: "android-22222222".into(),
                deleted: false,
            },
        );
        remote.sections.stealth.block_webrtc = Some(SyncScalar {
            value: true,
            updated_at: "2026-12-28T00:00:00.000Z".into(),
            updated_by: "desktop-11111111".into(),
        });
        remote.sections.allowlist.items.insert(
            "Bank.Example.com".into(),
            SyncItem {
                value: "Bank.Example.com".into(),
                updated_at: "2026-12-28T00:00:00.000Z".into(),
                updated_by: "desktop-11111111".into(),
                deleted: false,
            },
        );
        remote.sections.allowlist.inverted = Some(SyncScalar {
            value: false,
            updated_at: "2026-12-28T00:00:00.000Z".into(),
            updated_by: "desktop-11111111".into(),
        });

        let scope = WebDavSyncScope::default();
        assert!(!scope.dns_upstreams, "dnsUpstreams must default to false");

        let outcome = compute_sync_merge(
            &mut cfg,
            &scope,
            None,
            None,
            Some(&remote),
            mk_ts("2026-12-31T16:00:00.000Z"),
            "home-aaaa1111",
        );

        assert!(outcome.need_upload);
        assert!(outcome.applied_local);
        // Tombstoned rule was NOT resurrected; custom rule was merged up
        assert!(!cfg
            .filtering
            .user_rules
            .contains(&"||default-blocked.example^".to_string()));
        assert!(cfg
            .filtering
            .user_rules
            .contains(&"||custom-home.example^".to_string()));
        // Allowlist landed read-only in synced_allowlist, NOT in user_rules
        assert_eq!(cfg.filtering.synced_allowlist, vec!["bank.example.com"]);
        assert!(!cfg.filtering.user_rules.iter().any(|r| r.contains("bank.example.com")));
        // HTTP-only sections passed through intact
        assert!(outcome
            .merged
            .sections
            .subscriptions
            .items
            .contains_key("https://easylist.example/list.txt"));
        assert!(outcome
            .merged
            .sections
            .user_rules
            .items
            .contains_key("example.com##.ad"));
        assert_eq!(
            outcome.merged.sections.stealth.block_webrtc.as_ref().unwrap().value,
            true
        );
        assert!(outcome
            .merged
            .sections
            .allowlist
            .items
            .contains_key("Bank.Example.com"));
    }

    #[test]
    fn tombstone_delete_readd_gc_and_builtin_degrade_protection() {
        let mut cfg = HomeConfig::default();
        cfg.filtering.user_rules = vec!["||track.example^".into()];
        let scope = WebDavSyncScope::default();
        let t1 = mk_ts("2026-08-01T00:00:00.000Z");

        // Sync 1: initialize cloud state
        let out1 = compute_sync_merge(&mut cfg, &scope, None, None, None, t1, "home-1111");
        assert!(out1.need_upload);
        let base1 = out1.merged.clone();

        // Sync 2: user deletes rule locally -> creates tombstone
        cfg.filtering.user_rules.clear();
        let t2 = mk_ts("2026-08-02T00:00:00.000Z");
        let out2 = compute_sync_merge(&mut cfg, &scope, Some(&base1), Some(&scope), Some(&base1), t2, "home-1111");
        assert!(out2.need_upload);
        assert!(out2.merged.sections.dns_user_rules.items["||track.example^"].deleted);
        let base2 = out2.merged.clone();

        // Sync 3: unchanged -> no upload
        let t3 = mk_ts("2026-08-03T00:00:00.000Z");
        let out3 = compute_sync_merge(&mut cfg, &scope, Some(&base2), Some(&scope), Some(&base2), t3, "home-1111");
        assert!(!out3.need_upload);

        // Sync 4: re-add rule locally -> live entry wins
        cfg.filtering.user_rules.push("||track.example^".into());
        let t4 = mk_ts("2026-08-04T00:00:00.000Z");
        let out4 = compute_sync_merge(&mut cfg, &scope, Some(&base2), Some(&scope), Some(&base2), t4, "home-1111");
        assert!(out4.need_upload);
        assert!(!out4.merged.sections.dns_user_rules.items["||track.example^"].deleted);

        // Sync 5: tombstone older than 90 days is GC'd
        cfg.filtering.user_rules.clear();
        let t5 = mk_ts("2026-12-31T00:00:00.000Z");
        let out5 = compute_sync_merge(&mut cfg, &scope, Some(&base2), Some(&scope), Some(&base2), t5, "home-1111");
        assert_eq!(out5.tombstones_pruned, 1);
        assert!(!out5
            .merged
            .sections
            .dns_user_rules
            .items
            .contains_key("||track.example^"));

        // Builtin filter tombstoned remotely degrades to enabled=false instead of disappearing
        let mut rem_builtin = out1.merged.clone();
        rem_builtin.sections.dns_filters.items.insert(
            "builtin://starter_dns_filters.txt".into(),
            SyncItem {
                value: PortableDnsFilter {
                    id: "builtin-dns".into(),
                    name: "AdGod 内置 DNS 拦截列表".into(),
                    url: "builtin://starter_dns_filters.txt".into(),
                    enabled: true,
                },
                updated_at: "2026-12-30T00:00:00.000Z".into(),
                updated_by: "desktop-9999".into(),
                deleted: true,
            },
        );
        let mut cfg_b = HomeConfig::default();
        let out_b = compute_sync_merge(
            &mut cfg_b,
            &scope,
            Some(&out1.merged),
            Some(&scope),
            Some(&rem_builtin),
            mk_ts("2026-12-31T00:00:00.000Z"),
            "home-1111",
        );
        let builtin = cfg_b
            .filtering
            .filters
            .iter()
            .find(|f| f.url == "builtin://starter_dns_filters.txt")
            .expect("builtin filter must remain defined");
        assert!(!builtin.enabled);
        // Subsequent sync must NOT resurrect tombstoned degraded builtin filter
        let out_b2 = compute_sync_merge(
            &mut cfg_b,
            &scope,
            Some(&out_b.merged),
            Some(&scope),
            Some(&out_b.merged),
            mk_ts("2026-12-31T00:05:00.000Z"),
            "home-1111",
        );
        assert!(!out_b2.need_upload);
        assert!(out_b2.merged.sections.dns_filters.items["builtin://starter_dns_filters.txt"].deleted);
    }

    #[test]
    fn inverted_allowlist_is_not_applied_and_dns_upstreams_respect_scope() {
        let mut cfg = HomeConfig::default();
        cfg.filtering.synced_allowlist = vec!["old.example.com".into()];
        let initial_upstreams = cfg.dns.upstream_dns.clone();

        let mut remote = SyncStateDocument::default();
        remote.sections.allowlist.inverted = Some(SyncScalar {
            value: true,
            updated_at: "2026-12-31T00:00:00.000Z".into(),
            updated_by: "desktop-1".into(),
        });
        remote.sections.allowlist.items.insert(
            "only.example.com".into(),
            SyncItem {
                value: "only.example.com".into(),
                updated_at: "2026-12-31T00:00:00.000Z".into(),
                updated_by: "desktop-1".into(),
                deleted: false,
            },
        );
        remote.sections.dns_upstreams.items.insert(
            "doh|https://1.1.1.1/dns-query".into(),
            SyncItem {
                value: PortableUpstream {
                    id: "cf".into(),
                    name: "Cloudflare".into(),
                    protocol: "doh".into(),
                    endpoint: "https://1.1.1.1/dns-query".into(),
                    bootstrap_ip: Some("1.1.1.1".into()),
                },
                updated_at: "2026-12-31T00:00:00.000Z".into(),
                updated_by: "desktop-1".into(),
                deleted: false,
            },
        );

        let scope = WebDavSyncScope::default(); // dns_upstreams == false
        let out = compute_sync_merge(
            &mut cfg,
            &scope,
            None,
            None,
            Some(&remote),
            mk_ts("2026-12-31T10:00:00.000Z"),
            "home-1",
        );
        assert!(cfg.filtering.synced_allowlist.is_empty());
        assert_eq!(cfg.dns.upstream_dns, initial_upstreams);
        assert!(out
            .merged
            .sections
            .dns_upstreams
            .items
            .contains_key("doh|https://1.1.1.1/dns-query"));

        // Enabling dns_upstreams pulls upstream cleanly
        let mut scope_up = scope.clone();
        scope_up.dns_upstreams = true;
        compute_sync_merge(
            &mut cfg,
            &scope_up,
            None,
            None,
            Some(&remote),
            mk_ts("2026-12-31T10:05:00.000Z"),
            "home-1",
        );
        assert!(cfg
            .dns
            .upstream_dns
            .contains(&"https://1.1.1.1/dns-query".to_string()));
    }

    #[test]
    fn enabling_previously_disabled_section_pulls_without_tombstoning_remote() {
        let tmp = std::env::temp_dir().join(format!("adgod_sync_scope_reg_{}", Uuid::new_v4()));
        let fp = "http://127.0.0.1:8080/dav|/AdGod";

        let mut remote = SyncStateDocument {
            revision: 7,
            updated_at: "2026-12-31T12:00:00.000Z".into(),
            updated_by: "desktop-peer".into(),
            source_app: "desktop".into(),
            ..Default::default()
        };
        remote.sections.dns_upstreams.items.insert(
            "doh|https://dns.google/dns-query".into(),
            SyncItem {
                value: PortableUpstream {
                    id: "google-doh".into(),
                    name: "Google DoH".into(),
                    protocol: "doh".into(),
                    endpoint: "https://dns.google/dns-query".into(),
                    bootstrap_ip: Some("8.8.8.8".into()),
                },
                updated_at: "2026-12-30T12:00:00.000Z".into(),
                updated_by: "desktop-peer".into(),
                deleted: false,
            },
        );
        remote.sections.dns_filters.items.insert(
            "https://filters.example/dns.txt".into(),
            SyncItem {
                value: PortableDnsFilter {
                    id: "remote-dns".into(),
                    name: "Remote DNS".into(),
                    url: "https://filters.example/dns.txt".into(),
                    enabled: true,
                },
                updated_at: "2026-12-30T12:00:00.000Z".into(),
                updated_by: "desktop-peer".into(),
                deleted: false,
            },
        );
        remote.sections.dns_user_rules.items.insert(
            "||cloud-rule.example^".into(),
            SyncItem {
                value: "||cloud-rule.example^".into(),
                updated_at: "2026-12-30T12:00:00.000Z".into(),
                updated_by: "desktop-peer".into(),
                deleted: false,
            },
        );

        let mut cfg = HomeConfig::default();
        let scope_off = WebDavSyncScope {
            dns_filters: false,
            dns_user_rules: false,
            dns_upstreams: false,
            ..Default::default()
        };

        // Sync #1: all three DNS sections disabled -> passthrough verbatim to merged, NOT stored in baseline
        let out1 = compute_sync_merge(
            &mut cfg,
            &scope_off,
            None,
            None,
            Some(&remote),
            mk_ts("2026-12-31T16:00:00.000Z"),
            "home-1111",
        );
        assert!(out1
            .merged
            .sections
            .dns_upstreams
            .items
            .contains_key("doh|https://dns.google/dns-query"));
        assert!(!cfg
            .dns
            .upstream_dns
            .contains(&"https://dns.google/dns-query".to_string()));

        // Persist baseline and verify disabled sections are cleared on disk and synced_scope is stored
        save_baseline(&tmp, fp, &out1.merged, &scope_off).unwrap();
        let loaded = load_baseline(&tmp, fp).unwrap();
        assert_eq!(loaded.synced_scope.as_ref(), Some(&scope_off));
        assert!(loaded.state.sections.dns_upstreams.items.is_empty());
        assert!(loaded.state.sections.dns_filters.items.is_empty());
        assert!(loaded.state.sections.dns_user_rules.items.is_empty());

        // Sync #2: enable all three sections -> must pull cleanly WITHOUT tombstoning remote entries
        let scope_on = WebDavSyncScope {
            dns_filters: true,
            dns_user_rules: true,
            dns_upstreams: true,
            ..Default::default()
        };
        let out2 = compute_sync_merge(
            &mut cfg,
            &scope_on,
            Some(&loaded.state),
            loaded.synced_scope.as_ref(),
            Some(&remote),
            mk_ts("2026-12-31T16:05:00.000Z"),
            "home-1111",
        );
        assert!(cfg
            .dns
            .upstream_dns
            .contains(&"https://dns.google/dns-query".to_string()));
        assert!(!out2.merged.sections.dns_upstreams.items["doh|https://dns.google/dns-query"].deleted);
        assert!(cfg
            .filtering
            .filters
            .iter()
            .any(|f| f.url == "https://filters.example/dns.txt"));
        assert!(!out2.merged.sections.dns_filters.items["https://filters.example/dns.txt"].deleted);
        assert!(cfg
            .filtering
            .user_rules
            .contains(&"||cloud-rule.example^".to_string()));
        assert!(!out2.merged.sections.dns_user_rules.items["||cloud-rule.example^"].deleted);

        // Even if an un-cleared baseline struct is passed directly with baseline_scope=scope_off,
        // compute_sync_merge still refuses to fabricate false tombstones!
        let mut cfg_guard = HomeConfig::default();
        let out_guard = compute_sync_merge(
            &mut cfg_guard,
            &scope_on,
            Some(&out1.merged),
            Some(&scope_off),
            Some(&remote),
            mk_ts("2026-12-31T16:10:00.000Z"),
            "home-1111",
        );
        assert!(cfg_guard
            .dns
            .upstream_dns
            .contains(&"https://dns.google/dns-query".to_string()));
        assert!(!out_guard.merged.sections.dns_upstreams.items["doh|https://dns.google/dns-query"].deleted);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
