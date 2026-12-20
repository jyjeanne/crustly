//! The `[crabrace]` config section.
//!
//! Crustly has no Crabrace client: the section is still read so existing
//! configs load, and none of its settings has an effect.

use serde::{Deserialize, Serialize};

/// The `[crabrace]` section, kept for config compatibility.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrabraceConfig {
    /// Accepted so existing configs load; has no effect.
    #[serde(default = "default_enabled")]
    pub enabled: bool,

    /// Accepted so existing configs load; has no effect beyond the check
    /// that it is not empty while `enabled` is set.
    #[serde(default = "default_base_url")]
    pub base_url: String,

    /// Accepted so existing configs load; has no effect (Crustly has no
    /// provider auto-update).
    #[serde(default = "default_auto_update")]
    pub auto_update: bool,

    /// Accepted so existing configs load; has no effect.
    #[serde(default = "default_update_interval")]
    pub update_interval_seconds: u64,
}

fn default_enabled() -> bool {
    true
}

fn default_base_url() -> String {
    "http://localhost:8080".to_string()
}

fn default_auto_update() -> bool {
    true
}

fn default_update_interval() -> u64 {
    3600 // 1 hour
}

impl Default for CrabraceConfig {
    fn default() -> Self {
        Self {
            enabled: default_enabled(),
            base_url: default_base_url(),
            auto_update: default_auto_update(),
            update_interval_seconds: default_update_interval(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = CrabraceConfig::default();
        assert!(config.enabled);
        assert_eq!(config.base_url, "http://localhost:8080");
        assert!(config.auto_update);
        assert_eq!(config.update_interval_seconds, 3600);
    }
}
