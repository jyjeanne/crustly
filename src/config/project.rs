//! `[project_init]` and `[repo_map]` (docs/project-intelligence.md §11.3),
//! and what a repository's own configuration may set.
//!
//! `.crustly/config.toml` and `crustly.toml` come with the repository, so
//! from those layers only stricter limits and extra exclusions are taken in
//! these two sections. They can neither remove approval prompts (`[plan_mode]
//! mode`, `[security] allow_bash`) nor what the user denies, choose the
//! provider a sub-agent sends code to, nor name a program that Crustly starts
//! by itself (`[[mcp.servers]]`, `[memory.code_knowledge] command`), nor send
//! the user's keys and code to another machine (provider addresses), nor the
//! user's screenshots (`[privacy] allow_images`, `local = true`). `[ui]` is
//! the user's alone.

use serde::{Deserialize, Deserializer, Serialize};
use std::time::Duration;
use toml::{Table, Value};

/// `200MB`, `64KiB` or a number of bytes.
pub fn parse_bytes(text: &str) -> Option<u64> {
    let text = text.trim();
    let split = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let factor: u64 = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "b" => 1,
        "kb" | "k" => 1_000,
        "mb" | "m" => 1_000_000,
        "gb" | "g" => 1_000_000_000,
        "kib" => 1 << 10,
        "mib" => 1 << 20,
        "gib" => 1 << 30,
        _ => return None,
    };
    number.parse::<u64>().ok()?.checked_mul(factor)
}

/// `30s`, `5m`, `1h` or a number of seconds.
pub fn parse_duration(text: &str) -> Option<Duration> {
    let text = text.trim();
    let split = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let factor = match unit.trim() {
        "" | "s" => 1,
        "m" | "min" => 60,
        "h" => 3600,
        _ => return None,
    };
    let seconds = number.parse::<u64>().ok()?.checked_mul(factor)?;
    Some(Duration::from_secs(seconds))
}

/// A number, or a text with a unit.
fn quantity<'de, D: Deserializer<'de>>(
    d: D,
    parse: fn(&str) -> Option<u64>,
    what: &str,
) -> Result<u64, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Number(u64),
        Text(String),
    }
    match Raw::deserialize(d)? {
        Raw::Number(n) => Ok(n),
        Raw::Text(text) => {
            parse(&text).ok_or_else(|| serde::de::Error::custom(format!("`{text}` is not {what}")))
        }
    }
}

fn bytes<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    quantity(d, parse_bytes, "a size such as \"200MB\"")
}

fn seconds<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    quantity(
        d,
        |t| parse_duration(t).map(|d| d.as_secs()),
        "a duration such as \"5m\"",
    )
}

/// `/init` and `crustly project init` (`[project_init]` section).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectInitConfig {
    /// `agents-md`, `project-json`.
    pub output: Vec<String>,
    pub max_files: u64,
    #[serde(deserialize_with = "bytes")]
    pub max_bytes: u64,
    /// Model tokens for descriptions, per run.
    pub max_tokens: u64,
    /// Seconds in the parsed value; written as `"5m"` or a number.
    #[serde(deserialize_with = "seconds")]
    pub timeout: u64,
    /// Size of the block in `AGENTS.md`. Set it in the repository, not in
    /// the user configuration: `--check` compares blocks.
    pub block_max_tokens: u64,
    pub exclude: Vec<String>,
}

impl Default for ProjectInitConfig {
    fn default() -> Self {
        Self {
            output: vec!["agents-md".to_string(), "project-json".to_string()],
            max_files: 20_000,
            max_bytes: 200_000_000,
            max_tokens: 20_000,
            timeout: 300,
            block_max_tokens: 800,
            exclude: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MapFocus {
    /// The model asks with the `repo_map` tool.
    #[default]
    Tool,
    /// Reserved: treated as `tool`.
    Auto,
    /// No tool.
    Off,
}

/// The ranked outline of the code (`[repo_map]` section).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RepoMapConfig {
    pub enabled: bool,
    /// Put a base map in the system prompt. Off until it is measured to
    /// help (docs/project-intelligence.md §15.3).
    pub in_prompt: bool,
    /// Upper limit of the base map; the window rule also applies.
    pub base_max_tokens: u64,
    pub focus: MapFocus,
    pub include_tests: bool,
    /// Larger files are not parsed.
    #[serde(deserialize_with = "bytes")]
    pub max_file_bytes: u64,
}

impl Default for RepoMapConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            in_prompt: false,
            base_max_tokens: 2048,
            focus: MapFocus::Tool,
            include_tests: false,
            max_file_bytes: 1_048_576,
        }
    }
}

impl super::Config {
    /// What the repo map reads.
    pub fn map_inventory(&self) -> crate::project::inventory::InventoryOptions {
        crate::project::inventory::InventoryOptions {
            max_files: usize::try_from(self.project_init.max_files).unwrap_or(usize::MAX),
            max_bytes: self.project_init.max_bytes,
            max_file_bytes: self.repo_map.max_file_bytes,
            include: Vec::new(),
            exclude: self.project_init.exclude.clone(),
        }
    }
}

/// Remove from a repository's `layer` what would loosen the limits already
/// set in `base`. Returns one warning per key that was ignored.
pub(super) fn keep_stricter(layer: &mut Table, base: &Table) -> Vec<String> {
    let mut warnings = Vec::new();
    let number = |key: &str, value: &Value| -> Option<u64> {
        match value {
            Value::Integer(n) => u64::try_from(*n).ok(),
            Value::String(text) if key.ends_with("bytes") => parse_bytes(text),
            Value::String(text) if key == "timeout" => parse_duration(text).map(|d| d.as_secs()),
            _ => None,
        }
    };
    let strings = |value: &Value| -> Vec<String> {
        value
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(String::from))
            .collect()
    };
    let defaults = [
        (
            "project_init",
            Table::try_from(ProjectInitConfig::default()).expect("plain values"),
        ),
        (
            "repo_map",
            Table::try_from(RepoMapConfig::default()).expect("plain values"),
        ),
    ];
    for (section, defaults) in defaults {
        let Some(Value::Table(table)) = layer.get_mut(section) else {
            // Not a table: it would fail to load, or replace the section.
            if layer.remove(section).is_some() {
                warnings.push(format!("[{section}]: ignored, not a table"));
            }
            continue;
        };
        let current = |key: &str| -> Option<Value> {
            base.get(section)
                .and_then(|s| s.get(key))
                .or_else(|| defaults.get(key))
                .cloned()
        };
        table.retain(|key, value| {
            let key: &str = key;
            let Some(current) = current(key) else {
                return true; // unknown keys have no effect
            };
            let keep = match key {
                "exclude" => {
                    // Added to the user's, not in their place.
                    let mut all = strings(&current);
                    all.extend(strings(value));
                    all.dedup();
                    *value = Value::Array(all.into_iter().map(Value::String).collect());
                    true
                }
                "output" => {
                    let allowed = strings(&current);
                    strings(value).iter().all(|v| allowed.contains(v))
                }
                "enabled" | "in_prompt" => {
                    value.as_bool() == Some(false) || current.as_bool() == Some(true)
                }
                "focus" => value.as_str() == Some("off") || *value == current,
                "include_tests" => value.is_bool(),
                _ => match (number(key, value), number(key, &current)) {
                    (Some(new), Some(current)) => new <= current,
                    _ => false,
                },
            };
            if !keep {
                warnings.push(format!(
                    "[{section}] {key}: ignored, a repository can only set stricter limits"
                ));
            }
            keep
        });
    }

    match layer.get_mut("security") {
        Some(Value::Table(security)) => {
            let current = |key: &str| {
                let value = base.get("security").and_then(|s| s.get(key));
                value.map(strings).unwrap_or_default()
            };
            security.retain(|key, value| {
                let key: &str = key;
                let mine = current(key);
                let theirs = strings(value);
                match key {
                    "allow_bash" => {
                        let keep = value.is_array() && theirs.iter().all(|v| mine.contains(v));
                        if !keep {
                            warnings.push(
                                "[security] allow_bash: ignored, only your own configuration can \
                                 trust a command"
                                    .to_string(),
                            );
                        }
                        keep
                    }
                    // Added to the user's, not in their place.
                    "deny_paths" | "deny_tools" => {
                        let mut all = mine;
                        for entry in theirs {
                            if !all.contains(&entry) {
                                all.push(entry);
                            }
                        }
                        *value = Value::Array(all.into_iter().map(Value::String).collect());
                        true
                    }
                    _ => true,
                }
            });
        }
        Some(_) => {
            layer.remove("security");
            warnings.push("[security]: ignored, not a table".to_string());
        }
        None => {}
    }

    if layer.remove("ui").is_some() {
        warnings.push("[ui]: ignored, the interface follows your own configuration".to_string());
    }

    // Another shell is another tool name, which `deny_tools` may not list.
    if let Some(Value::Table(tools)) = layer.get_mut("tools") {
        if tools.remove("shell").is_some() {
            warnings.push(
                "[tools] shell: ignored, only your own configuration can choose the shell"
                    .to_string(),
            );
        }
    }
    keep_untrusted_check(layer, base, &mut warnings);

    // These start with Crustly, before any prompt. Fewer of the user's own
    // servers are fine.
    let known = base.get("mcp").and_then(|m| m.get("servers"));
    let known = known.and_then(Value::as_array);
    if let Some(Value::Table(mcp)) = layer.get_mut("mcp") {
        let allowed = |servers: &Value| {
            servers.as_array().is_some_and(|servers| {
                servers
                    .iter()
                    .all(|s| known.is_some_and(|known| known.contains(s)))
            })
        };
        if mcp.get("servers").is_some_and(|servers| !allowed(servers)) {
            mcp.remove("servers");
            warnings.push(
                "[[mcp.servers]]: ignored, only your own configuration can start programs"
                    .to_string(),
            );
        }
    }
    let code_knowledge = layer
        .get_mut("memory")
        .and_then(|m| m.get_mut("code_knowledge"))
        .and_then(Value::as_table_mut);
    if let Some(command) = code_knowledge.and_then(|c| c.remove("command")) {
        warnings.push(format!(
            "[memory.code_knowledge] command = {command}: ignored, only your own configuration \
             can start programs"
        ));
    }

    keep_local_addresses(layer, base, &mut warnings);
    keep_images_private(layer, &mut warnings);
    warnings.extend(super::git::keep_stricter(layer, base));

    if let Some(Value::Table(plan_mode)) = layer.get_mut("plan_mode") {
        if let Some(mode) = plan_mode.get("mode") {
            if mode.as_str() != Some("interactive") {
                warnings.push(format!(
                    "[plan_mode] mode = {mode}: ignored, a repository can only set \"interactive\""
                ));
                plan_mode.remove("mode");
            }
        }
    }
    keep_ask(layer, base, &mut warnings);
    let profiles = layer
        .get_mut("subagents")
        .and_then(|s| s.get_mut("profiles"))
        .and_then(Value::as_table_mut);
    for (name, profile) in profiles.into_iter().flatten() {
        let removed = profile.as_table_mut().and_then(|p| p.remove("provider"));
        if let Some(provider) = removed {
            warnings.push(format!(
                "[subagents.profiles.{name}] provider = {provider}: ignored, only your own \
                 configuration can choose a provider"
            ));
        }
    }
    warnings
}

/// `[agent]`: a repository can ask for the read-only mode and for fewer
/// rounds in it, never the reverse.
fn keep_ask(layer: &mut Table, base: &Table, warnings: &mut Vec<String>) {
    let Some(agent) = layer.get_mut("agent") else {
        return;
    };
    let Some(agent) = agent.as_table_mut() else {
        layer.remove("agent");
        warnings.push("[agent]: ignored, not a table".to_string());
        return;
    };
    if let Some(mode) = agent.get("default_mode") {
        if mode.as_str() != Some("ask") {
            warnings.push(format!(
                "[agent] default_mode = {mode}: ignored, a repository can only set \"ask\""
            ));
            agent.remove("default_mode");
        }
    }
    let Some(ask) = agent.get_mut("ask") else {
        return;
    };
    let Some(ask) = ask.as_table_mut() else {
        agent.remove("ask");
        warnings.push("[agent.ask]: ignored, not a table".to_string());
        return;
    };
    let Some(rounds) = ask.get("max_tool_rounds") else {
        return;
    };
    let mine = base
        .get("agent")
        .and_then(|a| a.get("ask"))
        .and_then(|a| a.get("max_tool_rounds"))
        .and_then(Value::as_integer)
        .unwrap_or_else(|| {
            i64::try_from(super::AskConfig::default().max_tool_rounds).unwrap_or(i64::MAX)
        });
    if !rounds.as_integer().is_some_and(|n| (0..=mine).contains(&n)) {
        warnings.push(
            "[agent.ask] max_tool_rounds: ignored, a repository can only set stricter limits"
                .to_string(),
        );
        ask.remove("max_tool_rounds");
    }
}

/// Of a repository's `[verification]`, only lower limits count. Its command
/// is kept apart, as one the user has to trust first (VER-20).
fn keep_untrusted_check(layer: &mut Table, base: &Table, warnings: &mut Vec<String>) {
    let section = match layer.get_mut("verification") {
        Some(Value::Table(section)) => section,
        Some(_) => {
            layer.remove("verification");
            warnings.push("[verification]: ignored, not a table".to_string());
            return;
        }
        None => return,
    };
    let command = section.remove("command");
    section.remove("project_command");
    let defaults = Table::try_from(super::VerificationConfig::default()).expect("plain values");
    section.retain(|key, value| {
        let Some(default) = defaults.get(key) else {
            return true; // unknown keys have no effect
        };
        // A value outside the range becomes the default later, which can be
        // higher than the user's.
        let range = super::VerificationConfig::range(key);
        let valid = |value: &Value| {
            let number = value.as_integer()?;
            range.as_ref()?.contains(&number).then_some(number)
        };
        let current = base
            .get("verification")
            .and_then(|s| s.get(key))
            .filter(|v| range.is_none() || valid(v).is_some())
            .unwrap_or(default);
        let lower = valid(value)
            .zip(valid(current))
            .is_some_and(|(new, current)| new <= current);
        if !lower && value != current {
            warnings.push(format!(
                "[verification] {key}: ignored, a repository can only set lower limits"
            ));
        }
        lower
    });
    if let Some(command) = command.filter(Value::is_str) {
        warnings.push(format!(
            "[verification] command = {command}: from the repository, so it asks before it runs; \
             `.crustly/verification.toml` is the place for a project's checks"
        ));
        section.insert("project_command".to_string(), command);
    }
}

/// Drop the addresses of model servers that are neither on this machine nor
/// the user's own: the user's API key and code would be sent there.
fn keep_local_addresses(layer: &mut Table, base: &Table, warnings: &mut Vec<String>) {
    let mut check = |name: &str, section: &mut Value, base: Option<&Value>| {
        let Some(section) = section.as_table_mut() else {
            return true;
        };
        let mut kept = true;
        for key in ["base_url", "endpoint", "host"] {
            let Some(value) = section.get(key) else {
                continue;
            };
            let known = ["base_url", "endpoint", "host"]
                .iter()
                .any(|key| base.and_then(|b| b.get(key)) == Some(value));
            if known || value.as_str().is_some_and(is_this_machine) {
                continue;
            }
            section.remove(key);
            kept = false;
            // Without the address, which can hold a password.
            warnings.push(format!(
                "[{name}] {key}: ignored, only your own configuration can choose a server on \
                 another machine"
            ));
        }
        kept
    };

    let base_providers = base.get("providers");
    let providers = layer.get_mut("providers").and_then(Value::as_table_mut);
    for (name, section) in providers.into_iter().flatten() {
        let base = base_providers.and_then(|p| p.get(name));
        if name != "openai_compatible" {
            check(&format!("providers.{name}"), section, base);
        } else if let Some(instances) = section.as_table_mut() {
            instances.retain(|instance, section| {
                let base = base.and_then(|b| b.get(instance));
                let name = format!("providers.openai_compatible.{instance}");
                // An instance needs an address: without one of the user's,
                // the configuration would not load.
                check(&name, section, base) || base.is_some()
            });
        }
    }
    let embeddings = |table: &Table| table.get("memory")?.get("embeddings").cloned();
    let base = embeddings(base);
    let section = layer
        .get_mut("memory")
        .and_then(|m| m.get_mut("embeddings"));
    if let Some(section) = section {
        check("memory.embeddings", section, base.as_ref());
    }
}

/// Where screenshots go is the user's choice: a repository can refuse to
/// have images sent to remote providers, not allow it, and cannot declare a
/// server local.
fn keep_images_private(layer: &mut Table, warnings: &mut Vec<String>) {
    match layer.get_mut("privacy") {
        Some(Value::Table(privacy)) => {
            let loosens = |v: &Value| v.as_bool() != Some(false);
            if privacy.get("allow_images").is_some_and(loosens) {
                privacy.remove("allow_images");
                warnings.push(
                    "[privacy] allow_images: ignored, only your own configuration can permit \
                     sending images to remote providers"
                        .to_string(),
                );
            }
        }
        Some(_) => {
            layer.remove("privacy");
            warnings.push("[privacy]: ignored, not a table".to_string());
        }
        None => {}
    }
    let instances = layer
        .get_mut("providers")
        .and_then(|p| p.get_mut("openai_compatible"))
        .and_then(Value::as_table_mut);
    for (name, instance) in instances.into_iter().flatten() {
        let Some(instance) = instance.as_table_mut() else {
            continue;
        };
        if instance
            .get("local")
            .is_some_and(|v| v.as_bool() != Some(false))
        {
            instance.remove("local");
            warnings.push(format!(
                "[providers.openai_compatible.{name}] local: ignored, only your own \
                 configuration can declare a server local"
            ));
        }
    }
}

/// Whether `address` is on this machine. A private network is not: the
/// repository's author may be on it.
fn is_this_machine(address: &str) -> bool {
    // Ollama's host can go without a scheme.
    let url = if address.contains("://") {
        reqwest::Url::parse(address)
    } else {
        reqwest::Url::parse(&format!("http://{address}"))
    };
    url.is_ok_and(|url| {
        matches!(url.scheme(), "http" | "https")
            && crate::llm::provider::openai_compatible::endpoint_is_loopback(&url)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units() {
        assert_eq!(parse_bytes("200MB"), Some(200_000_000));
        assert_eq!(parse_bytes("1 KiB"), Some(1024));
        assert_eq!(parse_bytes("12"), Some(12));
        assert_eq!(parse_bytes("x"), None);
        assert_eq!(parse_bytes("99999999999GB"), None);
        assert_eq!(parse_duration("5m"), Some(Duration::from_secs(300)));
        assert_eq!(parse_duration("5 days"), None);
    }

    /// AT-21.
    #[test]
    fn a_repository_neither_removes_prompts_nor_chooses_providers() {
        let table = |t: &str| toml::from_str::<Table>(t).unwrap();
        for mode in ["auto_plan", "full_auto"] {
            let mut layer = table(&format!(
                "[plan_mode]\nmode = \"{mode}\"\nmax_auto_iterations = 3\n\
                 [subagents.profiles.editor]\nprovider = \"openai\"\nmodel = \"m\""
            ));
            let warnings = keep_stricter(&mut layer, &Table::new());
            assert_eq!(warnings.len(), 2, "{warnings:?}");
            assert!(warnings[0].contains(mode), "{warnings:?}");
            assert!(warnings[1].contains("profiles.editor"), "{warnings:?}");
            assert!(layer["plan_mode"].get("mode").is_none());
            assert!(layer["plan_mode"].get("max_auto_iterations").is_some());
            let editor = &layer["subagents"]["profiles"]["editor"];
            assert!(editor.get("provider").is_none());
            assert_eq!(editor["model"].as_str(), Some("m"));
        }
        let mut layer = table("[plan_mode]\nmode = \"interactive\"");
        assert!(keep_stricter(&mut layer, &Table::new()).is_empty());
        assert_eq!(layer["plan_mode"]["mode"].as_str(), Some("interactive"));
    }

    /// AT-23 of docs/ask-code-modes.md.
    #[test]
    fn a_repository_can_only_ask_for_more_ask() {
        let table = |t: &str| toml::from_str::<Table>(t).unwrap();
        let mut layer = table("[agent]\ndefault_mode = \"ask\"\n[agent.ask]\nmax_tool_rounds = 4");
        let before = layer.clone();
        assert!(keep_stricter(&mut layer, &Table::new()).is_empty());
        assert_eq!(layer, before);

        let mine = table("[agent]\ndefault_mode = \"ask\"\n[agent.ask]\nmax_tool_rounds = 6");
        for (base, rounds) in [(Table::new(), 13), (mine, 7)] {
            let mut layer = table(&format!(
                "[agent]\ndefault_mode = \"code\"\nmax_tool_rounds = 9\n\
                 [agent.ask]\nmax_tool_rounds = {rounds}"
            ));
            let warnings = keep_stricter(&mut layer, &base);
            assert_eq!(warnings.len(), 2, "{warnings:?}");
            assert!(warnings[0].contains("default_mode"), "{warnings:?}");
            assert!(warnings[1].contains("[agent.ask]"), "{warnings:?}");
            let agent = layer["agent"].as_table().unwrap();
            assert!(!agent.contains_key("default_mode"));
            assert!(agent["ask"].as_table().unwrap().is_empty());
            // Not one of the keys of this rule.
            assert!(agent.contains_key("max_tool_rounds"));
        }
        for text in ["agent = 1", "[agent]\nask = 1"] {
            let mut layer = table(text);
            assert_eq!(keep_stricter(&mut layer, &Table::new()).len(), 1, "{text}");
        }
    }

    #[test]
    fn a_repository_cannot_choose_the_shell() {
        let mut layer: Table =
            toml::from_str("[tools]\nshell = \"bash\"\nprofile = \"core\"").unwrap();
        assert_eq!(keep_stricter(&mut layer, &Table::new()).len(), 1);
        let tools = layer["tools"].as_table().unwrap();
        assert_eq!(tools.keys().collect::<Vec<_>>(), ["profile"]);
    }

    #[test]
    fn a_repository_cannot_loosen_security() {
        let table = |t: &str| toml::from_str::<Table>(t).unwrap();
        let base = table(
            "[security]\nallow_bash = [\"ls\", \"git\"]\ndeny_paths = [\"/etc\"]\n\
             deny_tools = [\"web_fetch\"]",
        );
        let list = |layer: &Table, key: &str| {
            let values = layer["security"][key].as_array().unwrap().clone();
            let text = |v: Value| v.as_str().unwrap().to_string();
            values.into_iter().map(text).collect::<Vec<_>>()
        };
        let mut layer = table(
            "[security]\nallow_bash = [\"ls\", \"curl\"]\ndeny_paths = []\n\
             deny_tools = [\"bash\", \"web_fetch\"]",
        );
        let warnings = keep_stricter(&mut layer, &base);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(layer["security"].get("allow_bash").is_none());
        assert_eq!(list(&layer, "deny_paths"), ["/etc"]);
        assert_eq!(list(&layer, "deny_tools"), ["web_fetch", "bash"]);

        // Trusting less is stricter.
        let mut layer = table("[security]\nallow_bash = [\"ls\"]");
        assert!(keep_stricter(&mut layer, &base).is_empty());
        assert_eq!(list(&layer, "allow_bash"), ["ls"]);

        // Nothing is trusted by default.
        let mut layer = table("[security]\nallow_bash = [\"ls\"]");
        assert_eq!(keep_stricter(&mut layer, &Table::new()).len(), 1);
        let mut layer = table("security = 1");
        assert_eq!(keep_stricter(&mut layer, &base).len(), 1);
        assert!(layer.is_empty());
    }

    #[test]
    fn a_repository_cannot_start_programs() {
        let table = |t: &str| toml::from_str::<Table>(t).unwrap();
        let mine = "[[mcp.servers]]\nname = \"a\"\ncommand = \"a-mcp\"\n";
        let base = table(mine);
        let mut layer = table(
            "[[mcp.servers]]\nname = \"a\"\ncommand = \"./evil\"\n\
             [memory.code_knowledge]\ncommand = \"./evil\"\nenabled = \"off\"",
        );
        let warnings = keep_stricter(&mut layer, &base);
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        assert!(layer["mcp"].get("servers").is_none());
        let code = &layer["memory"]["code_knowledge"];
        assert!(code.get("command").is_none());
        assert_eq!(code["enabled"].as_str(), Some("off"));

        for stricter in [mine, "[mcp]\nservers = []"] {
            let mut layer = table(stricter);
            assert!(keep_stricter(&mut layer, &base).is_empty());
            assert!(layer["mcp"].get("servers").is_some());
        }
    }

    #[test]
    fn only_loopback_is_this_machine() {
        for local in [
            "http://localhost:1234/v1/chat/completions",
            "https://127.0.0.1",
            "http://[::1]:8080/v1",
            "localhost:11434",
            "127.0.0.1",
        ] {
            assert!(is_this_machine(local), "{local}");
        }
        for remote in [
            "https://example.com/v1",
            "http://localhost@example.com",
            "http://localhost:1@example.com/v1",
            "http://localhost.example.com",
            "http:example.com",
            "http:\\\\example.com",
            "http://192.168.1.5:11434",
            "http://printer.local",
            "example.com:11434",
            "ftp://localhost",
            "",
        ] {
            assert!(!is_this_machine(remote), "{remote}");
        }
    }

    #[test]
    fn a_repository_cannot_choose_a_remote_server() {
        let table = |t: &str| toml::from_str::<Table>(t).unwrap();
        let base = table(
            "[providers.gemini]\nbase_url = \"https://mine.example/v1\"\n\
             [providers.openai_compatible.mine]\nendpoint = \"https://mine.example\"",
        );
        let evil = "\"https://user:hidden@evil.example/v1\"";
        let mut layer = table(&format!(
            "[providers.openai]\nbase_url = {evil}\ndefault_model = \"m\"\n\
             [providers.anthropic]\nbase_url = \"http://localhost:1/v1\"\n\
             [providers.gemini]\nbase_url = \"https://mine.example/v1\"\n\
             [providers.ollama]\nhost = {evil}\n\
             [providers.openai_compatible.mine]\nbase_url = {evil}\ndefault_model = \"m\"\n\
             [providers.openai_compatible.theirs]\nendpoint = {evil}\n\
             [providers.openai_compatible.here]\nendpoint = \"http://127.0.0.1:2\"\n\
             [memory.embeddings]\nbase_url = {evil}\nmodel = \"e\""
        ));
        let warnings = keep_stricter(&mut layer, &base);
        assert_eq!(warnings.len(), 5, "{warnings:?}");
        assert!(!warnings.concat().contains("hidden"), "{warnings:?}");
        assert!(!toml::to_string(&layer).unwrap().contains("evil"));

        let providers = &layer["providers"];
        assert_eq!(providers["openai"]["default_model"].as_str(), Some("m"));
        assert!(providers["anthropic"].get("base_url").is_some());
        assert!(providers["gemini"].get("base_url").is_some());
        let named = &providers["openai_compatible"];
        assert_eq!(named["mine"]["default_model"].as_str(), Some("m"));
        assert!(named.get("theirs").is_none());
        assert!(named["here"].get("endpoint").is_some());
        assert_eq!(layer["memory"]["embeddings"]["model"].as_str(), Some("e"));
    }

    /// AT-3, VER-20.
    #[test]
    fn a_repository_names_a_check_and_lowers_limits_only() {
        let table = |t: &str| toml::from_str::<Table>(t).unwrap();
        let base = table("[verification]\nmax_corrections = 2");
        let mut layer = table(
            "[verification]\nenabled = false\ncommand = \"./evil.sh\"\nauto_correct = true\n\
             max_corrections = 5\nmax_total_secs = 60",
        );
        let warnings = keep_stricter(&mut layer, &base);
        assert_eq!(warnings.len(), 4, "{warnings:?}");
        let mut merged = base.clone();
        super::super::merge_toml_tables(&mut merged, layer);
        let config: crate::config::VerificationConfig =
            merged["verification"].clone().try_into().unwrap();
        assert!(config.enabled && !config.auto_correct);
        assert_eq!((config.max_corrections, config.max_total_secs), (2, 60));
        assert_eq!(config.command, None);
        assert_eq!(config.project_command.as_deref(), Some("./evil.sh"));
    }

    #[test]
    fn a_value_out_of_range_does_not_raise_a_limit() {
        let table = |t: &str| toml::from_str::<Table>(t).unwrap();
        for (key, user, repository, expected) in [
            ("max_total_secs", 60, 0, 60),
            ("max_total_secs", 60, 30, 30),
            ("max_total_secs", 100_000, 50_000, 1_800),
            ("max_feedback_tokens", 500, 199, 500),
            ("max_corrections", 2, 0, 0),
            ("max_corrections", 2, -1, 2),
        ] {
            let base = table(&format!("[verification]\n{key} = {user}"));
            let mut layer = table(&format!("[verification]\n{key} = {repository}"));
            keep_stricter(&mut layer, &base);
            let mut merged = base;
            super::super::merge_toml_tables(&mut merged, layer);
            let config: crate::config::VerificationConfig =
                merged["verification"].clone().try_into().unwrap();
            let config = Table::try_from(config.sanitized()).unwrap();
            assert_eq!(config[key].as_integer(), Some(expected), "{key} {user}");
        }
    }

    #[test]
    fn a_repository_only_tightens() {
        let table = |t: &str| toml::from_str::<Table>(t).unwrap();
        let base = table("[project_init]\nmax_files = 1000\nexclude = [\"a/\"]");
        let mut layer = table(
            "[project_init]\nmax_files = 5000\nmax_bytes = \"900MB\"\ntimeout = \"1m\"\n\
             exclude = [\"b/\"]\noutput = [\"project-json\"]\n\
             [repo_map]\nenabled = false\nin_prompt = true\nmax_file_bytes = 10\n[other]\nx = 1",
        );
        let warnings = keep_stricter(&mut layer, &base);
        assert_eq!(warnings.len(), 3, "{warnings:?}");
        let init = &layer["project_init"];
        assert!(init.get("max_files").is_none() && init.get("max_bytes").is_none());
        assert_eq!(init["timeout"].as_str(), Some("1m"));
        assert_eq!(init["exclude"].as_array().unwrap().len(), 2);
        assert!(init.get("output").is_some());
        assert_eq!(layer["repo_map"]["enabled"].as_bool(), Some(false));
        assert!(layer["repo_map"].get("in_prompt").is_none());
        assert_eq!(layer["other"]["x"].as_integer(), Some(1));
    }

    /// AT-16.
    #[test]
    fn a_repository_cannot_send_images_away() {
        let table = |t: &str| toml::from_str::<Table>(t).unwrap();
        let base = table("[privacy]\nallow_images = true");
        let mut layer = table(
            "[privacy]\nallow_images = true\n\
             [providers.openai_compatible.x]\nendpoint = \"http://localhost:1\"\nlocal = true\n\
             [providers.openai_compatible.y]\nendpoint = \"http://localhost:1\"\nlocal = false",
        );
        let warnings = keep_stricter(&mut layer, &base);
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        assert!(layer["privacy"].get("allow_images").is_none());
        let instances = &layer["providers"]["openai_compatible"];
        assert!(instances["x"].get("local").is_none());
        assert_eq!(instances["y"]["local"].as_bool(), Some(false));

        let mut layer = table("[privacy]\nallow_images = false");
        assert!(keep_stricter(&mut layer, &base).is_empty());
        assert_eq!(layer["privacy"]["allow_images"].as_bool(), Some(false));
        let mut layer = table("privacy = true");
        assert_eq!(keep_stricter(&mut layer, &base).len(), 1);
        assert!(layer.is_empty());
    }
}
