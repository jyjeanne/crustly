//! `[git]`: checkpoints, undo and commits (docs/git-checkpoints.md §9).
//!
//! There is deliberately no key to turn off the confirmation of destructive
//! operations, and none for a commit trailer.

use super::project::{parse_bytes, parse_duration};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use toml::{Table, Value};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GitConfig {
    pub enabled: bool,
    pub checkpoint: CheckpointConfig,
    pub commit: CommitConfig,
    pub safety: GitSafetyConfig,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CheckpointConfig {
    pub enabled: bool,
    /// Checkpoints kept per working tree.
    pub max_count: u64,
    pub max_age_days: u64,
    /// Larger untracked files are not captured. Bytes; written as `"10MB"`.
    pub max_untracked_file: u64,
    /// Nor are more than this many bytes in total.
    pub max_total: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CommitMode {
    /// `/git commit` is available.
    Manual,
    /// ... and mentioned after a task that changed files.
    #[default]
    Offer,
    /// Commit by itself what was verified and is only Crustly's.
    Auto,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CommitConfig {
    pub mode: CommitMode,
    /// Let messages have a body.
    pub include_body: bool,
    /// Commit types allowed besides the usual ones.
    pub extra_types: Vec<String>,
    /// Seconds; written as `"5m"`.
    pub hook_timeout: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ForcedPush {
    #[default]
    Block,
    /// Each one asks.
    Ask,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GitSafetyConfig {
    pub forced_push: ForcedPush,
}

impl Default for GitConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            checkpoint: CheckpointConfig::default(),
            commit: CommitConfig::default(),
            safety: GitSafetyConfig::default(),
        }
    }
}

impl Default for CheckpointConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_count: 50,
            max_age_days: 14,
            max_untracked_file: 10_000_000,
            max_total: 200_000_000,
        }
    }
}

impl Default for CommitConfig {
    fn default() -> Self {
        Self {
            mode: CommitMode::default(),
            include_body: true,
            extra_types: Vec::new(),
            hook_timeout: 300,
        }
    }
}

impl GitConfig {
    pub fn checkpoints_enabled(&self) -> bool {
        self.enabled && self.checkpoint.enabled
    }
}

impl CommitConfig {
    pub fn hook_timeout(&self) -> Duration {
        Duration::from_secs(self.hook_timeout)
    }
}

const KEYS: &[(&str, &[&str])] = &[
    ("", &["enabled"]),
    (
        "checkpoint",
        &[
            "enabled",
            "max_count",
            "max_age_days",
            "max_untracked_file",
            "max_total",
        ],
    ),
    (
        "commit",
        &["mode", "include_body", "extra_types", "hook_timeout"],
    ),
    ("safety", &["forced_push"]),
];

fn shown(section: &str, key: &str) -> String {
    if section.is_empty() {
        format!("[git] {key}")
    } else {
        format!("[git.{section}] {key}")
    }
}

/// `value` in the form the structs read, `None` when it is not valid.
fn checked(key: &str, value: &Value) -> Option<Value> {
    let positive = |n: u64| i64::try_from(n).ok().filter(|n| *n > 0).map(Value::Integer);
    let integer = || value.as_integer().and_then(|n| u64::try_from(n).ok());
    match key {
        "enabled" | "include_body" => value.as_bool().map(Value::Boolean),
        "max_count" | "max_age_days" => positive(integer()?),
        "max_untracked_file" | "max_total" => {
            positive(integer().or_else(|| parse_bytes(value.as_str()?))?)
        }
        "hook_timeout" => {
            let text = || Some(parse_duration(value.as_str()?)?.as_secs());
            positive(integer().or_else(text)?)
        }
        "mode" => matches!(value.as_str()?, "manual" | "offer" | "auto").then(|| value.clone()),
        "forced_push" => matches!(value.as_str()?, "block" | "ask").then(|| value.clone()),
        "extra_types" => value
            .as_array()?
            .iter()
            .all(|t| {
                t.as_str().is_some_and(|t| {
                    !t.is_empty() && t.chars().all(|c| c.is_ascii_lowercase() || c == '-')
                })
            })
            .then(|| value.clone()),
        _ => Some(value.clone()),
    }
}

/// Visit each `(section, key)` of `[git]`; the visitor returns the warning
/// for a key to drop. Anything that is not a table where one is expected is
/// dropped too.
fn each_key(
    root: &mut Table,
    mut visit: impl FnMut(&str, &str, &mut Value) -> Option<String>,
) -> Vec<String> {
    let mut warnings = Vec::new();
    let Some(git) = root.get_mut("git") else {
        return warnings;
    };
    let Some(git) = git.as_table_mut() else {
        root.remove("git");
        return vec!["[git]: ignored, not a table".to_string()];
    };
    for (section, keys) in KEYS {
        let table = if section.is_empty() {
            &mut *git
        } else {
            match git.get_mut(*section).map(Value::as_table_mut) {
                None => continue,
                Some(Some(table)) => table,
                Some(None) => {
                    git.remove(*section);
                    warnings.push(format!("[git.{section}]: ignored, not a table"));
                    continue;
                }
            }
        };
        table.retain(|key, value| {
            if !keys.iter().any(|k| *k == key) {
                return true;
            }
            match visit(section, key, value) {
                Some(warning) => {
                    warnings.push(warning);
                    false
                }
                None => true,
            }
        });
    }
    warnings
}

/// Drop invalid values, so that their defaults apply, and write sizes and
/// durations as numbers.
pub(super) fn sanitize(root: &mut Table) -> Vec<String> {
    each_key(root, |section, key, value| match checked(key, value) {
        Some(valid) => {
            *value = valid;
            None
        }
        None => Some(format!(
            "{} = {value}: not valid, the default is used",
            shown(section, key)
        )),
    })
}

/// Drop from a repository's `layer` what would take protection away from the
/// user (GIT-62).
pub(super) fn keep_stricter(layer: &mut Table, base: &Table) -> Vec<String> {
    let defaults = Table::try_from(GitConfig::default()).expect("plain values");
    each_key(layer, |section, key, value| {
        let find = |git: &Table| {
            let table = if section.is_empty() {
                Some(git)
            } else {
                git.get(section).and_then(Value::as_table)
            };
            table.and_then(|t| t.get(key)).cloned()
        };
        let mine = base.get("git").and_then(Value::as_table).and_then(find);
        let mine = mine.and_then(|v| checked(key, &v)).or(find(&defaults))?;
        let Some(theirs) = checked(key, value) else {
            return Some(format!(
                "{} = {value}: ignored, not valid",
                shown(section, key)
            ));
        };
        let rank = |v: &Value| {
            let modes = ["manual", "offer", "auto"];
            modes.iter().position(|m| v.as_str() == Some(m))
        };
        let (allowed, only) = match key {
            "mode" => (rank(&theirs) <= rank(&mine), "only lower it"),
            "hook_timeout" => (theirs.as_integer() <= mine.as_integer(), "only shorten it"),
            "forced_push" => (theirs.as_str() == Some("block"), "only set it to \"block\""),
            "extra_types" | "include_body" => (true, ""),
            _ => (theirs == mine, "not change it"),
        };
        (!allowed).then(|| {
            format!(
                "{} = {value}: ignored, a repository can {only}",
                shown(section, key)
            )
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(text: &str) -> Table {
        toml::from_str(text).unwrap()
    }

    fn read(mut root: Table) -> (GitConfig, Vec<String>) {
        let warnings = sanitize(&mut root);
        let git = root.remove("git").unwrap_or(Value::Table(Table::new()));
        (git.try_into().unwrap(), warnings)
    }

    #[test]
    fn units_and_invalid_values() {
        assert_eq!(read(Table::new()).0, GitConfig::default());
        let (config, warnings) = read(table(
            "[git.checkpoint]\nmax_untracked_file = \"1MB\"\nmax_total = 5\nmax_count = -1\n\
             [git.commit]\nhook_timeout = \"1m\"\nmode = \"always\"\nextra_types = [\"wip\"]\n\
             [git.safety]\nforced_push = \"ask\"",
        ));
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        assert_eq!(config.checkpoint.max_untracked_file, 1_000_000);
        assert_eq!(config.checkpoint.max_total, 5);
        assert_eq!(config.checkpoint.max_count, 50);
        assert_eq!(config.commit.hook_timeout, 60);
        assert_eq!(config.commit.mode, CommitMode::Offer);
        assert_eq!(config.commit.extra_types, ["wip"]);
        assert_eq!(config.safety.forced_push, ForcedPush::Ask);
        assert_eq!(read(table("git = 1")).0, GitConfig::default());
        assert_eq!(read(table("[git]\ncommit = 1")).1.len(), 1);
    }

    /// AT-38, AT-52.
    #[test]
    fn a_repository_cannot_take_protection_away() {
        let loose = "[git]\nenabled = false\n[git.checkpoint]\nenabled = false\nmax_count = 1\n\
                     max_total = \"900MB\"\n[git.commit]\nmode = \"auto\"\nhook_timeout = \"1h\"\n\
                     [git.safety]\nforced_push = \"ask\"";
        let mut layer = table(loose);
        let warnings = keep_stricter(&mut layer, &Table::new());
        assert_eq!(warnings.len(), 7, "{warnings:?}");
        assert_eq!(read(layer).0, GitConfig::default());

        let strict = "[git.commit]\nmode = \"manual\"\nhook_timeout = 10\ninclude_body = false\n\
                      extra_types = [\"wip\"]\n[git.safety]\nforced_push = \"block\"";
        let mut layer = table(strict);
        let user = table("[git.commit]\nmode = \"auto\"\n[git.safety]\nforced_push = \"ask\"");
        assert!(keep_stricter(&mut layer, &user).is_empty());
        let (config, _) = read(layer);
        assert_eq!(config.commit.mode, CommitMode::Manual);
        assert_eq!(config.commit.hook_timeout, 10);
        let mut layer = table("[git.commit]\nmode = \"auto\"");
        assert!(keep_stricter(&mut layer, &user).is_empty());
    }
}
