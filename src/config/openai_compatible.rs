//! Named OpenAI-compatible endpoints (`[providers.openai_compatible.<name>]`).
//!
//! `[providers.openai]` holds one endpoint, so pointing it at a local runtime
//! (Strata, LM Studio, vLLM...) replaced a cloud OpenAI configuration. A named
//! instance lives next to it instead: `[providers.openai]` keeps its meaning,
//! and the instance is selected with `[providers] primary = "<name>"` or by
//! being the only one enabled. See `docs/guides/STRATA_GUIDE.md`.

use serde::{Deserialize, Deserializer, Serialize};

/// Names an instance may not take: they already name a built-in provider in
/// `[providers] primary` and `[fallback] provider`.
pub const RESERVED_INSTANCE_NAMES: &[&str] = &[
    "anthropic",
    "openai",
    "gemini",
    "azure",
    "qwen",
    "ollama",
    "llama_cpp",
    "llamacpp",
    "bedrock",
    "vertex",
    "openai_compatible",
];

/// One named OpenAI-compatible endpoint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenAICompatibleConfig {
    /// Whether the instance can be selected.
    #[serde(default = "default_true")]
    pub enabled: bool,

    /// `http://host:port`, `http://host:port/v1` or the full
    /// `…/v1/chat/completions` endpoint; all resolve to the same URL.
    #[serde(alias = "base_url")]
    pub endpoint: String,

    /// Model label sent as `model`. Some runtimes (Strata) ignore it and
    /// serve whatever model is loaded. Defaults to the instance name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,

    /// API key, used only when neither the keyring entry `<name>_api_key`
    /// nor the environment variable holds one. Omit for a server without
    /// authentication.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,

    /// Environment variable holding the key. Default: `<NAME>_API_KEY`
    /// (e.g. `STRATA_API_KEY`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key_env: Option<String>,

    /// Context window in tokens. Default: discovered from the server, else
    /// a conservative 8,192.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u32>,

    /// Ask the server for its context size at start-up (`GET /props`,
    /// `GET /v1/models`), in the background. A configured `context_window`
    /// larger than the reported one is clamped with a warning.
    #[serde(default = "default_true")]
    pub discover: bool,

    /// Whether the endpoint runs on this machine or a trusted network.
    /// Default: derived from the host (loopback, private addresses,
    /// `localhost`, `host.docker.internal`, `*.local`). Decides whether a
    /// `[fallback]` to a cloud provider deserves a warning, and whether
    /// images can be sent here. A repository's configuration cannot set
    /// `true`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local: Option<bool>,

    /// `vision` and `image_tokens`, about the images of a message.
    #[serde(flatten)]
    pub images: super::ImageSettings,

    #[serde(default)]
    pub timeouts: OpenAICompatibleTimeouts,
}

/// Timeouts of one instance, in seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenAICompatibleTimeouts {
    /// TCP and TLS establishment.
    #[serde(default = "default_connect_seconds")]
    pub connect_seconds: u64,

    /// Wait for the response headers. For a non-streaming request most
    /// local servers send them only once the whole reply is generated, so
    /// this also bounds prompt reading plus generation.
    #[serde(default = "default_headers_seconds")]
    pub response_headers_seconds: u64,

    /// Longest gap between two pieces of a streamed reply. Keep-alive
    /// comments count as activity.
    #[serde(default = "default_idle_seconds")]
    pub stream_idle_seconds: u64,

    /// Deadline for the whole request. `"none"`, `0` or omitted: none.
    #[serde(
        default,
        deserialize_with = "deserialize_optional_seconds",
        skip_serializing_if = "Option::is_none"
    )]
    pub request_seconds: Option<u64>,
}

impl Default for OpenAICompatibleTimeouts {
    fn default() -> Self {
        Self {
            connect_seconds: default_connect_seconds(),
            response_headers_seconds: default_headers_seconds(),
            stream_idle_seconds: default_idle_seconds(),
            request_seconds: None,
        }
    }
}

impl OpenAICompatibleConfig {
    /// Problems that make the instance unusable, for `Config::validate`.
    pub fn validate(&self, name: &str) -> Result<(), String> {
        if !is_valid_instance_name(name) {
            return Err(format!(
                "[providers.openai_compatible.{name}]: names use letters, digits, '_' and '-'"
            ));
        }
        let key = name.to_ascii_lowercase().replace('-', "_");
        if RESERVED_INSTANCE_NAMES.contains(&key.as_str()) {
            return Err(format!(
                "[providers.openai_compatible.{name}]: '{name}' already names a built-in \
                 provider; choose another name"
            ));
        }
        crate::llm::provider::openai_compatible::normalize_chat_endpoint(&self.endpoint)
            .map_err(|e| format!("[providers.openai_compatible.{name}] endpoint: {e}"))?;
        let t = &self.timeouts;
        for (field, value) in [
            ("connect_seconds", t.connect_seconds),
            ("response_headers_seconds", t.response_headers_seconds),
            ("stream_idle_seconds", t.stream_idle_seconds),
        ] {
            if value == 0 {
                return Err(format!(
                    "[providers.openai_compatible.{name}.timeouts] {field} must be at least 1"
                ));
            }
        }
        if self.context_window == Some(0) {
            return Err(format!(
                "[providers.openai_compatible.{name}] context_window must be positive"
            ));
        }
        Ok(())
    }

    /// The model label sent with each request.
    pub fn model_label(&self, name: &str) -> String {
        self.default_model
            .clone()
            .filter(|m| !m.trim().is_empty())
            .unwrap_or_else(|| name.to_string())
    }
}

fn is_valid_instance_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn default_true() -> bool {
    true
}
fn default_connect_seconds() -> u64 {
    10
}
fn default_headers_seconds() -> u64 {
    300
}
fn default_idle_seconds() -> u64 {
    120
}

/// `request_seconds`: an integer, `0` or `"none"` (no deadline).
fn deserialize_optional_seconds<'de, D>(deserializer: D) -> Result<Option<u64>, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Seconds {
        Number(u64),
        Text(String),
    }
    match Option::<Seconds>::deserialize(deserializer)? {
        None | Some(Seconds::Number(0)) => Ok(None),
        Some(Seconds::Number(n)) => Ok(Some(n)),
        Some(Seconds::Text(s)) if s.trim().eq_ignore_ascii_case("none") => Ok(None),
        Some(Seconds::Text(s)) => Err(serde::de::Error::custom(format!(
            "request_seconds must be a number of seconds or \"none\", got \"{s}\""
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(toml_text: &str) -> Result<OpenAICompatibleConfig, toml::de::Error> {
        toml::from_str(toml_text)
    }

    /// UT-07: defaults, `"none"`, `0`, and invalid values.
    #[test]
    fn timeouts_default_and_accept_none() {
        let cfg = parse("endpoint = \"http://127.0.0.1:8080/v1\"").unwrap();
        assert_eq!(cfg.timeouts, OpenAICompatibleTimeouts::default());
        assert_eq!(cfg.timeouts.connect_seconds, 10);
        assert_eq!(cfg.timeouts.response_headers_seconds, 300);
        assert_eq!(cfg.timeouts.stream_idle_seconds, 120);
        assert!(cfg.enabled && cfg.discover);

        for value in ["\"none\"", "\"NONE\"", "0"] {
            let cfg = parse(&format!(
                "endpoint = \"http://h:1\"\n[timeouts]\nrequest_seconds = {value}\n"
            ))
            .unwrap();
            assert_eq!(cfg.timeouts.request_seconds, None, "{value}");
        }
        let cfg = parse("endpoint = \"http://h:1\"\n[timeouts]\nrequest_seconds = 600\n").unwrap();
        assert_eq!(cfg.timeouts.request_seconds, Some(600));

        assert!(
            parse("endpoint = \"http://h:1\"\n[timeouts]\nrequest_seconds = \"soon\"\n").is_err()
        );
        assert!(parse("endpoint = \"http://h:1\"\n[timeouts]\nconnect_seconds = -1\n").is_err());

        let zero =
            parse("endpoint = \"http://h:1\"\n[timeouts]\nstream_idle_seconds = 0\n").unwrap();
        assert!(zero.validate("strata").is_err());
    }

    #[test]
    fn base_url_is_accepted_as_an_alias_of_endpoint() {
        let cfg = parse("base_url = \"http://127.0.0.1:8080\"").unwrap();
        assert_eq!(cfg.endpoint, "http://127.0.0.1:8080");
    }

    #[test]
    fn validation_rejects_bad_names_and_endpoints() {
        let cfg = parse("endpoint = \"http://127.0.0.1:8080/v1\"").unwrap();
        assert!(cfg.validate("strata").is_ok());
        assert!(cfg.validate("my-strata_2").is_ok());
        assert!(cfg.validate("openai").is_err());
        assert!(cfg.validate("llama-cpp").is_err());
        assert!(cfg.validate("bad name").is_err());

        let bad = parse("endpoint = \"ftp://127.0.0.1:8080\"").unwrap();
        assert!(bad.validate("strata").is_err());
        let anthropic_form = parse("endpoint = \"http://127.0.0.1:8080/v1/messages\"").unwrap();
        assert!(anthropic_form.validate("strata").is_err());
    }

    #[test]
    fn model_label_defaults_to_the_instance_name() {
        let cfg = parse("endpoint = \"http://h:1\"").unwrap();
        assert_eq!(cfg.model_label("strata"), "strata");
        let cfg = parse("endpoint = \"http://h:1\"\ndefault_model = \"qwen\"").unwrap();
        assert_eq!(cfg.model_label("strata"), "qwen");
    }
}
