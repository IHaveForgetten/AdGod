use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryLogEntry {
    pub time: String,
    pub client: String,
    pub client_name: Option<String>,
    pub client_id: Option<String>,
    pub client_proto: String,
    pub domain: String,
    pub qtype: String,
    pub status: String,
    pub reason: String,
    pub rule: Option<String>,
    pub filter_id: Option<String>,
    pub upstream: Option<String>,
    pub cached: bool,
    pub answer: Vec<String>,
    pub elapsed_ms: f64,
    pub company: String,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryLogResponse {
    pub total: usize,
    pub data: Vec<QueryLogEntry>,
}

struct LogState {
    entries: VecDeque<QueryLogEntry>,
    pending_disk: Vec<QueryLogEntry>,
    max_memory: usize,
}

#[derive(Clone)]
pub struct QueryLogStore {
    file_path: PathBuf,
    state: Arc<Mutex<LogState>>,
}

impl QueryLogStore {
    pub fn open(file_path: PathBuf, max_memory: usize) -> Self {
        let cap = max_memory.clamp(100, 50_000);
        let mut entries = VecDeque::with_capacity(cap.min(2048));
        if file_path.is_file() {
            if let Ok(file) = fs::File::open(&file_path) {
                let reader = BufReader::new(file);
                for line in reader.lines().flatten() {
                    if let Ok(item) = serde_json::from_str::<QueryLogEntry>(&line) {
                        if entries.len() >= cap {
                            entries.pop_front();
                        }
                        entries.push_back(item);
                    }
                }
            }
        }
        Self {
            file_path,
            state: Arc::new(Mutex::new(LogState {
                entries,
                pending_disk: Vec::new(),
                max_memory: cap,
            })),
        }
    }

    pub fn set_max_memory(&self, max_memory: usize) {
        let cap = max_memory.clamp(100, 50_000);
        if let Ok(mut st) = self.state.lock() {
            st.max_memory = cap;
            while st.entries.len() > cap {
                st.entries.pop_front();
            }
        }
    }

    pub fn push(&self, entry: QueryLogEntry) {
        let should_flush = {
            let Ok(mut st) = self.state.lock() else {
                return;
            };
            if st.entries.len() >= st.max_memory {
                st.entries.pop_front();
            }
            st.entries.push_back(entry.clone());
            st.pending_disk.push(entry);
            st.pending_disk.len() >= 128
        };
        if should_flush {
            self.flush();
        }
    }

    pub fn flush(&self) {
        let to_write = {
            let Ok(mut st) = self.state.lock() else {
                return;
            };
            if st.pending_disk.is_empty() {
                return;
            }
            std::mem::take(&mut st.pending_disk)
        };
        if let Some(parent) = self.file_path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        if let Ok(mut f) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.file_path)
        {
            for item in to_write {
                if let Ok(line) = serde_json::to_string(&item) {
                    let _ = writeln!(f, "{line}");
                }
            }
        }
    }

    pub fn query(
        &self,
        search: Option<&str>,
        response_status: Option<&str>,
        client_filter: Option<&str>,
        limit: usize,
        offset: usize,
    ) -> QueryLogResponse {
        let search_l = search.map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty());
        let status_l = response_status
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty() && s != "all");
        let client_l = client_filter
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty());

        let Ok(st) = self.state.lock() else {
            return QueryLogResponse {
                total: 0,
                data: Vec::new(),
            };
        };

        let filtered: Vec<&QueryLogEntry> = st
            .entries
            .iter()
            .rev()
            .filter(|e| {
                if let Some(ref s) = search_l {
                    let hit_dom = e.domain.to_ascii_lowercase().contains(s);
                    let hit_cli = e.client.to_ascii_lowercase().contains(s)
                        || e.client_name
                            .as_ref()
                            .map(|n| n.to_ascii_lowercase().contains(s))
                            .unwrap_or(false);
                    let hit_rule = e
                        .rule
                        .as_ref()
                        .map(|r| r.to_ascii_lowercase().contains(s))
                        .unwrap_or(false);
                    if !hit_dom && !hit_cli && !hit_rule {
                        return false;
                    }
                }
                if let Some(ref c) = client_l {
                    let ok = e.client.to_ascii_lowercase().contains(c)
                        || e.client_name
                            .as_ref()
                            .map(|n| n.to_ascii_lowercase().contains(c))
                            .unwrap_or(false)
                        || e.client_id
                            .as_ref()
                            .map(|n| n.to_ascii_lowercase().contains(c))
                            .unwrap_or(false);
                    if !ok {
                        return false;
                    }
                }
                if let Some(ref st_f) = status_l {
                    match st_f.as_str() {
                        "blocked" | "filtered" => {
                            if !e.status.starts_with("blocked_") && !e.status.starts_with("filtered_") {
                                return false;
                            }
                        }
                        "allowed" => {
                            if !e.status.starts_with("allowed") {
                                return false;
                            }
                        }
                        "rewritten" => {
                            if !e.status.starts_with("rewritten") {
                                return false;
                            }
                        }
                        "cached" => {
                            if !e.cached {
                                return false;
                            }
                        }
                        "blocked_safebrowsing" => {
                            if e.status != "blocked_safebrowsing" {
                                return false;
                            }
                        }
                        "blocked_parental" => {
                            if e.status != "blocked_parental" {
                                return false;
                            }
                        }
                        "blocked_service" => {
                            if e.status != "blocked_service" {
                                return false;
                            }
                        }
                        _ => {}
                    }
                }
                true
            })
            .collect();

        let total = filtered.len();
        let cap_limit = limit.clamp(1, 500);
        let data = filtered
            .into_iter()
            .skip(offset)
            .take(cap_limit)
            .cloned()
            .collect();
        QueryLogResponse { total, data }
    }

    pub fn clear(&self) {
        if let Ok(mut st) = self.state.lock() {
            st.entries.clear();
            st.pending_disk.clear();
        }
        let _ = fs::remove_file(&self.file_path);
    }

    pub fn rotate_if_large(&self, max_bytes: u64) {
        self.flush();
        if let Ok(meta) = fs::metadata(&self.file_path) {
            if meta.len() > max_bytes {
                // Rewrite only the in-memory ring buffer tail
                let snapshot: Vec<QueryLogEntry> = {
                    let Ok(st) = self.state.lock() else { return };
                    st.entries.iter().cloned().collect()
                };
                let tmp = self.file_path.with_extension("jsonl.tmp");
                if let Ok(mut f) = fs::File::create(&tmp) {
                    for item in snapshot {
                        if let Ok(line) = serde_json::to_string(&item) {
                            let _ = writeln!(f, "{line}");
                        }
                    }
                    let _ = fs::rename(&tmp, &self.file_path);
                }
            }
        }
    }
}
