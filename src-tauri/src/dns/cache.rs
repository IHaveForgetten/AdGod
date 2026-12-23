use lru::LruCache;
use serde::{Deserialize, Serialize};
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsCacheStats {
    pub entries: usize,
    pub hits: u64,
    pub misses: u64,
    pub hit_rate: f64,
}

struct CachedEntry {
    wire_bytes: Vec<u8>,
    expires_at: Instant,
}

struct CacheInner {
    map: LruCache<(String, u16), CachedEntry>,
    hits: u64,
    misses: u64,
}

#[derive(Clone)]
pub struct DnsCache {
    inner: Arc<Mutex<CacheInner>>,
}

impl DnsCache {
    pub fn new(capacity: usize) -> Self {
        let cap = NonZeroUsize::new(capacity.max(64)).unwrap();
        Self {
            inner: Arc::new(Mutex::new(CacheInner {
                map: LruCache::new(cap),
                hits: 0,
                misses: 0,
            })),
        }
    }

    pub fn get(&self, domain: &str, qtype: u16, tx_id: u16) -> Option<Vec<u8>> {
        let key = (domain.to_ascii_lowercase(), qtype);
        let mut inner = self.inner.lock().ok()?;
        let now = Instant::now();
        if let Some(entry) = inner.map.get(&key) {
            if entry.expires_at > now {
                let mut bytes = entry.wire_bytes.clone();
                if bytes.len() >= 2 {
                    bytes[0..2].copy_from_slice(&tx_id.to_be_bytes());
                }
                inner.hits += 1;
                return Some(bytes);
            }
            inner.map.pop(&key);
        }
        inner.misses += 1;
        None
    }

    pub fn insert(&self, domain: &str, qtype: u16, wire_bytes: Vec<u8>, ttl_secs: u32) {
        let clamped_ttl = ttl_secs.clamp(15, 3600);
        let key = (domain.to_ascii_lowercase(), qtype);
        if let Ok(mut inner) = self.inner.lock() {
            inner.map.put(
                key,
                CachedEntry {
                    wire_bytes,
                    expires_at: Instant::now() + Duration::from_secs(clamped_ttl as u64),
                },
            );
        }
    }

    pub fn stats(&self) -> DnsCacheStats {
        if let Ok(inner) = self.inner.lock() {
            let total = inner.hits + inner.misses;
            let hit_rate = if total > 0 {
                (inner.hits as f64 / total as f64) * 100.0
            } else {
                0.0
            };
            return DnsCacheStats {
                entries: inner.map.len(),
                hits: inner.hits,
                misses: inner.misses,
                hit_rate,
            };
        }
        DnsCacheStats {
            entries: 0,
            hits: 0,
            misses: 0,
            hit_rate: 0.0,
        }
    }

    pub fn clear(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.map.clear();
            inner.hits = 0;
            inner.misses = 0;
        }
    }
}
