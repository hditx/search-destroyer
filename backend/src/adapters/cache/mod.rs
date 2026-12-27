use std::collections::HashMap;
use std::time::{Duration, Instant};

use tokio::sync::RwLock;

struct CacheEntry<V> {
    value: V,
    expires_at: Instant,
    inserted_at: Instant,
}

/// Bounded in-memory TTL cache to reduce upstream academic API calls and protect against rate limits.
pub struct TtlCache<V> {
    ttl: Duration,
    max_entries: usize,
    inner: RwLock<HashMap<String, CacheEntry<V>>>,
}

impl<V: Clone> TtlCache<V> {
    pub fn new(ttl: Duration, max_entries: usize) -> Self {
        Self {
            ttl,
            max_entries: max_entries.max(8),
            inner: RwLock::new(HashMap::new()),
        }
    }

    pub async fn get(&self, key: &str) -> Option<V> {
        let now = Instant::now();
        {
            let guard = self.inner.read().await;
            let entry = guard.get(key)?;
            if entry.expires_at > now {
                return Some(entry.value.clone());
            }
        }
        // Lazy expire stale entry
        let mut guard = self.inner.write().await;
        if guard.get(key).is_some_and(|e| e.expires_at <= now) {
            guard.remove(key);
        }
        None
    }

    pub async fn insert(&self, key: String, value: V) {
        let now = Instant::now();
        let mut guard = self.inner.write().await;

        // First prune expired entries when near capacity
        if guard.len() >= self.max_entries {
            guard.retain(|_, v| v.expires_at > now);
        }
        // If still full, evict oldest entry
        if guard.len() >= self.max_entries {
            if let Some(oldest_key) = guard
                .iter()
                .min_by_key(|(_, v)| v.inserted_at)
                .map(|(k, _)| k.clone())
            {
                guard.remove(&oldest_key);
            }
        }

        guard.insert(
            key,
            CacheEntry {
                value,
                expires_at: now + self.ttl,
                inserted_at: now,
            },
        );
    }

    pub async fn clear(&self) {
        self.inner.write().await.clear();
    }
}
