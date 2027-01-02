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

#[derive(Default)]
struct Buffer {
    history: VecDeque<FilterLogEvent>,
    // None while there is no frontend. Pending events are a prefix of history.
    pending: Option<usize>,
}

#[derive(Clone)]
pub struct LogBus {
    buffer: Arc<Mutex<Buffer>>,
    subscribed: Arc<tokio::sync::Notify>,
}

impl Default for LogBus {
    fn default() -> Self {
        Self::new()
    }
}

impl LogBus {
    pub fn new() -> Self {
        Self {
            buffer: Arc::default(),
            subscribed: Arc::default(),
        }
    }

    pub fn push(&self, event: FilterLogEvent) {
        if let Ok(mut buf) = self.buffer.lock() {
            if buf.history.len() >= MAX_LOG_ENTRIES {
                buf.history.pop_back();
            }
            buf.history.push_front(event);
            if let Some(n) = &mut buf.pending {
                *n = (*n + 1).min(MAX_LOG_ENTRIES);
            }
        }
    }

    // Register and snapshot under the same lock so no events fall between them.
    pub fn subscribe(&self, limit: usize) -> Vec<FilterLogEvent> {
        let mut buf = self.buffer.lock().unwrap();
        buf.pending = Some(0);
        self.subscribed.notify_one();
        buf.history.iter().take(limit.max(1)).cloned().collect()
    }

    pub async fn wait_for_subscriber(&self) {
        while self.buffer.lock().unwrap().pending.is_none() {
            self.subscribed.notified().await;
        }
    }

    pub fn unsubscribe(&self) {
        self.buffer.lock().unwrap().pending = None;
    }

    pub fn drain_pending(&self) -> Option<Vec<FilterLogEvent>> {
        let mut buf = self.buffer.lock().ok()?;
        let count = std::mem::take(buf.pending.as_mut()?);
        Some(buf.history.iter().take(count).rev().cloned().collect())
    }

    pub fn snapshot(&self, limit: usize) -> Vec<FilterLogEvent> {
        self.buffer
            .lock()
            .unwrap()
            .history
            .iter()
            .take(limit.max(1))
            .cloned()
            .collect()
    }

    pub fn clear(&self) {
        let mut buf = self.buffer.lock().unwrap();
        buf.history.clear();
        if let Some(n) = &mut buf.pending {
            *n = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(domain: &str) -> FilterLogEvent {
        FilterLogEvent::new(
            "DNS",
            "A",
            domain,
            domain,
            "dns",
            LogStatus::Blocked,
            None,
            "",
            "",
            "",
            None,
            None,
            vec![],
            0,
            0,
        )
    }

    #[tokio::test]
    async fn lightweight_history_survives_without_replaying_pending_batches() {
        let bus = LogBus::new();
        bus.push(event("before"));
        assert!(bus.drain_pending().is_none());
        assert_eq!(bus.subscribe(2000)[0].domain, "before");
        bus.push(event("live"));
        assert_eq!(bus.drain_pending().unwrap()[0].domain, "live");
        bus.push(event("queued"));
        bus.unsubscribe();
        bus.push(event("while-away"));
        assert!(bus.drain_pending().is_none());
        let wake = bus.wait_for_subscriber();
        let subscribe = async {
            tokio::task::yield_now().await;
            bus.subscribe(2000)
        };
        let (_, logs) = tokio::join!(wake, subscribe);
        assert_eq!(logs.len(), 4);
        assert_eq!(logs[0].domain, "while-away");
        assert!(bus.drain_pending().unwrap().is_empty());
        bus.push(event("cleared"));
        bus.clear();
        assert!(bus.drain_pending().unwrap().is_empty());
        assert!(bus.snapshot(5000).is_empty());
    }
}
