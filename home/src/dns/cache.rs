use arc_swap::ArcSwap;
use hickory_proto::op::Message;
use lru::LruCache;
use serde::{Deserialize, Serialize};
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsCacheStats {
    pub enabled: bool,
    pub size: usize,
    pub entries: usize,
    pub hits: u64,
    pub misses: u64,
    pub optimistic_hits: u64,
    pub hit_rate: f64,
}

#[derive(Debug, Clone)]
pub enum CacheLookup {
    Fresh(Vec<u8>),
    Stale(Vec<u8>),
    Miss,
}

struct CacheSettings {
    enabled: bool,
    capacity: usize,
    ttl_min: u32,
    ttl_max: u32,
    optimistic: bool,
}

struct CachedEntry {
    wire_bytes: Vec<u8>,
    expires_at: Instant,
    stale_until: Instant,
}

struct CacheInner {
    map: LruCache<(String, u16, String), CachedEntry>,
    hits: u64,
    misses: u64,
    optimistic_hits: u64,
}

#[derive(Clone)]
pub struct DnsCache {
    cfg: Arc<ArcSwap<CacheSettings>>,
    inner: Arc<Mutex<CacheInner>>,
}

impl DnsCache {
    pub fn new(enabled: bool, capacity: usize, ttl_min: u32, ttl_max: u32, optimistic: bool) -> Self {
        let cap = capacity.max(64);
        Self {
            cfg: Arc::new(ArcSwap::from_pointee(CacheSettings {
                enabled,
                capacity: cap,
                ttl_min,
                ttl_max: ttl_max.max(ttl_min).max(1),
                optimistic,
            })),
            inner: Arc::new(Mutex::new(CacheInner {
                map: LruCache::new(NonZeroUsize::new(cap).unwrap()),
                hits: 0,
                misses: 0,
                optimistic_hits: 0,
            })),
        }
    }

    pub fn reconfigure(&self, enabled: bool, capacity: usize, ttl_min: u32, ttl_max: u32, optimistic: bool) {
        let cap = capacity.max(64);
        self.cfg.store(Arc::new(CacheSettings {
            enabled,
            capacity: cap,
            ttl_min,
            ttl_max: ttl_max.max(ttl_min).max(1),
            optimistic,
        }));
        if let Ok(mut inner) = self.inner.lock() {
            inner.map.resize(NonZeroUsize::new(cap).unwrap());
        }
    }

    pub fn lookup(&self, domain: &str, qtype: u16, ecs_bucket: &str, tx_id: u16) -> CacheLookup {
        let cfg = self.cfg.load();
        if !cfg.enabled {
            return CacheLookup::Miss;
        }
        let key = (domain.to_ascii_lowercase(), qtype, ecs_bucket.to_string());
        let Ok(mut inner) = self.inner.lock() else {
            return CacheLookup::Miss;
        };
        let now = Instant::now();
        if let Some(entry) = inner.map.get(&key) {
            if entry.expires_at > now {
                let mut bytes = entry.wire_bytes.clone();
                patch_tx_id(&mut bytes, tx_id);
                inner.hits += 1;
                return CacheLookup::Fresh(bytes);
            }
            if cfg.optimistic && entry.stale_until > now {
                let mut bytes = rewrite_ttls(&entry.wire_bytes, 60);
                patch_tx_id(&mut bytes, tx_id);
                inner.hits += 1;
                inner.optimistic_hits += 1;
                return CacheLookup::Stale(bytes);
            }
            inner.map.pop(&key);
        }
        inner.misses += 1;
        CacheLookup::Miss
    }

    pub fn insert(&self, domain: &str, qtype: u16, ecs_bucket: &str, wire_bytes: Vec<u8>, raw_ttl: u32) {
        let cfg = self.cfg.load();
        if !cfg.enabled {
            return;
        }
        let ttl = if cfg.ttl_min > 0 {
            raw_ttl.max(cfg.ttl_min)
        } else {
            raw_ttl.max(1)
        }
        .min(cfg.ttl_max);
        let now = Instant::now();
        let key = (domain.to_ascii_lowercase(), qtype, ecs_bucket.to_string());
        if let Ok(mut inner) = self.inner.lock() {
            inner.map.put(
                key,
                CachedEntry {
                    wire_bytes,
                    expires_at: now + Duration::from_secs(ttl as u64),
                    // Serve stale for up to 1h while refreshing asynchronously
                    stale_until: now + Duration::from_secs(ttl as u64 + 3600),
                },
            );
        }
    }

    pub fn stats(&self) -> DnsCacheStats {
        let cfg = self.cfg.load();
        if let Ok(inner) = self.inner.lock() {
            let total = inner.hits + inner.misses;
            let hit_rate = if total > 0 {
                ((inner.hits as f64 / total as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            return DnsCacheStats {
                enabled: cfg.enabled,
                size: cfg.capacity,
                entries: inner.map.len(),
                hits: inner.hits,
                misses: inner.misses,
                optimistic_hits: inner.optimistic_hits,
                hit_rate,
            };
        }
        DnsCacheStats {
            enabled: cfg.enabled,
            size: cfg.capacity,
            entries: 0,
            hits: 0,
            misses: 0,
            optimistic_hits: 0,
            hit_rate: 0.0,
        }
    }

    pub fn clear(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.map.clear();
            inner.hits = 0;
            inner.misses = 0;
            inner.optimistic_hits = 0;
        }
    }
}

fn patch_tx_id(bytes: &mut [u8], tx_id: u16) {
    if bytes.len() >= 2 {
        bytes[0..2].copy_from_slice(&tx_id.to_be_bytes());
    }
}

fn rewrite_ttls(wire: &[u8], new_ttl: u32) -> Vec<u8> {
    let Ok(mut msg) = Message::from_vec(wire) else {
        return wire.to_vec();
    };
    for rec in msg.answers_mut() {
        rec.set_ttl(new_ttl);
    }
    msg.to_vec().unwrap_or_else(|_| wire.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hickory_proto::op::{MessageType, OpCode, Query};
    use hickory_proto::rr::rdata::A;
    use hickory_proto::rr::{Name, RData, Record, RecordType};
    use std::net::Ipv4Addr;
    use std::str::FromStr;

    fn sample_response(domain: &str, tx_id: u16) -> Vec<u8> {
        let mut msg = Message::new();
        msg.set_id(tx_id);
        msg.set_message_type(MessageType::Response);
        msg.set_op_code(OpCode::Query);
        let name = Name::from_str(&format!("{domain}.")).unwrap();
        msg.add_query(Query::query(name.clone(), RecordType::A));
        msg.add_answer(Record::from_rdata(
            name,
            120,
            RData::A(A(Ipv4Addr::new(93, 184, 216, 34))),
        ));
        msg.to_vec().unwrap()
    }

    #[test]
    fn optimistic_cache_returns_fresh_then_stale_with_patched_tx_id() {
        let cache = DnsCache::new(true, 128, 0, 3600, true);
        let wire = sample_response("example.com", 0x1111);
        cache.insert("example.com", 1, "", wire.clone(), 120);

        match cache.lookup("EXAMPLE.COM", 1, "", 0x2222) {
            CacheLookup::Fresh(bytes) => {
                let msg = Message::from_vec(&bytes).unwrap();
                assert_eq!(msg.id(), 0x2222);
            }
            _ => panic!("Expected Fresh cache hit"),
        }

        // Different ECS bucket misses
        assert!(matches!(cache.lookup("example.com", 1, "1.2.3.0/24", 0x3333), CacheLookup::Miss));

        // Force stale entry to test optimistic hit
        {
            let mut inner = cache.inner.lock().unwrap();
            let now = Instant::now();
            inner.map.put(
                ("stale.example".into(), 1, "".into()),
                CachedEntry {
                    wire_bytes: sample_response("stale.example", 0x0001),
                    expires_at: now - Duration::from_secs(5),
                    stale_until: now + Duration::from_secs(600),
                },
            );
        }
        match cache.lookup("stale.example", 1, "", 0x4444) {
            CacheLookup::Stale(bytes) => {
                let msg = Message::from_vec(&bytes).unwrap();
                assert_eq!(msg.id(), 0x4444);
                assert_eq!(msg.answers()[0].ttl(), 60);
            }
            _ => panic!("Expected Stale cache hit"),
        }
        let st = cache.stats();
        assert_eq!(st.hits, 2);
        assert_eq!(st.optimistic_hits, 1);
    }
}
