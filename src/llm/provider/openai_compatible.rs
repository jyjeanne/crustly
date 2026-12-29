//! Named OpenAI-compatible endpoints: the parts that do not depend on a
//! running request.
//!
//! A named instance (`[providers.openai_compatible.<name>]`, for example a
//! local Strata server) is served by [`super::OpenAIProvider`] in its strict
//! mode; there is no separate inference path. This module holds what that
//! mode needs around the request: endpoint normalization and validation,
//! locality, timeouts, API-key resolution, sanitizing server messages,
//! context-size discovery and the connection diagnostic
//! (`crustly openai-compatible doctor`).
//!
//! Design and the spec review it follows: `docs/guides/STRATA_GUIDE.md`,
//! `docs/development/STRATA_SPEC_V1.5_REVIEW.md`, ADR 0007.

use crate::config::{OpenAICompatibleConfig, OpenAICompatibleTimeouts};
use crate::llm::provider::capability::{Cap, Capabilities};
use crate::llm::provider::vision_probe::VisionProbe;
use regex::Regex;
use reqwest::Url;
use serde_json::Value;
use std::net::IpAddr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::LazyLock;
use std::time::Duration;

/// Window assumed when neither the configuration nor the server gives one.
pub const DEFAULT_LOCAL_CONTEXT_WINDOW: u32 = 8_192;

/// Longest server message kept in an error, in characters.
const MAX_SERVER_MESSAGE_CHARS: usize = 500;

// ── Endpoints ─────────────────────────────────────────────────────────────────

/// Why an endpoint cannot be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EndpointError {
    #[error("not a valid URL ({0})")]
    Parse(String),
    #[error("scheme '{0}' is not supported; use http or https")]
    Scheme(String),
    #[error("the URL has no host")]
    MissingHost,
    #[error("credentials in the URL are not accepted; use api_key or the keyring")]
    Credentials,
    #[error("a URL fragment ('#...') is not accepted")]
    Fragment,
    #[error(
        "path '{0}' is not a Chat Completions endpoint; use http://host:port, \
         http://host:port/v1 or http://host:port/v1/chat/completions"
    )]
    UnsupportedPath(String),
}

/// The Chat Completions URL for `input`, which may be a host
/// (`http://h:8080`), a `/v1` base (with or without a trailing slash) or the
/// full endpoint. Repeated slashes are collapsed. The Anthropic
/// (`/v1/messages`) and Responses (`/v1/responses`) forms are refused.
pub fn normalize_chat_endpoint(input: &str) -> Result<Url, EndpointError> {
    let mut url = Url::parse(input.trim()).map_err(|e| EndpointError::Parse(e.to_string()))?;
    match url.scheme() {
        "http" | "https" => {}
        other => return Err(EndpointError::Scheme(other.to_string())),
    }
    if url.host_str().is_none_or(str::is_empty) {
        return Err(EndpointError::MissingHost);
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(EndpointError::Credentials);
    }
    if url.fragment().is_some() {
        return Err(EndpointError::Fragment);
    }

    let path = collapse_slashes(url.path());
    let trimmed = path.trim_end_matches('/');
    let resolved = if trimmed.ends_with("/chat/completions") {
        trimmed.to_string()
    } else if trimmed.is_empty() {
        "/v1/chat/completions".to_string()
    } else if trimmed.ends_with("/v1") {
        format!("{trimmed}/chat/completions")
    } else {
        return Err(EndpointError::UnsupportedPath(path));
    };
    url.set_path(&resolved);
    Ok(url)
}

/// `[providers.openai] base_url`, made to work in the `/v1` form the README
/// documents: a host or a path ending in `/v1` gets `/chat/completions`
/// appended. Anything else (a full endpoint, an unusual proxy path, an
/// unparsable value) is returned unchanged, so existing configurations keep
/// their meaning.
pub fn normalize_legacy_base_url(input: &str) -> String {
    let Ok(mut url) = Url::parse(input.trim()) else {
        return input.to_string();
    };
    if !matches!(url.scheme(), "http" | "https") {
        return input.to_string();
    }
    let path = url.path().trim_end_matches('/').to_string();
    let resolved = if path.is_empty() {
        "/v1/chat/completions".to_string()
    } else if path.ends_with("/v1") {
        format!("{path}/chat/completions")
    } else {
        return input.to_string();
    };
    url.set_path(&resolved);
    url.to_string()
}

fn collapse_slashes(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for c in path.chars() {
        if c == '/' && out.ends_with('/') {
            continue;
        }
        out.push(c);
    }
    out
}

/// `path` on the server root of `endpoint` (`/health`, `/props`).
pub fn root_url(endpoint: &Url, path: &str) -> Url {
    let mut url = endpoint.clone();
    url.set_path(path);
    url.set_query(None);
    url
}

/// The models listing next to a Chat Completions endpoint
/// (`…/v1/chat/completions` → `…/v1/models`).
pub fn models_url(endpoint: &Url) -> Url {
    let mut url = endpoint.clone();
    let base = endpoint
        .path()
        .strip_suffix("/chat/completions")
        .unwrap_or("/v1");
    url.set_path(&format!("{base}/models"));
    url.set_query(None);
    url
}

/// Whether `url` names this machine or a private network: loopback and
/// unspecified addresses, RFC 1918, link-local and unique-local addresses,
/// `localhost`, `*.localhost`, `*.local`, `host.docker.internal` and
/// `host.containers.internal`.
pub fn endpoint_is_local(url: &Url) -> bool {
    match host_of(url) {
        Some(Host::Ip(ip)) => ip_is_local(ip),
        Some(Host::Domain(d)) => {
            d == "localhost"
                || d.ends_with(".localhost")
                || d.ends_with(".local")
                || d == "host.docker.internal"
                || d == "host.containers.internal"
        }
        None => false,
    }
}

/// Whether the host of `url` is a loopback address or `localhost`.
pub fn endpoint_is_loopback(url: &Url) -> bool {
    match host_of(url) {
        Some(Host::Ip(ip)) => ip.is_loopback(),
        Some(Host::Domain(d)) => d == "localhost" || d.ends_with(".localhost"),
        None => false,
    }
}

enum Host {
    Ip(IpAddr),
    /// Lower case, without a trailing dot.
    Domain(String),
}

fn host_of(url: &Url) -> Option<Host> {
    let host = url.host_str()?;
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    Some(match bare.parse::<IpAddr>() {
        Ok(ip) => Host::Ip(ip),
        Err(_) => Host::Domain(bare.trim_end_matches('.').to_ascii_lowercase()),
    })
}

fn ip_is_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback() || v4.is_private() || v4.is_link_local() || v4.is_unspecified()
        }
        IpAddr::V6(v6) => {
            let first = v6.segments()[0];
            v6.is_loopback()
                || v6.is_unspecified()
                || (first & 0xfe00) == 0xfc00 // unique local fc00::/7
                || (first & 0xffc0) == 0xfe80 // link local fe80::/10
                || v6.to_ipv4_mapped().is_some_and(|v4| ip_is_local(IpAddr::V4(v4)))
        }
    }
}

/// Warnings about exposing an endpoint (§11.2): a non-loopback endpoint
/// without a key, or plain HTTP to a host that is not local.
pub fn exposure_warnings(url: &Url, has_key: bool) -> Vec<String> {
    let mut warnings = Vec::new();
    if !endpoint_is_loopback(url) && !has_key {
        warnings.push(format!(
            "{} is not a loopback address and no API key is configured: anyone who can \
             reach it can use the server",
            url.host_str().unwrap_or("?")
        ));
    }
    if url.scheme() == "http" && !endpoint_is_local(url) {
        warnings.push(format!(
            "{} is reached over plain HTTP outside a private network: prompts and the \
             API key travel unencrypted",
            url.host_str().unwrap_or("?")
        ));
    }
    warnings
}

// ── Timeouts ──────────────────────────────────────────────────────────────────

/// The timeouts of one instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HttpTimeouts {
    pub connect: Duration,
    pub response_headers: Duration,
    pub stream_idle: Duration,
    pub request: Option<Duration>,
}

impl Default for HttpTimeouts {
    fn default() -> Self {
        Self::from(&OpenAICompatibleTimeouts::default())
    }
}

impl From<&OpenAICompatibleTimeouts> for HttpTimeouts {
    fn from(t: &OpenAICompatibleTimeouts) -> Self {
        Self {
            connect: Duration::from_secs(t.connect_seconds.max(1)),
            response_headers: Duration::from_secs(t.response_headers_seconds.max(1)),
            stream_idle: Duration::from_secs(t.stream_idle_seconds.max(1)),
            request: t.request_seconds.map(Duration::from_secs),
        }
    }
}

// ── API key ──────────────────────────────────────────────────────────────────

use crate::config::credentials::{self, KeyLookup, KeySpec};
pub use crate::config::credentials::{KeySource, ResolvedKey};

/// `STRATA_API_KEY` for an instance named `strata`.
pub fn default_api_key_env(name: &str) -> String {
    format!("{}_API_KEY", name.to_ascii_uppercase().replace('-', "_"))
}

/// The keyring entry of an instance: `crustly keyring set strata KEY` stores
/// `strata_api_key`.
pub fn keyring_entry(name: &str) -> String {
    credentials::keyring_entry(name)
}

/// Where the key of instance `name` may live: `api_key_env` (default
/// `<NAME>_API_KEY`), the keyring entry `<name>_api_key`, `api_key`.
pub fn key_spec(name: &str, cfg: &OpenAICompatibleConfig) -> KeySpec {
    let var = cfg
        .api_key_env
        .clone()
        .unwrap_or_else(|| default_api_key_env(name));
    KeySpec {
        provider: name.to_string(),
        env_vars: vec![var],
        keyring_entry: keyring_entry(name),
    }
}

/// The key of instance `name`, by the rule every provider follows
/// (ADR 0008): environment variable, then keyring entry, then the config
/// file. Blank values count as absent.
pub fn resolve_api_key(
    name: &str,
    cfg: &OpenAICompatibleConfig,
    lookup: &dyn KeyLookup,
) -> Option<ResolvedKey> {
    credentials::resolve(&key_spec(name, cfg), cfg.api_key.as_deref(), lookup)
}

/// [`resolve_api_key`] with the process environment and the OS keyring.
pub fn resolve_api_key_from_system(
    name: &str,
    cfg: &OpenAICompatibleConfig,
) -> Option<ResolvedKey> {
    resolve_api_key(name, cfg, &credentials::SystemLookup)
}

// ── Per-reply timings ────────────────────────────────────────────────────────

/// What a reply's `timings` object says (spec v1.6 §12.2, ADR-012).
#[derive(Debug, Clone, PartialEq)]
pub struct ReplyTimings {
    pub perf: super::types::PerfMetrics,
    /// `prompt_n`: prompt tokens evaluated for this reply.
    pub prompt_tokens: Option<u32>,
    /// `predicted_n`: tokens generated.
    pub output_tokens: Option<u32>,
}

/// Read a `timings` object in the llama.cpp server shape, which Strata is
/// expected to share (field names unconfirmed: OQ-09): `prompt_n`,
/// `prompt_ms`, `predicted_n`, `predicted_ms`. Every field is optional; a
/// missing or malformed one stays unknown (`None`), never zero. `None` when
/// neither duration is present.
pub fn timings_from_value(value: &Value) -> Option<ReplyTimings> {
    let obj = value.as_object()?;
    let num = |key: &str| {
        obj.get(key)
            .and_then(Value::as_f64)
            .filter(|n| n.is_finite() && *n >= 0.0)
    };
    let ms = |key: &str| num(key).map(|n| n.round() as u64);
    let count = |key: &str| num(key).and_then(|n| u32::try_from(n.round() as u64).ok());

    let prompt_ms = ms("prompt_ms");
    let predicted_ms = ms("predicted_ms");
    if prompt_ms.is_none() && predicted_ms.is_none() {
        return None;
    }
    Some(ReplyTimings {
        perf: super::types::PerfMetrics {
            load_duration_ms: None,
            prompt_eval_duration_ms: prompt_ms,
            eval_duration_ms: predicted_ms,
            total_duration_ms: prompt_ms.zip(predicted_ms).map(|(p, g)| p + g),
            model_was_loaded: None,
            prompt_eval_count: count("prompt_n"),
            cached_prompt_tokens: count("cache_n"),
        },
        prompt_tokens: count("prompt_n"),
        output_tokens: count("predicted_n"),
    })
}

// ── Server messages ──────────────────────────────────────────────────────────

static BEARER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)bearer\s+[A-Za-z0-9._~+/=-]+").expect("valid regex"));
static KEY_LIKE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(?:sk|pk|rk|key)-[A-Za-z0-9_-]{8,}").expect("valid regex"));
static UNIX_HOME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"/(?:home|Users|root)(?:/[^\s"'`,;)]*)?"#).expect("valid regex"));
static WINDOWS_HOME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)[A-Z]:\\(?:Users|Documents and Settings)\\[^\s"'`,;)]*"#)
        .expect("valid regex")
});

/// A server error message fit to show and log: the configured key and
/// anything shaped like a bearer token or API key replaced, home-directory
/// paths hidden, whitespace collapsed, at most 500 characters.
pub fn sanitize_server_message(text: &str, secret: Option<&str>) -> String {
    let mut out = text.to_string();
    if let Some(secret) = secret.map(str::trim).filter(|s| s.len() >= 4) {
        out = out.replace(secret, "[redacted]");
    }
    out = BEARER.replace_all(&out, "Bearer [redacted]").into_owned();
    out = KEY_LIKE.replace_all(&out, "[redacted]").into_owned();
    out = UNIX_HOME.replace_all(&out, "[path]").into_owned();
    out = WINDOWS_HOME.replace_all(&out, "[path]").into_owned();
    let collapsed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() > MAX_SERVER_MESSAGE_CHARS {
        let cut: String = collapsed.chars().take(MAX_SERVER_MESSAGE_CHARS).collect();
        format!("{cut}…")
    } else {
        collapsed
    }
}

/// The message of an error body: `error.message`, `error` as a string,
/// `message` or `detail`; the body itself when it is not JSON.
pub fn error_message_from_body(body: &str) -> Option<String> {
    let body = body.trim();
    if body.is_empty() {
        return None;
    }
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return Some(body.to_string());
    };
    let pick = |v: Option<&Value>| v.and_then(Value::as_str).map(str::to_string);
    pick(value.pointer("/error/message"))
        .or_else(|| pick(value.get("error")))
        .or_else(|| pick(value.get("message")))
        .or_else(|| pick(value.get("detail")))
        .or_else(|| Some(body.to_string()))
}

/// The `type` (or `code`, when textual) of an error body.
pub fn error_type_from_body(body: &str) -> Option<String> {
    let value = serde_json::from_str::<Value>(body.trim()).ok()?;
    value
        .pointer("/error/type")
        .or_else(|| value.pointer("/error/code"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// Whether a 403 body describes a refused `Host` or `Origin` header (a
/// local server's DNS-rebinding protection) rather than a refused key.
pub fn is_host_check_rejection(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.contains("allowed_hosts")
        || lower.contains("allowed hosts")
        || lower.contains("host header")
        || lower.contains("origin")
        || (lower.contains("host") && lower.contains("not allowed"))
}

// ── Context window ───────────────────────────────────────────────────────────

/// The context window of an instance: the configured value, the value the
/// server reports, or [`DEFAULT_LOCAL_CONTEXT_WINDOW`].
#[derive(Debug, Default)]
pub struct ContextWindow {
    configured: Option<u32>,
    /// 0 = not reported.
    discovered: AtomicU32,
}

impl ContextWindow {
    pub fn new(configured: Option<u32>) -> Self {
        Self {
            configured: configured.filter(|&n| n > 0),
            discovered: AtomicU32::new(0),
        }
    }

    /// Record the size the server reported; warns when it clamps the
    /// configured value.
    pub fn record_discovered(&self, reported: u32, instance: &str) {
        if reported == 0 {
            return;
        }
        if let Some(configured) = self.configured.filter(|&c| c > reported) {
            tracing::warn!(
                "[providers.openai_compatible.{instance}] context_window = {configured} is \
                 larger than the {reported} tokens the server reports; using {reported}"
            );
        }
        self.discovered.store(reported, Ordering::Relaxed);
    }

    pub fn discovered(&self) -> Option<u32> {
        Some(self.discovered.load(Ordering::Relaxed)).filter(|&n| n > 0)
    }

    pub fn configured(&self) -> Option<u32> {
        self.configured
    }

    /// The window to budget against.
    pub fn effective(&self) -> u32 {
        match (self.configured, self.discovered()) {
            (Some(c), Some(d)) => c.min(d),
            (Some(c), None) => c,
            (None, Some(d)) => d,
            (None, None) => DEFAULT_LOCAL_CONTEXT_WINDOW,
        }
    }
}

/// The context size in a `GET /props` body (llama.cpp-style servers:
/// `default_generation_settings.n_ctx` or a top-level `n_ctx`).
pub fn context_from_props(props: &Value) -> Option<u32> {
    [
        props.pointer("/default_generation_settings/n_ctx"),
        props.get("n_ctx"),
        props.get("context_length"),
    ]
    .into_iter()
    .flatten()
    .find_map(as_positive_u32)
}

/// The engine version `GET /props` reports: `build_info` (llama.cpp
/// server), else `version`, `engine_version` or `server_version`. At most
/// 100 characters, sanitized.
pub fn server_version_from_props(props: &Value) -> Option<String> {
    ["build_info", "version", "engine_version", "server_version"]
        .iter()
        .find_map(|k| props.get(*k).and_then(Value::as_str))
        .map(|v| {
            sanitize_server_message(v, None)
                .chars()
                .take(100)
                .collect::<String>()
        })
        .filter(|v| !v.trim().is_empty())
}

/// What `GET /v1/models` says about the loaded model. Unknown fields stay
/// unknown (`None`), never zero.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoadedModel {
    pub id: Option<String>,
    /// The server lists the model as unloaded (idle unload).
    pub unloaded: bool,
    pub context: Option<u32>,
}

/// Parse a models listing (`{"data": [{"id": ...}]}`). Context field names
/// differ between servers: `context_length`, `max_model_len` (vLLM),
/// `meta.n_ctx`, `meta.n_ctx_train` (llama.cpp).
pub fn loaded_model_from_models(models: &Value) -> LoadedModel {
    let Some(first) = models
        .get("data")
        .and_then(Value::as_array)
        .and_then(|d| d.first())
    else {
        return LoadedModel::default();
    };
    let status = first
        .get("status")
        .and_then(|s| {
            s.as_str()
                .or_else(|| s.get("value").and_then(Value::as_str))
        })
        .or_else(|| first.get("state").and_then(Value::as_str))
        .unwrap_or_default();
    LoadedModel {
        id: first.get("id").and_then(Value::as_str).map(str::to_string),
        unloaded: status.eq_ignore_ascii_case("unloaded"),
        context: [
            first.get("context_length"),
            first.get("max_model_len"),
            first.pointer("/meta/n_ctx"),
            first.pointer("/meta/n_ctx_train"),
        ]
        .into_iter()
        .flatten()
        .find_map(as_positive_u32),
    }
}

fn as_positive_u32(v: &Value) -> Option<u32> {
    v.as_u64()
        .filter(|&n| n > 0)
        .map(|n| n.min(u32::MAX as u64) as u32)
}

/// Ask the server for its context size: `GET /props`, then `GET /v1/models`.
/// Errors are logged at debug level and yield `None`: discovery is advisory.
pub async fn discover_context_window(
    client: &reqwest::Client,
    endpoint: &Url,
    api_key: Option<&str>,
) -> Option<u32> {
    let timeout = Duration::from_secs(5);
    if let Some(props) = get_json(client, root_url(endpoint, "/props"), api_key, timeout).await {
        if let Some(n) = context_from_props(&props) {
            return Some(n);
        }
    }
    let models = get_json(client, models_url(endpoint), api_key, timeout).await?;
    loaded_model_from_models(&models).context
}

async fn get_json(
    client: &reqwest::Client,
    url: Url,
    api_key: Option<&str>,
    timeout: Duration,
) -> Option<Value> {
    let mut request = client.get(url.clone()).timeout(timeout);
    if let Some(key) = api_key {
        request = request.bearer_auth(key);
    }
    match request.send().await {
        Ok(r) if r.status().is_success() => r.json().await.ok(),
        Ok(r) => {
            tracing::debug!("GET {} returned {}", url.path(), r.status());
            None
        }
        Err(e) => {
            tracing::debug!("GET {} failed: {}", url.path(), e.without_url());
            None
        }
    }
}

// ── Connection diagnostic (FR-16) ────────────────────────────────────────────

/// What the doctor checks.
#[derive(Debug, Clone)]
pub struct DoctorTarget {
    pub name: String,
    pub endpoint: Url,
    pub api_key: Option<String>,
    pub key_source: Option<KeySource>,
    pub label: String,
    pub configured_context: Option<u32>,
    pub timeouts: HttpTimeouts,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reachability {
    Reachable,
    Unreachable(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthState {
    /// A key was sent and accepted.
    Accepted,
    /// No key configured and the server answered without one.
    NotRequired,
    Failed(u16),
    NotConfigured,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostCheck {
    Accepted,
    Rejected(String),
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Health {
    Healthy,
    Unavailable(u16),
    Unknown,
    /// Not asked, so as not to wake a sleeping or unloaded model: whether
    /// `/health` can load one is not documented (spec v1.6 OQ-16).
    NotChecked(&'static str),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InferenceState {
    Successful,
    Failed(String),
    NotExecuted,
}

/// The result of `crustly openai-compatible doctor`.
#[derive(Debug, Clone)]
pub struct Diagnosis {
    pub name: String,
    pub endpoint: String,
    pub reachability: Reachability,
    pub auth: AuthState,
    pub host_check: HostCheck,
    pub health: Health,
    pub model: Option<LoadedModel>,
    pub context: Option<u32>,
    pub configured_context: Option<u32>,
    pub label: String,
    pub inference: InferenceState,
    /// The image test (`--vision`).
    pub vision_probe: VisionProbe,
    pub key_source: Option<KeySource>,
    /// Engine version from `GET /props`, for the compatibility baseline
    /// (spec v1.6 §2.3, AC-21).
    pub server_version: Option<String>,
    /// `GET /props` says the server is sleeping (idle unload).
    pub sleeping: Option<bool>,
    /// What the server says it can do, with provenance (FR-20).
    pub capabilities: crate::llm::provider::capability::Capabilities,
    pub warnings: Vec<String>,
}

impl Diagnosis {
    /// The compatibility fingerprint as JSON (`doctor --json`): what a test
    /// report must record about this endpoint. Never carries the key.
    pub fn to_json(&self) -> Value {
        let model = self.model.as_ref();
        serde_json::json!({
            "crustly_version": env!("CARGO_PKG_VERSION"),
            "instance": self.name,
            "endpoint": self.endpoint,
            "protocol": "openai_chat_completions",
            "reachable": self.reachability == Reachability::Reachable,
            "authentication": match &self.auth {
                AuthState::Accepted => "accepted".to_string(),
                AuthState::NotRequired => "not_required".to_string(),
                AuthState::Failed(status) => format!("failed_{status}"),
                AuthState::NotConfigured => "not_configured".to_string(),
                AuthState::Unknown => "unknown".to_string(),
            },
            "key_source": self.key_source.map(KeySource::label),
            "host_check": match &self.host_check {
                HostCheck::Accepted => "accepted",
                HostCheck::Rejected(_) => "rejected",
                HostCheck::Unknown => "unknown",
            },
            "health": match &self.health {
                Health::Healthy => "healthy".to_string(),
                Health::Unavailable(status) => format!("unavailable_{status}"),
                Health::Unknown => "unknown".to_string(),
                Health::NotChecked(_) => "not_checked".to_string(),
            },
            "server_version": self.server_version,
            "sleeping": self.sleeping,
            "loaded_model": model.and_then(|m| m.id.clone()),
            "model_unloaded": model.map(|m| m.unloaded),
            "context_limit": self.context,
            "configured_context": self.configured_context,
            "model_label": self.label,
            "inference": match &self.inference {
                InferenceState::Successful => "successful",
                InferenceState::Failed(_) => "failed",
                InferenceState::NotExecuted => "not_executed",
            },
            "image_test": self.vision_probe.as_str(),
            "fingerprint": self.capabilities.fingerprint,
            "capabilities": {
                "runtime": self.capabilities.runtime,
                "model": self.capabilities.model,
            },
            "ok": self.is_ok(),
        })
    }

    /// Whether every check that ran passed.
    pub fn is_ok(&self) -> bool {
        self.reachability == Reachability::Reachable
            && !matches!(self.auth, AuthState::Failed(_))
            && !matches!(self.host_check, HostCheck::Rejected(_))
            && !matches!(self.inference, InferenceState::Failed(_))
    }
}

impl std::fmt::Display for Diagnosis {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let reach = match &self.reachability {
            Reachability::Reachable => "reachable".to_string(),
            Reachability::Unreachable(why) => format!("unreachable ({why})"),
        };
        let auth = match (&self.auth, self.key_source) {
            (AuthState::Accepted, Some(src)) => format!("successful (key from {})", src.label()),
            (AuthState::Accepted, None) => "successful".to_string(),
            (AuthState::NotRequired, _) => {
                "not configured (server accepts requests without a key)".to_string()
            }
            (AuthState::Failed(status), _) => format!("failed (HTTP {status})"),
            (AuthState::NotConfigured, _) => "not configured".to_string(),
            (AuthState::Unknown, _) => "unknown".to_string(),
        };
        let host = match &self.host_check {
            HostCheck::Accepted => "accepted".to_string(),
            HostCheck::Rejected(msg) => format!("rejected (403: {msg})"),
            HostCheck::Unknown => "unknown".to_string(),
        };
        let health = match &self.health {
            Health::Healthy => "healthy".to_string(),
            Health::Unavailable(status) => format!("unavailable (HTTP {status})"),
            Health::Unknown => "unknown".to_string(),
            Health::NotChecked(why) => format!("not checked ({why})"),
        };
        let model = match &self.model {
            Some(m) if m.unloaded => format!("{} (unloaded)", m.id.as_deref().unwrap_or("?")),
            Some(LoadedModel { id: Some(id), .. }) => id.clone(),
            _ => "unknown".to_string(),
        };
        let context = match (self.context, self.configured_context) {
            (Some(n), Some(c)) if c > n => format!("{n} (configured {c} is clamped)"),
            (Some(n), _) => n.to_string(),
            (None, Some(c)) => format!("unknown (configured {c})"),
            (None, None) => "unknown".to_string(),
        };
        let inference = match &self.inference {
            InferenceState::Successful => "successful".to_string(),
            InferenceState::Failed(why) => format!("failed ({why})"),
            InferenceState::NotExecuted => "not executed (use --inference)".to_string(),
        };
        writeln!(f, "Instance:        {}", self.name)?;
        writeln!(f, "URL:             {}", self.endpoint)?;
        writeln!(f, "Endpoint:        {reach}")?;
        writeln!(f, "Authentication:  {auth}")?;
        writeln!(f, "Host check:      {host}")?;
        writeln!(f, "Runtime health:  {health}")?;
        writeln!(
            f,
            "Server version:  {}",
            self.server_version.as_deref().unwrap_or("unknown")
        )?;
        writeln!(f, "Loaded model:    {model}")?;
        writeln!(f, "Context limit:   {context}")?;
        writeln!(f, "Selected label:  {}", self.label)?;
        writeln!(f, "Capabilities:    {}", self.capabilities.summary())?;
        writeln!(f, "Inference test:  {inference}")?;
        write!(f, "Image test:      {}", self.vision_probe)?;
        for warning in &self.warnings {
            write!(f, "\n⚠  {warning}")?;
        }
        if let Some(m) = &self.model {
            if let Some(id) = &m.id {
                if id != &self.label {
                    write!(
                        f,
                        "\nℹ  The label '{}' differs from the loaded model '{id}'; servers \
                         that serve one model ignore the label.",
                        self.label
                    )?;
                }
            }
        }
        Ok(())
    }
}

/// Run the connection diagnostic. Never loads or unloads a model: only
/// `GET /v1/models`, `GET /health`, `GET /props` and, with
/// `run_inference`, one Chat Completions request of at most 8 tokens.
pub async fn diagnose(target: &DoctorTarget, run_inference: bool) -> Diagnosis {
    let client = crate::utils::http::build(|builder| {
        builder
            .connect_timeout(target.timeouts.connect)
            .redirect(reqwest::redirect::Policy::none())
    })
    .unwrap_or_default();
    let key = target.api_key.as_deref();
    let mut diagnosis = Diagnosis {
        name: target.name.clone(),
        endpoint: target.endpoint.to_string(),
        reachability: Reachability::Reachable,
        auth: if key.is_some() {
            AuthState::Unknown
        } else {
            AuthState::NotConfigured
        },
        host_check: HostCheck::Unknown,
        health: Health::Unknown,
        model: None,
        context: None,
        configured_context: target.configured_context,
        label: target.label.clone(),
        inference: InferenceState::NotExecuted,
        vision_probe: VisionProbe::NotExecuted,
        key_source: target.key_source,
        server_version: None,
        sleeping: None,
        capabilities: Default::default(),
        warnings: exposure_warnings(&target.endpoint, key.is_some()),
    };
    let probe_timeout = target.timeouts.connect + Duration::from_secs(10);

    // Models listing: reachability, authentication, Host check, model.
    let mut request = client
        .get(models_url(&target.endpoint))
        .timeout(probe_timeout);
    if let Some(key) = key {
        request = request.bearer_auth(key);
    }
    match request.send().await {
        Err(e) => {
            diagnosis.reachability = Reachability::Unreachable(describe_transport_error(&e));
            return diagnosis;
        }
        Ok(response) => {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            match status {
                200..=299 => {
                    diagnosis.auth = if key.is_some() {
                        AuthState::Accepted
                    } else {
                        AuthState::NotRequired
                    };
                    diagnosis.host_check = HostCheck::Accepted;
                    if let Ok(value) = serde_json::from_str::<Value>(&body) {
                        let model = loaded_model_from_models(&value);
                        diagnosis.context = model.context;
                        diagnosis.model = Some(model);
                    }
                }
                401 => {
                    diagnosis.auth = AuthState::Failed(401);
                    diagnosis.host_check = HostCheck::Accepted;
                }
                403 => {
                    let message = sanitize_server_message(
                        &error_message_from_body(&body).unwrap_or_default(),
                        key,
                    );
                    if is_host_check_rejection(&message) {
                        diagnosis.host_check = HostCheck::Rejected(message);
                        diagnosis.warnings.push(
                            "the server refused the Host header: add this host name to \
                             its allowed hosts, use its IP address, or configure an API key"
                                .to_string(),
                        );
                    } else {
                        diagnosis.auth = AuthState::Failed(403);
                        diagnosis.host_check = HostCheck::Accepted;
                    }
                }
                _ => {}
            }
        }
    }

    // Props: engine version, sleeping state, and the context size when the
    // models listing had none. Documented never to load a model.
    if let Some(props) = get_json(
        &client,
        root_url(&target.endpoint, "/props"),
        key,
        probe_timeout,
    )
    .await
    {
        if diagnosis.context.is_none() {
            diagnosis.context = context_from_props(&props);
        }
        diagnosis.server_version = server_version_from_props(&props);
        diagnosis.sleeping = props.get("is_sleeping").and_then(Value::as_bool);
        let model = diagnosis.model.as_ref().and_then(|m| m.id.as_deref());
        diagnosis.capabilities = Capabilities::detect_from_props(&props, model);
        if diagnosis.capabilities.model.tools == Cap::Detected(false) {
            diagnosis.warnings.push(
                "the chat template says it does not support tools: the model may print \
                 tool calls as text (Crustly recovers those it can) or ignore the tools"
                    .to_string(),
            );
        }
    } else if let Some(id) = diagnosis.model.as_ref().and_then(|m| m.id.clone()) {
        diagnosis.capabilities.fingerprint.model = Some(id);
    }

    // Health: optional; a missing endpoint stays unknown. Not asked while the
    // model is asleep or unloaded, in case asking would load it (OQ-16).
    let unloaded = diagnosis.model.as_ref().is_some_and(|m| m.unloaded);
    if diagnosis.sleeping == Some(true) {
        diagnosis.health = Health::NotChecked("the server is sleeping");
    } else if unloaded {
        diagnosis.health = Health::NotChecked("the model is unloaded");
    } else if let Ok(response) = client
        .get(root_url(&target.endpoint, "/health"))
        .timeout(probe_timeout)
        .send()
        .await
    {
        diagnosis.health = match response.status().as_u16() {
            200..=299 => Health::Healthy,
            404 | 405 => Health::Unknown,
            other => Health::Unavailable(other),
        };
    }

    if run_inference {
        diagnosis.inference = inference_probe(&client, target).await;
        // A success is verified evidence; a failure says nothing about the
        // capability (a timeout, a busy slot), so it does not demote it.
        if diagnosis.inference == InferenceState::Successful {
            let cap = &mut diagnosis.capabilities.runtime.chat_completions;
            *cap = cap.merge(Cap::Verified(true));
        }
    }
    diagnosis
}

async fn inference_probe(client: &reqwest::Client, target: &DoctorTarget) -> InferenceState {
    let body = serde_json::json!({
        "model": target.label,
        "messages": [{"role": "user", "content": "Reply with the single word OK."}],
        "max_tokens": 8,
        "stream": false,
    });
    let mut request = client
        .post(target.endpoint.clone())
        .timeout(target.timeouts.response_headers)
        .json(&body);
    if let Some(key) = &target.api_key {
        request = request.bearer_auth(key);
    }
    match request.send().await {
        Err(e) => InferenceState::Failed(describe_transport_error(&e)),
        Ok(response) if response.status().is_success() => match response.json::<Value>().await {
            Ok(v) if v.pointer("/choices/0").is_some() => InferenceState::Successful,
            Ok(_) => InferenceState::Failed("the reply has no choices".to_string()),
            Err(_) => InferenceState::Failed("the reply is not valid JSON".to_string()),
        },
        Ok(response) => {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            let message = sanitize_server_message(
                &error_message_from_body(&body).unwrap_or_default(),
                target.api_key.as_deref(),
            );
            InferenceState::Failed(format!("HTTP {status}: {message}"))
        }
    }
}

/// A transport error without its URL (which can carry a query string).
pub fn describe_transport_error(e: &reqwest::Error) -> String {
    if e.is_timeout() {
        "timed out".to_string()
    } else if e.is_connect() {
        "connection refused or host not found".to_string()
    } else {
        let mut text = e.to_string();
        if let Some(url) = e.url() {
            text = text.replace(url.as_str(), "");
        }
        text.trim().trim_end_matches(['(', ')', ' ']).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(input: &str) -> Result<String, EndpointError> {
        normalize_chat_endpoint(input).map(|u| u.to_string())
    }

    /// UT-01 / AC-02: the four forms resolve to one Chat Completions URL.
    #[test]
    fn endpoint_forms_resolve_to_one_url() {
        let expected = "http://host:8080/v1/chat/completions";
        for input in [
            "http://host:8080",
            "http://host:8080/",
            "http://host:8080/v1",
            "http://host:8080/v1/",
            "http://host:8080/v1/chat/completions",
            "http://host:8080/v1/chat/completions/",
            "http://host:8080//v1//",
            "  http://host:8080/v1  ",
        ] {
            assert_eq!(n(input).as_deref(), Ok(expected), "{input}");
        }
        assert_eq!(
            n("https://openrouter.ai/api/v1").as_deref(),
            Ok("https://openrouter.ai/api/v1/chat/completions")
        );
    }

    #[test]
    fn invalid_endpoints_are_refused() {
        assert!(matches!(n("not a url"), Err(EndpointError::Parse(_))));
        assert!(matches!(n("ftp://h:21"), Err(EndpointError::Scheme(_))));
        assert!(matches!(n("file:///tmp/x"), Err(EndpointError::Scheme(_))));
        assert_eq!(
            n("http://user:pw@h:8080/v1"),
            Err(EndpointError::Credentials)
        );
        assert_eq!(n("http://user@h:8080/v1"), Err(EndpointError::Credentials));
        assert!(matches!(n("http://h:99999"), Err(EndpointError::Parse(_))));
        assert_eq!(n("http://h:8080/v1#x"), Err(EndpointError::Fragment));
        for path in ["/v1/messages", "/v1/responses", "/api/generate", "/v2"] {
            assert!(
                matches!(
                    n(&format!("http://h:8080{path}")),
                    Err(EndpointError::UnsupportedPath(_))
                ),
                "{path}"
            );
        }
    }

    #[test]
    fn legacy_base_url_is_fixed_only_in_the_v1_and_host_forms() {
        assert_eq!(
            normalize_legacy_base_url("http://localhost:1234/v1"),
            "http://localhost:1234/v1/chat/completions"
        );
        assert_eq!(
            normalize_legacy_base_url("http://localhost:1234"),
            "http://localhost:1234/v1/chat/completions"
        );
        for unchanged in [
            "http://localhost:1234/v1/chat/completions",
            "https://proxy.example/custom/path",
            "not a url",
        ] {
            assert_eq!(normalize_legacy_base_url(unchanged), unchanged);
        }
    }

    #[test]
    fn related_urls() {
        let e = normalize_chat_endpoint("http://h:8080/v1").unwrap();
        assert_eq!(models_url(&e).as_str(), "http://h:8080/v1/models");
        assert_eq!(root_url(&e, "/health").as_str(), "http://h:8080/health");
        let e = normalize_chat_endpoint("https://x.example/api/v1").unwrap();
        assert_eq!(models_url(&e).as_str(), "https://x.example/api/v1/models");
    }

    #[test]
    fn locality() {
        let local = |s: &str| endpoint_is_local(&Url::parse(s).unwrap());
        for l in [
            "http://127.0.0.1:8080",
            "http://localhost:8080",
            "http://[::1]:8080",
            "http://192.168.1.20:8080",
            "http://10.0.0.5",
            "http://172.20.1.1",
            "http://host.docker.internal:8080",
            "http://gpu-box.local:8080",
            "http://[fd00::1]:8080",
        ] {
            assert!(local(l), "{l}");
        }
        for r in [
            "https://api.openai.com",
            "http://8.8.8.8",
            "http://example.com",
        ] {
            assert!(!local(r), "{r}");
        }
    }

    #[test]
    fn exposure_warnings_follow_the_endpoint_and_the_key() {
        let w = |s: &str, key| exposure_warnings(&Url::parse(s).unwrap(), key).len();
        assert_eq!(w("http://127.0.0.1:8080", false), 0);
        assert_eq!(w("http://192.168.1.2:8080", false), 1);
        assert_eq!(w("http://192.168.1.2:8080", true), 0);
        assert_eq!(w("http://example.com", true), 1);
        assert_eq!(w("http://example.com", false), 2);
        assert_eq!(w("https://example.com", true), 0);
    }

    fn cfg(api_key: Option<&str>, env: Option<&str>) -> OpenAICompatibleConfig {
        OpenAICompatibleConfig {
            enabled: true,
            endpoint: "http://127.0.0.1:8080".into(),
            default_model: None,
            api_key: api_key.map(str::to_string),
            api_key_env: env.map(str::to_string),
            context_window: None,
            discover: true,
            local: None,
            timeouts: Default::default(),
            images: Default::default(),
        }
    }

    /// UT-03: environment, then keyring, then config file; blanks are absent.
    #[test]
    fn key_resolution_precedence() {
        use crate::config::credentials::tests::FakeLookup;
        let k1 = format!("key-{}", "one");
        let k2 = format!("key-{}", "two");
        let k3 = format!("key-{}", "three");
        let c = cfg(Some(&k3), None);
        let got = |lookup: &FakeLookup, c: &OpenAICompatibleConfig| {
            resolve_api_key("strata", c, lookup).map(|k| (k.expose().to_string(), k.source))
        };

        let both = FakeLookup::default()
            .with_keyring("strata_api_key", &k1)
            .with_env("STRATA_API_KEY", &k2);
        assert_eq!(got(&both, &c), Some((k2.clone(), KeySource::Environment)));

        let keyring = FakeLookup::default()
            .with_keyring("strata_api_key", &k1)
            .with_env("STRATA_API_KEY", "  ");
        assert_eq!(got(&keyring, &c), Some((k1.clone(), KeySource::Keyring)));

        let none = FakeLookup::default();
        assert_eq!(got(&none, &c), Some((k3, KeySource::ConfigFile)));

        let custom_env = cfg(None, Some("MY_KEY"));
        let custom = FakeLookup::default()
            .with_env("MY_KEY", &k2)
            .with_env("STRATA_API_KEY", &k1);
        assert_eq!(
            got(&custom, &custom_env),
            Some((k2, KeySource::Environment))
        );

        assert_eq!(got(&none, &cfg(None, None)), None);
        assert_eq!(default_api_key_env("my-strata"), "MY_STRATA_API_KEY");
    }

    /// UT-08: keys, bearer tokens and home paths never survive.
    #[test]
    fn server_messages_are_sanitized() {
        let secret = format!("{}{}", "abcd", "efgh1234");
        let key_like = format!("{}-{}", "sk", "0123456789abcdef");
        let raw = format!(
            "bad key {secret}; header Bearer {key_like}; also {key_like}; \
             file /home/alice/models/x.gguf and C:\\Users\\bob\\m.gguf\n\n  done"
        );
        let clean = sanitize_server_message(&raw, Some(&secret));
        assert!(!clean.contains(&secret), "{clean}");
        assert!(!clean.contains(&key_like), "{clean}");
        assert!(
            !clean.contains("alice") && !clean.contains("bob"),
            "{clean}"
        );
        assert!(clean.contains("[redacted]") && clean.contains("[path]"));
        assert!(!clean.contains('\n'));

        let long = "x".repeat(2_000);
        assert!(sanitize_server_message(&long, None).chars().count() <= 501);
    }

    #[test]
    fn error_bodies_of_several_shapes() {
        let m = |b: &str| error_message_from_body(b);
        assert_eq!(
            m(r#"{"error":{"message":"boom","type":"x"}}"#).as_deref(),
            Some("boom")
        );
        assert_eq!(m(r#"{"error":"boom"}"#).as_deref(), Some("boom"));
        assert_eq!(m(r#"{"message":"boom"}"#).as_deref(), Some("boom"));
        assert_eq!(m(r#"{"detail":"boom"}"#).as_deref(), Some("boom"));
        assert_eq!(m("plain text").as_deref(), Some("plain text"));
        assert_eq!(m("  "), None);
        assert_eq!(
            error_type_from_body(r#"{"error":{"message":"m","type":"structured_output_failed"}}"#)
                .as_deref(),
            Some("structured_output_failed")
        );
        assert!(is_host_check_rejection(
            "Host 'my-pc' is not allowed; see allowed_hosts"
        ));
        assert!(!is_host_check_rejection("invalid api key"));
    }

    /// UT-09: configuration, then discovery, then the local default; a
    /// configured value above the reported one is clamped.
    #[test]
    fn context_window_resolution_and_clamping() {
        assert_eq!(
            ContextWindow::new(None).effective(),
            DEFAULT_LOCAL_CONTEXT_WINDOW
        );
        assert_eq!(ContextWindow::new(Some(32_768)).effective(), 32_768);

        let discovered = ContextWindow::new(None);
        discovered.record_discovered(262_144, "strata");
        assert_eq!(discovered.effective(), 262_144);

        let clamped = ContextWindow::new(Some(65_536));
        clamped.record_discovered(16_384, "strata");
        assert_eq!(clamped.effective(), 16_384);

        let smaller = ContextWindow::new(Some(8_000));
        smaller.record_discovered(16_384, "strata");
        assert_eq!(smaller.effective(), 8_000);

        let ignored = ContextWindow::new(Some(4_096));
        ignored.record_discovered(0, "strata");
        assert_eq!(ignored.effective(), 4_096);
    }

    /// UT-10: metadata parsing; missing fields stay unknown.
    #[test]
    fn model_metadata_parsing() {
        let props = serde_json::json!({"default_generation_settings": {"n_ctx": 32768}});
        assert_eq!(context_from_props(&props), Some(32_768));
        assert_eq!(
            context_from_props(&serde_json::json!({"n_ctx": 4096})),
            Some(4_096)
        );
        assert_eq!(context_from_props(&serde_json::json!({"model": "x"})), None);
        assert_eq!(context_from_props(&serde_json::json!({"n_ctx": 0})), None);

        let models = serde_json::json!({"data": [{"id": "qwen", "meta": {"n_ctx_train": 131072}}]});
        assert_eq!(
            loaded_model_from_models(&models),
            LoadedModel {
                id: Some("qwen".into()),
                unloaded: false,
                context: Some(131_072)
            }
        );
        let unloaded =
            serde_json::json!({"data": [{"id": "qwen", "status": {"value": "unloaded"}}]});
        let m = loaded_model_from_models(&unloaded);
        assert!(m.unloaded);
        assert_eq!(m.context, None);
        assert_eq!(
            loaded_model_from_models(&serde_json::json!({})),
            LoadedModel::default()
        );
    }

    #[test]
    fn timeouts_from_config() {
        let t = HttpTimeouts::default();
        assert_eq!(t.connect, Duration::from_secs(10));
        assert_eq!(t.response_headers, Duration::from_secs(300));
        assert_eq!(t.stream_idle, Duration::from_secs(120));
        assert_eq!(t.request, None);
    }

    /// ADR-012: llama.cpp-shaped timings become per-reply metrics; anything
    /// missing or malformed stays unknown.
    #[test]
    fn reply_timings_are_read_tolerantly() {
        let full = timings_from_value(&serde_json::json!({
            "prompt_n": 120, "prompt_ms": 250.4, "prompt_per_second": 479.2,
            "predicted_n": 64, "predicted_ms": 1600.0, "predicted_per_second": 40.0,
            "cache_n": 900
        }))
        .unwrap();
        assert_eq!(full.perf.prompt_eval_count, Some(120));
        assert_eq!(full.perf.cached_prompt_tokens, Some(900));
        assert_eq!(
            full.perf.prompt_tokens_per_second().map(f64::round),
            Some(480.0)
        );
        assert_eq!(full.perf.prompt_eval_duration_ms, Some(250));
        assert_eq!(full.perf.eval_duration_ms, Some(1600));
        assert_eq!(full.perf.total_duration_ms, Some(1850));
        assert_eq!(full.perf.load_duration_ms, None);
        assert_eq!(full.perf.model_was_loaded, None);
        assert_eq!(
            (full.prompt_tokens, full.output_tokens),
            (Some(120), Some(64))
        );
        assert_eq!(full.perf.tokens_per_second(64), Some(40.0));

        let partial =
            timings_from_value(&serde_json::json!({"predicted_ms": 500, "prompt_ms": "x"}))
                .unwrap();
        assert_eq!(partial.perf.prompt_eval_duration_ms, None);
        assert_eq!(partial.perf.total_duration_ms, None);
        assert_eq!(partial.output_tokens, None);

        assert!(timings_from_value(&serde_json::json!({"predicted_n": 5})).is_none());
        assert!(timings_from_value(&serde_json::json!({"predicted_ms": -1})).is_none());
        assert!(timings_from_value(&serde_json::json!([1, 2])).is_none());
    }

    #[test]
    fn server_version_is_read_from_props() {
        let v = |j| server_version_from_props(&j);
        assert_eq!(
            v(serde_json::json!({"build_info": "b5000-abc123"})).as_deref(),
            Some("b5000-abc123")
        );
        assert_eq!(
            v(serde_json::json!({"version": "0.2.34"})).as_deref(),
            Some("0.2.34")
        );
        assert_eq!(v(serde_json::json!({"build_info": 5})), None);
        assert_eq!(v(serde_json::json!({})), None);
    }
}
