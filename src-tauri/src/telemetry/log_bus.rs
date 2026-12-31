use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

const MAX_LOG_ENTRIES: usize = 2500;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LogStatus {
    Allowed,
    Blocked,
    Modified,
    Bypassed,
    Threat,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterLogEvent {
    pub id: String,
    pub timestamp_ms: i64,
    pub protocol: String,
    pub method: String,
    pub url: String,
    pub domain: String,
    pub request_type: String,
    pub status: LogStatus,
    pub status_code: Option<u16>,
    pub app_name: String,
    pub company: String,
    pub category: String,
    pub rule: Option<String>,
    pub filter_list: Option<String>,
    pub stealth_actions: Vec<String>,
    pub bytes_saved: u64,
    pub duration_ms: u64,
    #[serde(default)]
    pub request_headers: Vec<(String, String)>,
    #[serde(default)]
    pub response_headers: Vec<(String, String)>,
}

impl FilterLogEvent {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        protocol: impl Into<String>,
        method: impl Into<String>,
        url: impl Into<String>,
        domain: impl Into<String>,
        request_type: impl Into<String>,
        status: LogStatus,
        status_code: Option<u16>,
        app_name: impl Into<String>,
        company: impl Into<String>,
        category: impl Into<String>,
        rule: Option<String>,
        filter_list: Option<String>,
        stealth_actions: Vec<String>,
        bytes_saved: u64,
        duration_ms: u64,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            timestamp_ms: Utc::now().timestamp_millis(),
            protocol: protocol.into(),
            method: method.into(),
            url: url.into(),
            domain: domain.into(),
            request_type: request_type.into(),
            status,
            status_code,
            app_name: app_name.into(),
            company: company.into(),
            category: category.into(),
            rule,
            filter_list,
            stealth_actions,
            bytes_saved,
            duration_ms,
            request_headers: Vec::new(),
            response_headers: Vec::new(),
        }
    }

    pub fn with_headers(
        mut self,
        request_headers: Vec<(String, String)>,
        response_headers: Vec<(String, String)>,
    ) -> Self {
        self.request_headers = request_headers;
        self.response_headers = response_headers;
        self
    }
}

#[derive(Clone)]
pub struct LogBus {
    history: Arc<Mutex<VecDeque<FilterLogEvent>>>,
    pending: Arc<Mutex<Vec<FilterLogEvent>>>,
}

impl Default for LogBus {
    fn default() -> Self {
        Self::new()
    }
}

impl LogBus {
    pub fn new() -> Self {
        Self {
            history: Arc::new(Mutex::new(VecDeque::with_capacity(MAX_LOG_ENTRIES))),
            pending: Arc::new(Mutex::new(Vec::with_capacity(128))),
        }
    }

    pub fn push(&self, event: FilterLogEvent) {
        if let Ok(mut hist) = self.history.lock() {
            if hist.len() >= MAX_LOG_ENTRIES {
                hist.pop_back();
            }
            hist.push_front(event.clone());
        }
        if let Ok(mut pend) = self.pending.lock() {
            if pend.len() < 1000 {
                pend.push(event);
            }
        }
    }

    pub fn drain_pending(&self) -> Vec<FilterLogEvent> {
        if let Ok(mut pend) = self.pending.lock() {
            if pend.is_empty() {
                return Vec::new();
            }
            return std::mem::take(&mut *pend);
        }
        Vec::new()
    }

    pub fn snapshot(&self, limit: usize) -> Vec<FilterLogEvent> {
        if let Ok(hist) = self.history.lock() {
            return hist.iter().take(limit.max(1)).cloned().collect();
        }
        Vec::new()
    }

    pub fn clear(&self) {
        if let Ok(mut hist) = self.history.lock() {
            hist.clear();
        }
        if let Ok(mut pend) = self.pending.lock() {
            pend.clear();
        }
    }
}
