//! Session-scoped tool result cache with per-tool TTL.

use dashmap::DashMap;
use serde_json::Value;
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

/// Key for a cache entry: (tool_name, inputs_hash).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CacheKey {
    pub tool_name: String,
    pub inputs_hash: u64,
}

impl CacheKey {
    /// Build a cache key by hashing the serialised inputs JSON.
    pub fn from_tool(tool_name: &str, inputs: &Value) -> Self {
        use std::collections::hash_map::DefaultHasher;
        let mut hasher = DefaultHasher::new();
        inputs.to_string().hash(&mut hasher);
        Self {
            tool_name: tool_name.to_string(),
            inputs_hash: hasher.finish(),
        }
    }
}

struct CacheEntry {
    result: String,
    expires_at: Instant,
}

/// Per-tool TTL configuration.
#[derive(Debug, Clone)]
pub struct ToolTtlConfig {
    pub read_file: Duration,
    pub glob: Duration,
    pub grep: Duration,
    pub ls: Duration,
    pub web_search: Duration,
    pub http_get: Duration,
    /// Default TTL for unlisted tools (0 = no cache).
    pub default: Duration,
}

impl Default for ToolTtlConfig {
    fn default() -> Self {
        Self {
            read_file: Duration::from_secs(60),
            glob: Duration::from_secs(30),
            grep: Duration::from_secs(30),
            ls: Duration::from_secs(30),
            web_search: Duration::from_secs(300),
            http_get: Duration::from_secs(60),
            default: Duration::ZERO,
        }
    }
}

impl ToolTtlConfig {
    /// TTLs from the `[tool_cache]` config section. Tools the section does
    /// not name (`ls`, `http_get`, the rest) keep their defaults.
    pub fn from_config(config: &crate::config::ToolCacheConfig) -> Self {
        Self {
            read_file: Duration::from_secs(config.read_file_secs),
            glob: Duration::from_secs(config.glob_secs),
            grep: Duration::from_secs(config.grep_secs),
            web_search: Duration::from_secs(config.web_search_secs),
            ..Self::default()
        }
    }

    pub fn ttl_for(&self, tool_name: &str) -> Duration {
        match tool_name {
            "read_file" => self.read_file,
            "glob" => self.glob,
            "grep" => self.grep,
            "ls" => self.ls,
            "web_search" => self.web_search,
            "http_get" => self.http_get,
            _ => self.default,
        }
    }
}

/// Session-scoped in-memory tool result cache.
pub struct ToolResultCache {
    entries: DashMap<CacheKey, CacheEntry>,
    ttl: ToolTtlConfig,
}

impl ToolResultCache {
    pub fn new(ttl: ToolTtlConfig) -> Self {
        Self {
            entries: DashMap::new(),
            ttl,
        }
    }

    /// The TTLs this cache applies.
    pub fn ttl(&self) -> &ToolTtlConfig {
        &self.ttl
    }

    /// Get a cached result. Returns `None` if absent or expired.
    pub fn get(&self, key: &CacheKey) -> Option<String> {
        if let Some(entry) = self.entries.get(key) {
            if Instant::now() < entry.expires_at {
                return Some(entry.result.clone());
            }
        }
        self.entries.remove(key);
        None
    }

    /// Insert a result with the given TTL. If TTL is zero, the entry is not stored.
    pub fn insert(&self, key: CacheKey, result: String, ttl: Duration) {
        if ttl == Duration::ZERO {
            return;
        }
        self.entries.insert(
            key,
            CacheEntry {
                result,
                expires_at: Instant::now() + ttl,
            },
        );
    }

    /// Convenience: insert using the tool name to determine TTL.
    pub fn insert_for_tool(&self, key: CacheKey, result: String) {
        let ttl = self.ttl.ttl_for(&key.tool_name);
        self.insert(key, result, ttl);
    }

    /// Drop every cached entry whose tool name matches `pred`.
    ///
    /// Callers invalidate after a mutating tool (write_file, edit_file,
    /// bash, …) runs, otherwise a later read within the TTL returns the
    /// pre-write result. The predicate lets the caller decide which tools
    /// are affected (e.g. from `ToolCapability`) so this module doesn't
    /// hardcode a tool-name list that can drift.
    pub fn invalidate_matching(&self, pred: impl Fn(&str) -> bool) {
        self.entries.retain(|k, _| !pred(&k.tool_name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ttl_config_follows_the_tool_cache_section() {
        let config = crate::config::ToolCacheConfig {
            read_file_secs: 0,
            glob_secs: 5,
            grep_secs: 7,
            web_search_secs: 900,
        };
        let ttl = ToolTtlConfig::from_config(&config);
        assert_eq!(ttl.ttl_for("read_file"), Duration::ZERO);
        assert_eq!(ttl.ttl_for("glob"), Duration::from_secs(5));
        assert_eq!(ttl.ttl_for("grep"), Duration::from_secs(7));
        assert_eq!(ttl.ttl_for("web_search"), Duration::from_secs(900));
        // Tools the section does not name keep their defaults.
        let defaults = ToolTtlConfig::default();
        assert_eq!(ttl.ttl_for("ls"), defaults.ls);
        assert_eq!(ttl.ttl_for("http_get"), defaults.http_get);

        // A zero TTL means the result is never stored.
        let cache = ToolResultCache::new(ttl);
        let key = CacheKey::from_tool("read_file", &serde_json::json!({ "path": "a" }));
        cache.insert_for_tool(key.clone(), "content".to_string());
        assert_eq!(cache.get(&key), None);
    }

    #[test]
    fn cache_hit_returns_same_result() {
        let cache = ToolResultCache::new(ToolTtlConfig::default());
        let key = CacheKey::from_tool("read_file", &serde_json::json!({ "path": "src/main.rs" }));
        cache.insert(
            key.clone(),
            "fn main() {}".to_string(),
            Duration::from_secs(60),
        );
        assert_eq!(cache.get(&key), Some("fn main() {}".to_string()));
    }

    #[tokio::test]
    async fn cache_expires_after_ttl() {
        let cache = ToolResultCache::new(ToolTtlConfig::default());
        let key = CacheKey::from_tool("read_file", &serde_json::json!({ "path": "x" }));
        cache.insert(
            key.clone(),
            "content".to_string(),
            Duration::from_millis(10),
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert!(cache.get(&key).is_none(), "entry must be expired");
    }

    #[test]
    fn write_tool_not_cached() {
        let cfg = ToolTtlConfig::default();
        assert_eq!(cfg.ttl_for("write_file"), Duration::ZERO);
        assert_eq!(cfg.ttl_for("edit_file"), Duration::ZERO);
        assert_eq!(cfg.ttl_for("bash"), Duration::ZERO);
    }

    #[test]
    fn invalidate_matching_drops_selected_tools_and_keeps_others() {
        let cache = ToolResultCache::new(ToolTtlConfig::default());
        let read_key = CacheKey::from_tool("read_file", &serde_json::json!({ "path": "a.rs" }));
        let web_key = CacheKey::from_tool("web_search", &serde_json::json!({ "query": "rust" }));
        cache.insert(read_key.clone(), "old file".into(), Duration::from_secs(60));
        cache.insert(web_key.clone(), "results".into(), Duration::from_secs(60));

        cache.invalidate_matching(|tool| tool == "read_file");

        assert!(
            cache.get(&read_key).is_none(),
            "read_file entry must be dropped after a mutating tool runs"
        );
        assert_eq!(cache.get(&web_key), Some("results".to_string()));
    }

    #[test]
    fn zero_ttl_insert_is_noop() {
        let cache = ToolResultCache::new(ToolTtlConfig::default());
        let key = CacheKey::from_tool("write_file", &serde_json::json!({}));
        cache.insert(key.clone(), "written".to_string(), Duration::ZERO);
        assert!(cache.get(&key).is_none());
    }
}
