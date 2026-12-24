//! API key resolution, one rule for every provider (ADR 0008).
//!
//! A provider's key is the first non-blank value of:
//!
//! 1. its environment variable(s), e.g. `ANTHROPIC_API_KEY`;
//! 2. its OS keyring entry, written by `crustly keyring set <provider>`
//!    (entry `<provider>_api_key`, service `crustly`);
//! 3. `api_key` in its config section (`config.toml`).
//!
//! Blank values (empty or whitespace only) count as absent, so an exported
//! but empty variable falls through to the keyring instead of sending an
//! empty bearer token. `CRUSTLY_NO_KEYRING=1` skips step 2 (CI, containers,
//! machines without a credential store).
//!
//! Nothing here ever logs or formats a key: logs name the provider and the
//! source only, and [`ResolvedKey`]'s `Debug` is redacted.

use super::secrets::SecretString;
use std::fmt;

/// Environment variable that turns keyring lookups off.
pub const NO_KEYRING_ENV: &str = "CRUSTLY_NO_KEYRING";

/// Where a key came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeySource {
    Environment,
    Keyring,
    ConfigFile,
}

impl KeySource {
    pub fn label(self) -> &'static str {
        match self {
            KeySource::Environment => "environment variable",
            KeySource::Keyring => "OS keyring",
            KeySource::ConfigFile => "config file",
        }
    }
}

impl fmt::Display for KeySource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Where a provider's key may live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeySpec {
    /// The provider's name, for logs.
    pub provider: String,
    /// Environment variables, in order.
    pub env_vars: Vec<String>,
    /// Keyring entry, e.g. `anthropic_api_key`.
    pub keyring_entry: String,
}

impl KeySpec {
    pub fn new(provider: &str, env_vars: &[&str]) -> Self {
        Self {
            provider: provider.to_string(),
            env_vars: env_vars.iter().map(|v| v.to_string()).collect(),
            keyring_entry: keyring_entry(provider),
        }
    }
}

/// The keyring entry `crustly keyring set <provider>` writes.
pub fn keyring_entry(provider: &str) -> String {
    format!("{}_api_key", provider.to_ascii_lowercase())
}

/// The built-in providers that take a key, named by their config section.
/// The keyring entry is the one `crustly keyring set <section>` writes.
pub fn builtin_specs() -> Vec<KeySpec> {
    vec![
        KeySpec::new("anthropic", &["ANTHROPIC_API_KEY"]),
        KeySpec::new("openai", &["OPENAI_API_KEY"]),
        KeySpec::new("gemini", &["GEMINI_API_KEY"]),
        KeySpec::new("azure", &["AZURE_OPENAI_KEY"]),
        KeySpec::new("qwen", &["DASHSCOPE_API_KEY"]),
    ]
}

/// A resolved key. Its `Debug` never shows the value.
#[derive(Clone, PartialEq, Eq)]
pub struct ResolvedKey {
    value: String,
    pub source: KeySource,
    /// The variable or keyring entry it was read from; `api_key` for the
    /// config file.
    pub origin: String,
}

impl ResolvedKey {
    /// The key itself. Never log it.
    pub fn expose(&self) -> &str {
        &self.value
    }

    pub fn into_value(self) -> String {
        self.value
    }

    pub fn into_secret(self) -> SecretString {
        SecretString::new(self.value)
    }

    /// Where the key came from, without the key.
    pub fn provenance(&self) -> KeyProvenance {
        KeyProvenance {
            source: self.source,
            origin: self.origin.clone(),
        }
    }

    /// `environment variable ANTHROPIC_API_KEY`, `OS keyring entry
    /// anthropic_api_key`, `config file`.
    pub fn describe(&self) -> String {
        self.provenance().describe()
    }
}

/// Where a key came from, kept after loading without the key itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyProvenance {
    pub source: KeySource,
    pub origin: String,
}

impl KeyProvenance {
    pub fn describe(&self) -> String {
        match self.source {
            KeySource::Environment => format!("environment variable {}", self.origin),
            KeySource::Keyring => format!("OS keyring entry {}", self.origin),
            KeySource::ConfigFile => "config file".to_string(),
        }
    }
}

impl fmt::Debug for ResolvedKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResolvedKey")
            .field("value", &"[REDACTED]")
            .field("source", &self.source)
            .field("origin", &self.origin)
            .finish()
    }
}

/// The two lookups resolution needs, injectable for tests.
pub trait KeyLookup {
    fn env(&self, var: &str) -> Option<String>;
    fn keyring(&self, entry: &str) -> Option<String>;
}

/// The process environment and the OS keyring (unless `CRUSTLY_NO_KEYRING`
/// is set to anything but `0`/`false`/empty).
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemLookup;

impl SystemLookup {
    pub fn keyring_enabled(&self) -> bool {
        keyring_enabled_from(std::env::var(NO_KEYRING_ENV).ok().as_deref())
    }
}

fn keyring_enabled_from(value: Option<&str>) -> bool {
    match value.map(|v| v.trim().to_ascii_lowercase()) {
        None => true,
        Some(v) => v.is_empty() || v == "0" || v == "false",
    }
}

impl KeyLookup for SystemLookup {
    fn env(&self, var: &str) -> Option<String> {
        std::env::var(var).ok()
    }

    fn keyring(&self, entry: &str) -> Option<String> {
        if !self.keyring_enabled() {
            return None;
        }
        SecretString::from_keyring_optional(entry).map(|s| s.expose_secret().to_string())
    }
}

fn present(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// The key of `spec`: environment, then keyring, then `config_value`.
/// Logs the source (never the value) at debug level, and at info level when
/// a keyring entry takes precedence over a key in the config file, the case
/// whose behaviour changed with ADR 0008.
pub fn resolve(
    spec: &KeySpec,
    config_value: Option<&str>,
    lookup: &dyn KeyLookup,
) -> Option<ResolvedKey> {
    let config_value = present(config_value.map(str::to_string));
    let resolved = resolve_quiet(spec, config_value.clone(), lookup);
    match &resolved {
        Some(key) => {
            tracing::debug!(
                provider = %spec.provider,
                "API key from {}",
                key.describe()
            );
            if key.source == KeySource::Keyring && config_value.is_some() {
                tracing::info!(
                    provider = %spec.provider,
                    "the OS keyring entry {} takes precedence over api_key in the config file",
                    key.origin
                );
            }
        }
        None => tracing::debug!(provider = %spec.provider, "no API key configured"),
    }
    resolved
}

fn resolve_quiet(
    spec: &KeySpec,
    config_value: Option<String>,
    lookup: &dyn KeyLookup,
) -> Option<ResolvedKey> {
    for var in &spec.env_vars {
        if let Some(value) = present(lookup.env(var)) {
            return Some(ResolvedKey {
                value,
                source: KeySource::Environment,
                origin: var.clone(),
            });
        }
    }
    if let Some(value) = present(lookup.keyring(&spec.keyring_entry)) {
        return Some(ResolvedKey {
            value,
            source: KeySource::Keyring,
            origin: spec.keyring_entry.clone(),
        });
    }
    config_value.map(|value| ResolvedKey {
        value,
        source: KeySource::ConfigFile,
        origin: "api_key".to_string(),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    /// A fake environment and keyring.
    #[derive(Default)]
    pub(crate) struct FakeLookup {
        pub env: HashMap<String, String>,
        pub keyring: HashMap<String, String>,
        pub keyring_reads: Mutex<Vec<String>>,
    }

    impl FakeLookup {
        pub fn with_env(mut self, var: &str, value: &str) -> Self {
            self.env.insert(var.into(), value.into());
            self
        }
        pub fn with_keyring(mut self, entry: &str, value: &str) -> Self {
            self.keyring.insert(entry.into(), value.into());
            self
        }
    }

    impl KeyLookup for FakeLookup {
        fn env(&self, var: &str) -> Option<String> {
            self.env.get(var).cloned()
        }
        fn keyring(&self, entry: &str) -> Option<String> {
            self.keyring_reads.lock().unwrap().push(entry.to_string());
            self.keyring.get(entry).cloned()
        }
    }

    // Built at runtime: no key-shaped literal in the source.
    fn key(tag: &str) -> String {
        format!("{}-{}-{}", "test", tag, "0123456789abcdef")
    }

    fn spec() -> KeySpec {
        KeySpec::new("anthropic", &["ANTHROPIC_API_KEY"])
    }

    fn source(env: bool, keyring: bool, config: bool) -> Option<(String, KeySource)> {
        let mut lookup = FakeLookup::default();
        if env {
            lookup = lookup.with_env("ANTHROPIC_API_KEY", &key("env"));
        }
        if keyring {
            lookup = lookup.with_keyring("anthropic_api_key", &key("keyring"));
        }
        let config_value = config.then(|| key("config"));
        resolve(&spec(), config_value.as_deref(), &lookup)
            .map(|k| (k.expose().to_string(), k.source))
    }

    /// All eight combinations of the three sources.
    #[test]
    fn precedence_over_every_combination() {
        use KeySource::*;
        type Case = (bool, bool, bool, Option<(&'static str, KeySource)>);
        let cases: [Case; 8] = [
            (false, false, false, None),
            (false, false, true, Some(("config", ConfigFile))),
            (false, true, false, Some(("keyring", Keyring))),
            (false, true, true, Some(("keyring", Keyring))),
            (true, false, false, Some(("env", Environment))),
            (true, false, true, Some(("env", Environment))),
            (true, true, false, Some(("env", Environment))),
            (true, true, true, Some(("env", Environment))),
        ];
        for (env, keyring, config, expected) in cases {
            let expected = expected.map(|(tag, s)| (key(tag), s));
            assert_eq!(
                source(env, keyring, config),
                expected,
                "env={env} keyring={keyring} config={config}"
            );
        }
    }

    /// Empty and whitespace-only values are absent at every level.
    #[test]
    fn blank_values_fall_through() {
        for blank in ["", "   ", "\t\n"] {
            let lookup = FakeLookup::default()
                .with_env("ANTHROPIC_API_KEY", blank)
                .with_keyring("anthropic_api_key", &key("keyring"));
            let k = resolve(&spec(), Some(&key("config")), &lookup).unwrap();
            assert_eq!(k.source, KeySource::Keyring, "env {blank:?}");

            let lookup = FakeLookup::default().with_keyring("anthropic_api_key", blank);
            let k = resolve(&spec(), Some(&key("config")), &lookup).unwrap();
            assert_eq!(k.source, KeySource::ConfigFile, "keyring {blank:?}");

            let lookup = FakeLookup::default()
                .with_env("ANTHROPIC_API_KEY", blank)
                .with_keyring("anthropic_api_key", blank);
            assert_eq!(
                resolve(&spec(), Some(blank), &lookup),
                None,
                "all {blank:?}"
            );
        }
    }

    #[test]
    fn values_are_trimmed() {
        let lookup =
            FakeLookup::default().with_env("ANTHROPIC_API_KEY", &format!("  {}\n", key("env")));
        assert_eq!(
            resolve(&spec(), None, &lookup).unwrap().expose(),
            key("env")
        );
    }

    #[test]
    fn missing_everywhere_is_none() {
        assert_eq!(resolve(&spec(), None, &FakeLookup::default()), None);
    }

    /// The first variable that holds a value wins.
    #[test]
    fn several_env_vars_are_tried_in_order() {
        let spec = KeySpec::new("strata", &["FIRST_KEY", "SECOND_KEY"]);
        let lookup = FakeLookup::default()
            .with_env("FIRST_KEY", " ")
            .with_env("SECOND_KEY", &key("second"));
        let k = resolve(&spec, None, &lookup).unwrap();
        assert_eq!(
            (k.expose(), k.origin.as_str()),
            (key("second").as_str(), "SECOND_KEY")
        );
    }

    /// The environment wins without the keyring being read.
    #[test]
    fn the_keyring_is_not_read_when_the_environment_answers() {
        let lookup = FakeLookup::default()
            .with_env("ANTHROPIC_API_KEY", &key("env"))
            .with_keyring("anthropic_api_key", &key("keyring"));
        resolve(&spec(), None, &lookup);
        assert!(lookup.keyring_reads.lock().unwrap().is_empty());
    }

    #[test]
    fn builtin_entries_match_keyring_set() {
        let entries: Vec<_> = builtin_specs()
            .into_iter()
            .map(|s| s.keyring_entry)
            .collect();
        assert_eq!(
            entries,
            [
                "anthropic_api_key",
                "openai_api_key",
                "gemini_api_key",
                "azure_api_key",
                "qwen_api_key"
            ]
        );
        assert_eq!(keyring_entry("Strata"), "strata_api_key");
    }

    #[test]
    fn no_keyring_switch() {
        assert!(keyring_enabled_from(None));
        assert!(keyring_enabled_from(Some("")));
        assert!(keyring_enabled_from(Some("0")));
        assert!(keyring_enabled_from(Some("false")));
        assert!(!keyring_enabled_from(Some("1")));
        assert!(!keyring_enabled_from(Some("true")));
    }

    /// A writer that keeps everything the subscriber prints.
    #[derive(Clone, Default)]
    pub(crate) struct Captured(pub Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Captured {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Captured {
        type Writer = Captured;
        fn make_writer(&'a self) -> Self::Writer {
            self.clone()
        }
    }

    /// Run `f` with every trace event captured; return what was logged.
    pub(crate) fn capture_logs(f: impl FnOnce()) -> String {
        let captured = Captured::default();
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .with_writer(captured.clone())
            .with_ansi(false)
            .finish();
        // With a single subscriber alive, a log line first reached by another
        // test's thread is switched off for good, for this one too.
        let _second = tracing::Dispatch::new(tracing_subscriber::registry());
        tracing::subscriber::with_default(subscriber, f);
        let bytes = captured.0.lock().unwrap().clone();
        String::from_utf8(bytes).unwrap()
    }

    /// A log line is captured even when a thread with no subscriber, such as
    /// another test's, reaches it first.
    #[test]
    fn capture_survives_another_thread_logging_first() {
        fn log_line() {
            tracing::debug!("reached");
        }
        let logs = capture_logs(|| {
            std::thread::spawn(log_line).join().unwrap();
            log_line();
        });
        assert_eq!(logs.matches("reached").count(), 1, "{logs}");
    }

    /// Logs name the source, never the key, from every source.
    #[test]
    fn keys_never_reach_the_logs() {
        let lookups = [
            FakeLookup::default().with_env("ANTHROPIC_API_KEY", &key("env")),
            FakeLookup::default().with_keyring("anthropic_api_key", &key("keyring")),
            FakeLookup::default(),
        ];
        for lookup in lookups {
            let logs = capture_logs(|| {
                let k = resolve(&spec(), Some(&key("config")), &lookup).unwrap();
                tracing::debug!("{:?}", k);
            });
            assert!(logs.contains("API key from"), "{logs}");
            for tag in ["env", "keyring", "config"] {
                assert!(!logs.contains(&key(tag)), "key leaked: {logs}");
            }
        }
        // The migration case is announced, without the key.
        let lookup = FakeLookup::default().with_keyring("anthropic_api_key", &key("keyring"));
        let logs = capture_logs(|| {
            resolve(&spec(), Some(&key("config")), &lookup);
        });
        assert!(logs.contains("takes precedence over api_key"), "{logs}");
    }

    #[test]
    fn debug_and_describe_are_redacted() {
        let lookup = FakeLookup::default().with_keyring("anthropic_api_key", &key("keyring"));
        let k = resolve(&spec(), None, &lookup).unwrap();
        assert!(!format!("{k:?}").contains(&key("keyring")));
        assert_eq!(k.describe(), "OS keyring entry anthropic_api_key");
    }
}
