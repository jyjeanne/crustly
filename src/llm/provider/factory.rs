//! Provider Factory
//!
//! Centralized provider creation logic to reduce code duplication.

use super::{
    anthropic::AnthropicProvider,
    azure::AzureOpenAIProvider,
    error::ProviderError,
    gemini::GeminiProvider,
    openai::OpenAIProvider,
    qwen::{QwenProvider, ToolCallParser},
    Provider,
};
use crate::config::credentials::KeySource;
use crate::config::{Config, OpenAICompatibleConfig, ProviderConfig, QwenProviderConfig};
use anyhow::{Context, Result};
use async_trait::async_trait;
use std::sync::Arc;

// ── Failover provider ──────────────────────────────────────────────────────────

/// A `Provider` wrapper that retries with secondary providers on transient errors.
///
/// On `RateLimitExceeded`, `Timeout`, or 5xx `ApiError`, it logs `[FAILOVER]`
/// and calls the next provider in the chain, with that provider's own
/// default model.
///
/// The agent loop does not use this: its `[fallback]` (see
/// `AgentService::with_fallback`) also covers context overflows, after
/// compaction has had its chance, which a provider wrapper cannot see.
pub struct FailoverProvider {
    chain: Vec<Arc<dyn Provider>>,
}

impl FailoverProvider {
    /// Build a failover chain. At least two providers are required.
    pub fn new(chain: Vec<Arc<dyn Provider>>) -> Self {
        assert!(!chain.is_empty(), "failover chain must not be empty");
        Self { chain }
    }

    /// `request` as provider `index` of the chain should receive it: a
    /// secondary provider gets its own model, never the primary's (a local
    /// model name means nothing to a cloud API).
    fn request_for(
        &self,
        index: usize,
        request: &super::types::LLMRequest,
    ) -> super::types::LLMRequest {
        let mut request = request.clone();
        if index > 0 {
            request.model = self.chain[index].default_model().to_string();
        }
        request
    }

    /// Whether `err` moves `request` on to the next provider. Never with
    /// images: which provider may receive them is decided by the agent
    /// (`agent::images::plan_images`), for one provider at a time.
    fn moves_on(err: &ProviderError, request: &super::types::LLMRequest) -> bool {
        Self::is_failover_error(err) && !request.has_images()
    }

    fn is_failover_error(err: &ProviderError) -> bool {
        matches!(
            err,
            ProviderError::RateLimitExceeded(_)
                | ProviderError::Timeout(_)
                | ProviderError::HttpError(_)
        ) || matches!(err, ProviderError::ApiError { status, .. } if *status >= 500)
    }
}

#[async_trait]
impl Provider for FailoverProvider {
    async fn complete(
        &self,
        request: super::types::LLMRequest,
    ) -> super::error::Result<super::types::LLMResponse> {
        let mut last_err = ProviderError::InvalidRequest("empty failover chain".to_string());
        for (i, provider) in self.chain.iter().enumerate() {
            match provider.complete(self.request_for(i, &request)).await {
                Ok(resp) => return Ok(resp),
                Err(e) if Self::moves_on(&e, &request) => {
                    tracing::warn!(
                        "[FAILOVER] provider '{}' (index {}) failed: {}; trying next",
                        provider.name(),
                        i,
                        e
                    );
                    last_err = e;
                }
                Err(e) => return Err(e),
            }
        }
        Err(last_err)
    }

    async fn stream(
        &self,
        request: super::types::LLMRequest,
    ) -> super::error::Result<super::r#trait::ProviderStream> {
        let mut last_err = ProviderError::InvalidRequest("empty failover chain".to_string());
        for (i, provider) in self.chain.iter().enumerate() {
            match provider.stream(self.request_for(i, &request)).await {
                Ok(s) => return Ok(s),
                Err(e) if Self::moves_on(&e, &request) => {
                    tracing::warn!(
                        "[FAILOVER] provider '{}' (index {}) stream failed: {}; trying next",
                        provider.name(),
                        i,
                        e
                    );
                    last_err = e;
                }
                Err(e) => return Err(e),
            }
        }
        Err(last_err)
    }

    fn name(&self) -> &str {
        self.chain.first().map(|p| p.name()).unwrap_or("failover")
    }

    fn is_local(&self) -> bool {
        self.chain.iter().all(|p| p.is_local())
    }

    fn vision(&self, model: &str) -> super::capability::Cap {
        self.chain
            .first()
            .map(|p| p.vision(model))
            .unwrap_or_default()
    }

    async fn describe_model(&self, model: &str) {
        if let Some(first) = self.chain.first() {
            first.describe_model(model).await;
        }
    }

    fn relay(&self, model: &str) -> super::vision::Relay {
        self.chain
            .first()
            .map(|p| p.relay(model))
            .unwrap_or_default()
    }

    fn endpoint(&self) -> String {
        self.chain.first().map(|p| p.endpoint()).unwrap_or_default()
    }

    fn fingerprint(&self, model: &str) -> Option<super::capability::Fingerprint> {
        self.chain.first().and_then(|p| p.fingerprint(model))
    }

    fn image_tokens(&self, model: &str) -> Option<u32> {
        self.chain.first().and_then(|p| p.image_tokens(model))
    }

    fn default_model(&self) -> &str {
        self.chain.first().map(|p| p.default_model()).unwrap_or("")
    }

    fn supported_models(&self) -> Vec<String> {
        self.chain
            .iter()
            .flat_map(|p| p.supported_models())
            .collect()
    }

    fn context_window(&self, model: &str) -> Option<u32> {
        self.chain.first().and_then(|p| p.context_window(model))
    }

    fn calculate_cost(&self, model: &str, input_tokens: u32, output_tokens: u32) -> f64 {
        self.chain
            .first()
            .map(|p| p.calculate_cost(model, input_tokens, output_tokens))
            .unwrap_or(0.0)
    }
}

/// Create a provider based on configuration with fallback priority
///
/// Priority order:
/// 1. Qwen (if configured with credentials)
/// 2. Ollama native (if `providers.ollama` is configured)
/// 3. OpenAI / OpenAI-compatible local (LM Studio, Ollama via `/v1`, LocalAI)
/// 4. Gemini (Google AI Studio - Gemini and Gemma models)
/// 5. Azure OpenAI (if `providers.azure` is configured)
/// 6. Anthropic (default fallback)
///
/// Ollama sits between Qwen and OpenAI so that existing setups using only
/// `providers.openai.base_url` (LM Studio, Ollama-via-compat) keep resolving
/// exactly as before when `providers.ollama` is absent.
///
/// Azure sits just before the Anthropic fallback: `providers.azure` was
/// previously fully modeled and settable (including via
/// `AZURE_OPENAI_KEY`/`AZURE_OPENAI_ENDPOINT`) but silently ignored here -
/// a user who configured only Azure got no error naming the problem, either
/// picking up an unrelated provider or landing on the generic "No provider
/// configured" message, which doesn't mention Azure at all.
pub fn create_provider(config: &Config) -> Result<Arc<dyn Provider>> {
    // `[providers] primary` names the main provider explicitly.
    if let Some(primary) = &config.providers.primary {
        return create_named_provider(config, primary)
            .with_context(|| format!("[providers] primary = \"{primary}\""));
    }

    // A named OpenAI-compatible instance is only present when the user
    // added one, so trying them first changes nothing for other configs.
    if let Some((name, instance)) = config
        .providers
        .openai_compatible
        .iter()
        .find(|(_, cfg)| cfg.enabled)
    {
        return create_openai_compatible(name, instance);
    }

    // Try Qwen first
    if let Some(provider) = try_create_qwen(config)? {
        return Ok(provider);
    }

    // Try native Ollama
    if let Some(provider) = try_create_ollama(config)? {
        return Ok(provider);
    }

    // Try in-process llama.cpp (loads a local .gguf file directly)
    if let Some(provider) = try_create_llama_cpp(config)? {
        return Ok(provider);
    }

    // Try OpenAI
    if let Some(provider) = try_create_openai(config)? {
        return Ok(provider);
    }

    // Try Gemini (also serves Gemma models via the same API)
    if let Some(provider) = try_create_gemini(config)? {
        return Ok(provider);
    }

    // Try Azure OpenAI
    if let Some(provider) = try_create_azure(config)? {
        return Ok(provider);
    }

    // Fall back to Anthropic
    create_anthropic(config)
}

/// Create the provider named `name` from its `[providers.<name>]` section,
/// for roles other than the main provider (the `[fallback]` provider).
///
/// Unlike [`create_provider`], which takes the first configured provider in
/// priority order, this builds exactly the one asked for, and fails when it
/// is not configured.
pub fn create_named_provider(config: &Config, name: &str) -> Result<Arc<dyn Provider>> {
    let instance_name = name.trim();
    let instance_name = instance_name
        .strip_prefix("openai_compatible.")
        .unwrap_or(instance_name);
    if let Some(instance) = config.providers.openai_compatible.get(instance_name) {
        if !instance.enabled {
            anyhow::bail!(
                "provider '{instance_name}' is disabled \
                 ([providers.openai_compatible.{instance_name}] enabled = false)"
            );
        }
        return create_openai_compatible(instance_name, instance);
    }
    let key = name.trim().to_ascii_lowercase().replace('-', "_");
    let provider = match key.as_str() {
        "anthropic" => return create_anthropic(config),
        "openai" => try_create_openai(config)?,
        "gemini" => try_create_gemini(config)?,
        "azure" => try_create_azure(config)?,
        "qwen" => try_create_qwen(config)?,
        "ollama" => try_create_ollama(config)?,
        "llama_cpp" | "llamacpp" => try_create_llama_cpp(config)?,
        _ => anyhow::bail!(
            "unknown provider '{name}'; use anthropic, openai, gemini, azure, qwen, ollama, \
             llama_cpp or the name of a [providers.openai_compatible.<name>] section"
        ),
    };
    provider.with_context(|| {
        format!("provider '{name}' is not configured (add an enabled [providers.{key}] section)")
    })
}

/// Try to create the Azure OpenAI provider if configured and enabled.
///
/// `providers.azure.base_url` is expected to be the full deployment
/// endpoint (e.g. `https://{resource}.openai.azure.com/openai/deployments/
/// {deployment}/chat/completions?api-version=2024-02-15-preview`), matching
/// how every other provider's `base_url` override is used in this factory -
/// not just the bare resource name.
fn try_create_azure(config: &Config) -> Result<Option<Arc<dyn Provider>>> {
    let azure_config = match &config.providers.azure {
        Some(cfg) if cfg.enabled => cfg,
        _ => return Ok(None),
    };

    let api_key = match &azure_config.api_key {
        Some(key) => key.clone(),
        None => return Ok(None),
    };
    let base_url = match &azure_config.base_url {
        Some(url) => url.clone(),
        None => return Ok(None),
    };

    tracing::info!("Using Azure OpenAI provider");

    let mut provider =
        AzureOpenAIProvider::with_endpoint(api_key, base_url).with_images(azure_config.images);
    if let Some(model) = &azure_config.default_model {
        tracing::info!("Using custom default model: {}", model);
        provider = provider.with_default_model(model.clone());
    }

    Ok(Some(Arc::new(provider)))
}

/// Try to create Gemini provider if configured and enabled.
///
/// Serves both Gemini models and Google's open-weight Gemma models (Gemma 3,
/// Gemma 4) through the same API — configuring `providers.gemini` is enough
/// to run Gemma 4 remotely without local Ollama inference.
fn try_create_gemini(config: &Config) -> Result<Option<Arc<dyn Provider>>> {
    let gemini_config = match &config.providers.gemini {
        Some(cfg) if cfg.enabled => cfg,
        _ => return Ok(None),
    };

    let api_key = match &gemini_config.api_key {
        Some(key) => key.clone(),
        None => return Ok(None),
    };

    tracing::info!("Using Gemini provider");

    let mut provider = match &gemini_config.base_url {
        Some(base_url) => GeminiProvider::with_base_url(api_key, base_url.clone()),
        None => GeminiProvider::new(api_key),
    }
    .with_images(gemini_config.images);

    if let Some(model) = &gemini_config.default_model {
        tracing::info!("Using custom default model: {}", model);
        provider = provider.with_default_model(model.clone());
    }

    Ok(Some(Arc::new(provider)))
}

/// Try to create the native Ollama provider if `providers.ollama` is configured.
#[cfg(feature = "ollama")]
fn try_create_ollama(config: &Config) -> Result<Option<Arc<dyn Provider>>> {
    let ollama_config = match &config.providers.ollama {
        Some(cfg) if cfg.enabled => cfg,
        _ => return Ok(None),
    };

    tracing::info!("Using native Ollama at: {}", ollama_config.host);
    if let Some(model) = &ollama_config.default_model {
        tracing::info!("Using custom default model: {}", model);
    }

    Ok(Some(Arc::new(ollama_provider_from_config(
        ollama_config,
        None,
    ))))
}

/// Build a fully-configured `OllamaProvider` from `[providers.ollama]`:
/// host, default model, keep_alive, num_ctx, sampling, and the per-model
/// overrides map. `model_override` replaces the config's `default_model`
/// (used when the user picks a model at runtime).
///
/// This is THE construction path for Ollama providers. The TUI's Ctrl+W
/// model switch used to build a bare `OllamaProvider::new(host)` instead,
/// silently dropping every configured setting - most damagingly the
/// per-model `num_ctx`, so a switched-to model ran at the 8192-token
/// default and reasoning models exhausted their window mid-turn. Any new
/// call site must go through here so the two paths can't drift again.
#[cfg(feature = "ollama")]
pub fn ollama_provider_from_config(
    cfg: &crate::config::OllamaProviderConfig,
    model_override: Option<&str>,
) -> super::ollama::OllamaProvider {
    use super::ollama::{ModelOverrides, OllamaProvider};

    let mut provider = OllamaProvider::new(cfg.host.clone());

    let model = model_override
        .map(str::to_string)
        .or_else(|| cfg.default_model.clone());
    if let Some(model) = model {
        provider = provider.with_default_model(model);
    }
    if let Some(keep_alive) = &cfg.keep_alive {
        provider = provider.with_keep_alive(keep_alive);
    }
    if let Some(num_ctx) = cfg.num_ctx {
        provider = provider.with_num_ctx(num_ctx);
    }
    provider = provider
        .with_sampling(cfg.temperature, cfg.top_p, cfg.top_k)
        .with_images(cfg.images);
    if let Some(think) = &cfg.think {
        provider = provider.with_think(think.as_str());
    }

    // Per-model overrides: each `[providers.ollama.models."<name>"]` entry
    // becomes a ModelOverrides that wins field-by-field over the defaults above
    // for that model only. This is what lets ornith and qwen coexist with
    // different tuning instead of one global set degrading the other.
    if !cfg.models.is_empty() {
        let per_model = cfg
            .models
            .iter()
            .map(|(name, m)| {
                (
                    name.clone(),
                    ModelOverrides {
                        images: m.images,
                        ..ModelOverrides::from_config(
                            m.temperature,
                            m.top_p,
                            m.top_k,
                            m.num_ctx,
                            m.keep_alive.as_deref(),
                            m.think.as_ref().map(|t| t.as_str()),
                        )
                    },
                )
            })
            .collect();
        provider = provider.with_per_model(per_model);
    }

    provider
}

/// Without the `ollama` feature compiled in, a configured `providers.ollama`
/// section is not silently ignored - it's a clear error pointing at the
/// missing feature, rather than an unexplained fallback to another provider.
#[cfg(not(feature = "ollama"))]
fn try_create_ollama(config: &Config) -> Result<Option<Arc<dyn Provider>>> {
    if config.providers.ollama.is_some() {
        anyhow::bail!(
            "providers.ollama is configured, but this build of crustly was compiled \
             without the 'ollama' feature. Rebuild with `--features ollama` (or `all-llm`)."
        );
    }
    Ok(None)
}

/// Try to create the in-process llama.cpp provider if `providers.llama_cpp`
/// is configured. Unlike every other `try_create_*` here, this one loads a
/// model file (a multi-second-to-tens-of-seconds operation depending on
/// size/disk speed) rather than just constructing an HTTP client - see
/// `docs/plans/llama-cpp-integration.md` §4.5.
#[cfg(feature = "llama-cpp")]
fn try_create_llama_cpp(config: &Config) -> Result<Option<Arc<dyn Provider>>> {
    let llama_cpp_config = match &config.providers.llama_cpp {
        Some(cfg) if cfg.enabled => cfg,
        _ => return Ok(None),
    };

    tracing::info!(
        "Loading llama.cpp model: {}",
        llama_cpp_config.model_path.display()
    );

    let provider = super::llama_cpp::LlamaCppProvider::new(llama_cpp_config)
        .context("Failed to create llama.cpp provider")?;

    Ok(Some(Arc::new(provider)))
}

/// Without the `llama-cpp` feature compiled in, a configured
/// `providers.llama_cpp` section is not silently ignored - same rationale
/// as `try_create_ollama`'s `not(feature = "ollama")` branch above.
#[cfg(not(feature = "llama-cpp"))]
fn try_create_llama_cpp(config: &Config) -> Result<Option<Arc<dyn Provider>>> {
    if config.providers.llama_cpp.is_some() {
        anyhow::bail!(
            "providers.llama_cpp is configured, but this build of crustly was compiled \
             without the 'llama-cpp' feature. Rebuild with `--features llama-cpp`."
        );
    }
    Ok(None)
}

/// Try to create Qwen provider if configured and enabled.
fn try_create_qwen(config: &Config) -> Result<Option<Arc<dyn Provider>>> {
    let qwen_config = match &config.providers.qwen {
        Some(cfg) if cfg.enabled => cfg,
        _ => return Ok(None),
    };

    // Local Qwen (vLLM, LM Studio, etc.)
    if let Some(base_url) = &qwen_config.base_url {
        tracing::info!("Using local Qwen at: {}", base_url);

        let provider = configure_qwen(QwenProvider::local(base_url.clone()), qwen_config);
        return Ok(Some(Arc::new(provider)));
    }

    // DashScope cloud API
    if let Some(api_key) = &qwen_config.api_key {
        let region = qwen_config.region.as_deref().unwrap_or("intl");

        let provider_base = match region {
            "cn" => {
                tracing::info!("Using DashScope China (Beijing)");
                QwenProvider::dashscope_cn(api_key.clone())
            }
            _ => {
                tracing::info!("Using DashScope International (Singapore)");
                QwenProvider::dashscope_intl(api_key.clone())
            }
        };

        let provider = configure_qwen(provider_base, qwen_config);
        return Ok(Some(Arc::new(provider)));
    }

    Ok(None)
}

/// Configure Qwen provider with tool parser, thinking mode, and model
fn configure_qwen(provider: QwenProvider, config: &QwenProviderConfig) -> QwenProvider {
    let mut provider = provider.with_images(config.images);
    // Set tool parser
    if let Some(parser) = &config.tool_parser {
        let tool_parser = match parser.as_str() {
            "openai" => ToolCallParser::OpenAI,
            "native" | "qwen" => ToolCallParser::NativeQwen,
            _ => ToolCallParser::Hermes,
        };
        provider = provider.with_tool_parser(tool_parser);
        tracing::info!("Using tool parser: {:?}", tool_parser);
    } else if config
        .default_model
        .as_deref()
        .is_some_and(|m| m.to_lowercase().contains("coder-next"))
    {
        // Qwen3-Coder-Next's recommended vLLM/SGLang serving recipe
        // (`--tool-call-parser qwen3_coder --enable-auto-tool-choice`)
        // returns tool calls via the structured OpenAI `tool_calls` field,
        // not the Hermes `<tool_call>` text tags that `QwenProvider::local`
        // otherwise defaults to for local deployments - so an explicit
        // override is needed here to match that server behavior.
        provider = provider.with_tool_parser(ToolCallParser::OpenAI);
        tracing::info!("Auto-selected OpenAI tool parser for Qwen3-Coder-Next");
    }

    // Set thinking mode
    if config.enable_thinking {
        provider = provider.with_thinking(true);
        tracing::info!("🧠 Qwen3 thinking mode enabled");

        if let Some(budget) = config.thinking_budget {
            provider = provider.with_thinking_budget(budget);
            tracing::info!("Thinking budget: {} tokens", budget);
        }
    }

    // Set custom model
    if let Some(model) = &config.default_model {
        tracing::info!("Using custom default model: {}", model);
        provider = provider.with_default_model(model.clone());
    }

    // Sampling overrides (top_p/top_k/repetition_penalty). Unset fields fall
    // back to Qwen's model-family-aware recommended defaults.
    if config.top_p.is_some() || config.top_k.is_some() || config.repetition_penalty.is_some() {
        provider = provider.with_sampling(config.top_p, config.top_k, config.repetition_penalty);
    }

    provider
}

/// Try to create OpenAI provider if configured and enabled.
fn try_create_openai(config: &Config) -> Result<Option<Arc<dyn Provider>>> {
    let openai_config = match &config.providers.openai {
        Some(cfg) if cfg.enabled => cfg,
        _ => return Ok(None),
    };

    // OpenAI-compatible server (LM Studio, Ollama, OpenRouter, ...). The
    // README's `/v1` base form is completed to the Chat Completions
    // endpoint; a configured key is sent (it used to be dropped whenever a
    // base_url was set, so authenticated servers always answered 401).
    if let Some(base_url) = &openai_config.base_url {
        let url = super::openai_compatible::normalize_legacy_base_url(base_url);
        tracing::info!("Using OpenAI-compatible endpoint at: {}", url);

        let source = config
            .providers
            .key_sources
            .get("openai")
            .map(|p| p.source)
            .unwrap_or(KeySource::ConfigFile);
        let key = openai_config
            .api_key
            .as_ref()
            .filter(|k| !k.trim().is_empty());
        let provider = match key_for_base_url(&url, key.is_some(), source) {
            BaseUrlKey::Send => {
                if source != KeySource::ConfigFile {
                    tracing::info!(
                        "Sending the OpenAI key from the {} to {}",
                        source.label(),
                        reqwest::Url::parse(&url)
                            .ok()
                            .and_then(|u| u.host_str().map(str::to_string))
                            .unwrap_or_default()
                    );
                }
                OpenAIProvider::with_base_url(key.cloned().unwrap_or_default(), url)
            }
            BaseUrlKey::Withheld if config.providers.openai_config_file_key.is_some() => {
                // The section's own key, written next to the URL it goes
                // to, is the one meant for this server.
                tracing::info!(
                    "Not sending the OpenAI key from the {} to {url}; sending api_key from \
                     [providers.openai] instead",
                    source.label()
                );
                OpenAIProvider::with_base_url(
                    config
                        .providers
                        .openai_config_file_key
                        .clone()
                        .unwrap_or_default(),
                    url,
                )
            }
            BaseUrlKey::Withheld => {
                tracing::warn!(
                    "Not sending the OpenAI key from the {} to {url}: plain HTTP to another \
                     machine would expose it. Use https, or set api_key in [providers.openai] \
                     to send a key to this server.",
                    source.label()
                );
                OpenAIProvider::local(url)
            }
            BaseUrlKey::None => OpenAIProvider::local(url),
        };
        return Ok(Some(Arc::new(configure_openai(provider, openai_config))));
    }

    // Official OpenAI API
    if let Some(api_key) = &openai_config.api_key {
        tracing::info!("Using OpenAI provider");

        let provider = configure_openai(OpenAIProvider::new(api_key.clone()), openai_config);
        return Ok(Some(Arc::new(provider)));
    }

    Ok(None)
}

/// Whether `[providers.openai]` sends its key to a custom `base_url`.
#[derive(Debug, PartialEq, Eq)]
enum BaseUrlKey {
    Send,
    /// A key from the environment or keyring, over plain HTTP to another
    /// machine: not sent. Such a key is often the cloud OpenAI key, kept for
    /// other tools.
    Withheld,
    None,
}

/// HTTPS: the key is sent (the README's OpenRouter and Groq setups pass it
/// in `OPENAI_API_KEY`). Plain HTTP on this machine: sent, it does not
/// leave it. Plain HTTP to another host: only a key written in the
/// section, next to the URL it goes to.
fn key_for_base_url(url: &str, has_key: bool, source: KeySource) -> BaseUrlKey {
    if !has_key {
        return BaseUrlKey::None;
    }
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return BaseUrlKey::Send;
    };
    let cleartext_remote =
        parsed.scheme() == "http" && !super::openai_compatible::endpoint_is_loopback(&parsed);
    if cleartext_remote && source != KeySource::ConfigFile {
        BaseUrlKey::Withheld
    } else {
        BaseUrlKey::Send
    }
}

/// Build the named OpenAI-compatible instance `name` (strict mode).
fn create_openai_compatible(
    name: &str,
    instance: &OpenAICompatibleConfig,
) -> Result<Arc<dyn Provider>> {
    use super::openai_compatible as oc;
    let endpoint = oc::normalize_chat_endpoint(&instance.endpoint)
        .map_err(|e| anyhow::anyhow!("[providers.openai_compatible.{name}] endpoint: {e}"))?;
    let key = oc::resolve_api_key_from_system(name, instance);
    for warning in oc::exposure_warnings(&endpoint, key.is_some()) {
        tracing::warn!("{name}: {warning}");
    }
    let local = instance
        .local
        .unwrap_or_else(|| oc::endpoint_is_local(&endpoint));
    tracing::info!(
        "Using OpenAI-compatible instance '{}' at {} ({}, key: {})",
        name,
        endpoint,
        if local { "local" } else { "remote" },
        key.as_ref().map_or("none", |k| k.source.label())
    );
    let provider = OpenAIProvider::compatible(
        name,
        endpoint,
        key.map(oc::ResolvedKey::into_value),
        instance.model_label(name),
        oc::HttpTimeouts::from(&instance.timeouts),
        local,
        instance.context_window,
    )
    .with_images(instance.images);
    if instance.discover {
        provider.spawn_context_discovery();
    }
    Ok(Arc::new(provider))
}

/// Configure OpenAI provider with custom model
fn configure_openai(provider: OpenAIProvider, config: &ProviderConfig) -> OpenAIProvider {
    let mut provider = provider.with_images(config.images);
    if let Some(model) = &config.default_model {
        tracing::info!("Using custom default model: {}", model);
        provider = provider.with_default_model(model.clone());
    }
    provider
}

/// What to do when neither a file nor the environment gives a provider.
fn no_provider_message(config: &Config) -> String {
    let file = config
        .origin
        .only
        .clone()
        .or_else(Config::system_config_path)
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "config.toml".to_string());
    format!(
        "No provider configured.\n\n\
         Add one to {file}, for example a local OpenAI-compatible server (no key needed):\n  \
         [providers.openai_compatible.local]\n  \
         endpoint = \"http://127.0.0.1:8080/v1\"\n  \
         default_model = \"your-model\"\n\n\
         Or set one of:\n  \
         - ANTHROPIC_API_KEY for Claude\n  \
         - OPENAI_API_KEY for OpenAI/GPT\n  \
         - OPENAI_BASE_URL for local LLMs (LM Studio, Ollama)\n  \
         - GEMINI_API_KEY for Google Gemini/Gemma\n  \
         - QWEN_BASE_URL for local Qwen (vLLM)\n  \
         - DASHSCOPE_API_KEY for DashScope cloud\n\n\
         `crustly config` shows which files are read."
    )
}

/// Create Anthropic provider (default fallback)
fn create_anthropic(config: &Config) -> Result<Arc<dyn Provider>> {
    let anthropic_config = config
        .providers
        .anthropic
        .as_ref()
        .with_context(|| no_provider_message(config))?;

    // Anthropic is the terminal fallback, so a disabled one cannot quietly fall
    // through to another provider the way the others can - it must say so, rather
    // than fail later with a misleading "API key not set".
    if !anthropic_config.enabled {
        anyhow::bail!(
            "No provider is enabled. `providers.anthropic` is the last fallback and it \
             has `enabled = false`.\n\nEnable a provider in config.toml, or remove its \
             `enabled = false`."
        );
    }

    let api_key = anthropic_config
        .api_key
        .as_ref()
        .context("Anthropic API key not set")?
        .clone();

    tracing::info!("Using Anthropic provider");

    Ok(Arc::new(
        AnthropicProvider::new(api_key).with_images(anthropic_config.images),
    ))
}

#[cfg(test)]
mod tests {
    use super::super::{
        error::{ProviderError, Result as ProviderResult},
        r#trait::ProviderStream,
        types::{ContentBlock, LLMRequest, LLMResponse, StopReason, TokenUsage},
    };
    use super::*;
    use crate::config::{Config, ProviderConfig, ProviderConfigs, QwenProviderConfig};

    #[test]
    fn a_cloud_key_is_not_sent_in_clear_text_to_another_machine() {
        use KeySource::*;
        let lan = "http://192.168.1.20:1234/v1/chat/completions";
        let local = "http://localhost:1234/v1/chat/completions";
        let tls = "https://openrouter.ai/api/v1/chat/completions";
        assert_eq!(
            key_for_base_url(lan, true, Environment),
            BaseUrlKey::Withheld
        );
        assert_eq!(key_for_base_url(lan, true, Keyring), BaseUrlKey::Withheld);
        assert_eq!(key_for_base_url(lan, true, ConfigFile), BaseUrlKey::Send);
        for source in [Environment, Keyring, ConfigFile] {
            assert_eq!(key_for_base_url(local, true, source), BaseUrlKey::Send);
            assert_eq!(key_for_base_url(tls, true, source), BaseUrlKey::Send);
            assert_eq!(key_for_base_url(lan, false, source), BaseUrlKey::None);
        }
    }
    use async_trait::async_trait;
    use std::sync::atomic::{AtomicUsize, Ordering};

    // ── Mock providers for T063 ────────────────────────────────────────────────

    /// Always fails with a rate-limit error.
    struct RateLimitedProvider;

    #[async_trait]
    impl Provider for RateLimitedProvider {
        async fn complete(&self, _req: LLMRequest) -> ProviderResult<LLMResponse> {
            Err(ProviderError::RateLimitExceeded("mock 429".to_string()))
        }
        async fn stream(&self, _req: LLMRequest) -> ProviderResult<ProviderStream> {
            Err(ProviderError::RateLimitExceeded("mock 429".to_string()))
        }
        fn name(&self) -> &str {
            "mock-primary"
        }
        fn default_model(&self) -> &str {
            "mock"
        }
        fn supported_models(&self) -> Vec<String> {
            vec!["mock".to_string()]
        }
        fn context_window(&self, _model: &str) -> Option<u32> {
            Some(4096)
        }
        fn calculate_cost(&self, _model: &str, _in: u32, _out: u32) -> f64 {
            0.0
        }
    }

    /// Succeeds and increments a call counter.
    struct SucceedingProvider {
        calls: Arc<AtomicUsize>,
    }

    #[async_trait]
    impl Provider for SucceedingProvider {
        async fn complete(&self, _req: LLMRequest) -> ProviderResult<LLMResponse> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(LLMResponse {
                id: "test-id".to_string(),
                model: "mock-secondary".to_string(),
                content: vec![ContentBlock::Text {
                    text: "ok".to_string(),
                }],
                stop_reason: Some(StopReason::EndTurn),
                usage: TokenUsage {
                    input_tokens: 1,
                    output_tokens: 1,
                },
                cache_metrics: None,
                perf_metrics: None,
            })
        }
        async fn stream(&self, _req: LLMRequest) -> ProviderResult<ProviderStream> {
            Err(ProviderError::InvalidRequest(
                "streaming not implemented in mock".to_string(),
            ))
        }
        fn name(&self) -> &str {
            "mock-secondary"
        }
        fn default_model(&self) -> &str {
            "mock"
        }
        fn supported_models(&self) -> Vec<String> {
            vec!["mock".to_string()]
        }
        fn context_window(&self, _model: &str) -> Option<u32> {
            Some(4096)
        }
        fn calculate_cost(&self, _model: &str, _in: u32, _out: u32) -> f64 {
            0.0
        }
    }

    #[tokio::test]
    async fn test_failover_on_rate_limit_tries_next_provider() {
        let counter = Arc::new(AtomicUsize::new(0));
        let primary: Arc<dyn Provider> = Arc::new(RateLimitedProvider);
        let secondary: Arc<dyn Provider> = Arc::new(SucceedingProvider {
            calls: counter.clone(),
        });

        let failover = FailoverProvider::new(vec![primary, secondary]);
        let req = LLMRequest::new("mock", vec![]);

        let result = failover.complete(req).await;

        assert!(result.is_ok(), "failover should succeed via secondary");
        assert_eq!(
            counter.load(Ordering::SeqCst),
            1,
            "secondary must be called once"
        );
    }

    /// Provider that records the model each request names.
    struct ModelRecorder {
        models: std::sync::Mutex<Vec<String>>,
    }

    #[async_trait]
    impl Provider for ModelRecorder {
        async fn complete(&self, req: LLMRequest) -> ProviderResult<LLMResponse> {
            self.models.lock().unwrap().push(req.model.clone());
            SucceedingProvider {
                calls: Arc::new(AtomicUsize::new(0)),
            }
            .complete(req)
            .await
        }
        async fn stream(&self, _req: LLMRequest) -> ProviderResult<ProviderStream> {
            Err(ProviderError::InvalidRequest("no streaming".to_string()))
        }
        fn name(&self) -> &str {
            "cloud"
        }
        fn default_model(&self) -> &str {
            "cloud-model"
        }
        fn supported_models(&self) -> Vec<String> {
            vec!["cloud-model".to_string()]
        }
        fn context_window(&self, _model: &str) -> Option<u32> {
            Some(200_000)
        }
        fn calculate_cost(&self, _model: &str, _in: u32, _out: u32) -> f64 {
            0.0
        }
    }

    /// A secondary provider gets its own model: the primary's local model
    /// name means nothing to it.
    #[tokio::test]
    async fn test_failover_sends_the_secondary_its_own_model() {
        let secondary = Arc::new(ModelRecorder {
            models: std::sync::Mutex::new(Vec::new()),
        });
        let failover = FailoverProvider::new(vec![
            Arc::new(RateLimitedProvider) as Arc<dyn Provider>,
            secondary.clone(),
        ]);

        failover
            .complete(LLMRequest::new("qwen2.5-coder:7b", vec![]))
            .await
            .unwrap();

        assert_eq!(*secondary.models.lock().unwrap(), vec!["cloud-model"]);
    }

    #[test]
    fn named_providers_must_be_known_and_configured() {
        let config = Config::default();
        let unknown = create_named_provider(&config, "skynet")
            .err()
            .unwrap()
            .to_string();
        assert!(unknown.contains("unknown provider 'skynet'"), "{unknown}");

        let missing = format!(
            "{:#}",
            create_named_provider(&config, "gemini").err().unwrap()
        );
        assert!(missing.contains("not configured"), "{missing}");
    }

    #[tokio::test]
    async fn test_failover_all_fail_returns_last_error() {
        let p1: Arc<dyn Provider> = Arc::new(RateLimitedProvider);
        let p2: Arc<dyn Provider> = Arc::new(RateLimitedProvider);
        let failover = FailoverProvider::new(vec![p1, p2]);

        let result = failover.complete(LLMRequest::new("mock", vec![])).await;
        assert!(
            result.is_err(),
            "should propagate error when all providers fail"
        );
        let err = result.unwrap_err();
        assert!(matches!(err, ProviderError::RateLimitExceeded(_)));
    }

    #[test]
    fn test_create_provider_with_anthropic() {
        let config = Config {
            providers: ProviderConfigs {
                anthropic: Some(ProviderConfig {
                    enabled: true,
                    api_key: Some("test-key".to_string()),
                    base_url: None,
                    default_model: None,
                    images: Default::default(),
                }),
                ..Default::default()
            },
            ..Default::default()
        };

        let result = create_provider(&config);
        assert!(result.is_ok());
        let provider = result.unwrap();
        assert_eq!(provider.name(), "anthropic");
    }

    #[test]
    fn test_create_provider_with_openai() {
        let config = Config {
            providers: ProviderConfigs {
                openai: Some(ProviderConfig {
                    enabled: true,
                    api_key: Some("test-key".to_string()),
                    base_url: None,
                    default_model: None,
                    images: Default::default(),
                }),
                anthropic: Some(ProviderConfig {
                    enabled: true,
                    api_key: Some("anthropic-key".to_string()),
                    base_url: None,
                    default_model: None,
                    images: Default::default(),
                }),
                ..Default::default()
            },
            ..Default::default()
        };

        let result = create_provider(&config);
        assert!(result.is_ok());
        let provider = result.unwrap();
        assert_eq!(provider.name(), "openai");
    }

    /// Regression: `providers.azure` was fully modeled and settable
    /// (including via `AZURE_OPENAI_KEY`/`AZURE_OPENAI_ENDPOINT`) but
    /// `create_provider` never tried it - a user who configured only Azure
    /// silently fell through to whatever came next instead of getting
    /// Azure OpenAI.
    #[test]
    fn test_create_provider_with_azure() {
        let config = Config {
            providers: ProviderConfigs {
                azure: Some(ProviderConfig {
                    enabled: true,
                    api_key: Some("azure-key".to_string()),
                    base_url: Some(
                        "https://my-resource.openai.azure.com/openai/deployments/gpt-4/chat/completions?api-version=2024-02-15-preview"
                            .to_string(),
                    ),
                    default_model: None,
                    images: Default::default(),
                }),
                anthropic: Some(ProviderConfig {
                    enabled: true,
                    api_key: Some("anthropic-key".to_string()),
                    base_url: None,
                    default_model: None,
                    images: Default::default(),
                }),
                ..Default::default()
            },
            ..Default::default()
        };

        let result = create_provider(&config);
        assert!(result.is_ok());
        let provider = result.unwrap();
        assert_eq!(provider.name(), "azure-openai");
    }

    /// A disabled Azure config must not be selected despite having an
    /// api_key and base_url - it must fall through to the next provider.
    #[test]
    fn test_disabled_azure_falls_through_to_anthropic() {
        let config = Config {
            providers: ProviderConfigs {
                azure: Some(ProviderConfig {
                    enabled: false,
                    api_key: Some("azure-key".to_string()),
                    base_url: Some("https://my-resource.openai.azure.com/...".to_string()),
                    default_model: None,
                    images: Default::default(),
                }),
                anthropic: Some(ProviderConfig {
                    enabled: true,
                    api_key: Some("anthropic-key".to_string()),
                    base_url: None,
                    default_model: None,
                    images: Default::default(),
                }),
                ..Default::default()
            },
            ..Default::default()
        };

        let result = create_provider(&config);
        assert!(result.is_ok());
        assert_eq!(result.unwrap().name(), "anthropic");
    }

    #[test]
    fn test_create_provider_with_gemini() {
        let config = Config {
            providers: ProviderConfigs {
                gemini: Some(ProviderConfig {
                    enabled: true,
                    api_key: Some("test-key".to_string()),
                    base_url: None,
                    default_model: None,
                    images: Default::default(),
                }),
                anthropic: Some(ProviderConfig {
                    enabled: true,
                    api_key: Some("anthropic-key".to_string()),
                    base_url: None,
                    default_model: None,
                    images: Default::default(),
                }),
                ..Default::default()
            },
            ..Default::default()
        };

        let provider = create_provider(&config).expect("gemini should be selected");
        assert_eq!(provider.name(), "gemini");
        assert_eq!(provider.default_model(), "gemini-2.5-flash");
    }

    #[test]
    fn test_create_provider_with_gemini_custom_base_url_and_model() {
        let config = Config {
            providers: ProviderConfigs {
                gemini: Some(ProviderConfig {
                    enabled: true,
                    api_key: Some("test-key".to_string()),
                    base_url: Some("https://gemini-proxy.internal/v1beta".to_string()),
                    default_model: Some("gemma-4-31b-it".to_string()),
                    images: Default::default(),
                }),
                ..Default::default()
            },
            ..Default::default()
        };

        let provider = create_provider(&config).expect("gemini should be selected");
        assert_eq!(provider.name(), "gemini");
        assert_eq!(provider.default_model(), "gemma-4-31b-it");
    }

    #[test]
    fn gemini_without_api_key_falls_through_to_anthropic() {
        let config = Config {
            providers: ProviderConfigs {
                gemini: Some(ProviderConfig {
                    enabled: true,
                    api_key: None,
                    base_url: None,
                    default_model: None,
                    images: Default::default(),
                }),
                anthropic: Some(ProviderConfig {
                    enabled: true,
                    api_key: Some("anthropic-key".to_string()),
                    base_url: None,
                    default_model: None,
                    images: Default::default(),
                }),
                ..Default::default()
            },
            ..Default::default()
        };

        let provider = create_provider(&config).expect("anthropic should be selected");
        assert_eq!(
            provider.name(),
            "anthropic",
            "gemini with no api_key must not be selected",
        );
    }

    #[test]
    fn disabled_gemini_is_skipped_in_favour_of_the_next_provider() {
        let config = Config {
            providers: ProviderConfigs {
                gemini: Some(ProviderConfig {
                    enabled: false,
                    api_key: Some("test-key".to_string()),
                    base_url: None,
                    default_model: None,
                    images: Default::default(),
                }),
                anthropic: Some(ProviderConfig {
                    enabled: true,
                    api_key: Some("anthropic-key".to_string()),
                    base_url: None,
                    default_model: None,
                    images: Default::default(),
                }),
                ..Default::default()
            },
            ..Default::default()
        };

        let provider = create_provider(&config).expect("anthropic should be selected");
        assert_eq!(
            provider.name(),
            "anthropic",
            "a disabled Gemini must not be selected despite having an api_key",
        );
    }

    /// Regression: `enabled = false` was read from config but never checked by the
    /// Qwen, OpenAI or Anthropic branches - only Ollama honoured it. A provider the
    /// user had explicitly turned off would still be selected, purely on the
    /// presence of an api_key/base_url, and would silently take over as soon as the
    /// provider above it in the priority order was removed.
    #[test]
    fn disabled_openai_is_skipped_in_favour_of_the_next_provider() {
        let config = Config {
            providers: ProviderConfigs {
                openai: Some(ProviderConfig {
                    enabled: false,
                    api_key: Some("test-key".to_string()),
                    base_url: None,
                    default_model: None,
                    images: Default::default(),
                }),
                anthropic: Some(ProviderConfig {
                    enabled: true,
                    api_key: Some("anthropic-key".to_string()),
                    base_url: None,
                    default_model: None,
                    images: Default::default(),
                }),
                ..Default::default()
            },
            ..Default::default()
        };

        let provider = create_provider(&config).expect("anthropic should be selected");
        assert_eq!(
            provider.name(),
            "anthropic",
            "a disabled OpenAI must not be selected despite having an api_key",
        );
    }

    #[test]
    fn disabled_qwen_is_skipped_in_favour_of_the_next_provider() {
        let config = Config {
            providers: ProviderConfigs {
                qwen: Some(QwenProviderConfig {
                    enabled: false,
                    base_url: Some("http://localhost:8000/v1".to_string()),
                    ..Default::default()
                }),
                anthropic: Some(ProviderConfig {
                    enabled: true,
                    api_key: Some("anthropic-key".to_string()),
                    base_url: None,
                    default_model: None,
                    images: Default::default(),
                }),
                ..Default::default()
            },
            ..Default::default()
        };

        let provider = create_provider(&config).expect("anthropic should be selected");
        assert_eq!(
            provider.name(),
            "anthropic",
            "a disabled Qwen must not be selected despite having a base_url",
        );
    }

    // Only meaningful with the feature compiled in: `try_create_llama_cpp`'s
    // `#[cfg(not(feature = "llama-cpp"))]` branch bails whenever
    // `providers.llama_cpp` is merely *present*, regardless of `enabled`
    // (mirroring `try_create_ollama`'s equivalent branch) - so this test
    // would fail for the wrong reason (an error, not a fallback) if compiled
    // without the feature. `absent_llama_cpp_config_does_not_affect_resolution`
    // below covers the always-compiled case.
    #[cfg(feature = "llama-cpp")]
    #[test]
    fn disabled_llama_cpp_is_skipped_in_favour_of_the_next_provider() {
        let config = Config {
            providers: ProviderConfigs {
                llama_cpp: Some(crate::config::LlamaCppProviderConfig {
                    enabled: false,
                    model_path: "/models/whatever.gguf".into(),
                    ..Default::default()
                }),
                anthropic: Some(ProviderConfig {
                    enabled: true,
                    api_key: Some("anthropic-key".to_string()),
                    base_url: None,
                    default_model: None,
                    images: Default::default(),
                }),
                ..Default::default()
            },
            ..Default::default()
        };

        let provider = create_provider(&config).expect("anthropic should be selected");
        assert_eq!(
            provider.name(),
            "anthropic",
            "a disabled llama_cpp config must not be selected despite having a model_path",
        );
    }

    /// Without `providers.llama_cpp` configured at all, resolution must be
    /// bit-for-bit identical to today - the mere presence of the
    /// `llama-cpp` feature (if compiled in) must not change anything.
    #[test]
    fn absent_llama_cpp_config_does_not_affect_resolution() {
        let config = Config {
            providers: ProviderConfigs {
                llama_cpp: None,
                anthropic: Some(ProviderConfig {
                    enabled: true,
                    api_key: Some("anthropic-key".to_string()),
                    base_url: None,
                    default_model: None,
                    images: Default::default(),
                }),
                ..Default::default()
            },
            ..Default::default()
        };

        let provider = create_provider(&config).expect("anthropic should be selected");
        assert_eq!(provider.name(), "anthropic");
    }

    /// Anthropic is the terminal fallback: disabling it cannot fall through to
    /// anything, so it must fail with an explanation rather than the misleading
    /// "Anthropic API key not set" it would otherwise hit.
    #[test]
    fn disabled_anthropic_fallback_fails_with_a_clear_message() {
        let config = Config {
            providers: ProviderConfigs {
                anthropic: Some(ProviderConfig {
                    enabled: false,
                    api_key: Some("anthropic-key".to_string()),
                    base_url: None,
                    default_model: None,
                    images: Default::default(),
                }),
                ..Default::default()
            },
            ..Default::default()
        };

        // `Arc<dyn Provider>` is not Debug, so `expect_err` is unavailable here.
        let msg = match create_provider(&config) {
            Ok(p) => panic!("expected an error, but got provider {:?}", p.name()),
            Err(e) => e.to_string(),
        };
        assert!(
            msg.contains("No provider is enabled"),
            "expected an explanation that nothing is enabled, got: {msg}"
        );
    }

    #[test]
    fn test_create_provider_with_qwen() {
        let config = Config {
            providers: ProviderConfigs {
                qwen: Some(QwenProviderConfig {
                    enabled: true,
                    api_key: Some("test-key".to_string()),
                    base_url: None,
                    default_model: None,
                    tool_parser: None,
                    enable_thinking: false,
                    thinking_budget: None,
                    region: None,
                    top_p: None,
                    top_k: None,
                    repetition_penalty: None,
                    images: Default::default(),
                }),
                ..Default::default()
            },
            ..Default::default()
        };

        let result = create_provider(&config);
        assert!(result.is_ok());
        let provider = result.unwrap();
        assert_eq!(provider.name(), "qwen");
    }

    /// Qwen3-Coder-Next's documented vLLM/SGLang serving recipe
    /// (`--tool-call-parser qwen3_coder --enable-auto-tool-choice`) emits
    /// tool calls via the structured OpenAI `tool_calls` field, so
    /// `configure_qwen` must not leave it on `QwenProvider::local`'s Hermes
    /// default when no explicit `tool_parser` is configured.
    #[test]
    fn configure_qwen_auto_selects_openai_parser_for_coder_next() {
        let config = QwenProviderConfig {
            enabled: true,
            api_key: None,
            base_url: Some("http://localhost:8000/v1".to_string()),
            default_model: Some("qwen3-coder-next".to_string()),
            tool_parser: None,
            enable_thinking: false,
            thinking_budget: None,
            region: None,
            top_p: None,
            top_k: None,
            repetition_penalty: None,
            images: Default::default(),
        };

        let provider = configure_qwen(
            QwenProvider::local(config.base_url.clone().unwrap()),
            &config,
        );

        assert_eq!(provider.tool_parser(), ToolCallParser::OpenAI);
    }

    /// An explicit `tool_parser` config always wins over the Coder-Next
    /// auto-selection - a user who deliberately picked Hermes should get it.
    #[test]
    fn configure_qwen_explicit_tool_parser_overrides_coder_next_auto_selection() {
        let config = QwenProviderConfig {
            enabled: true,
            api_key: None,
            base_url: Some("http://localhost:8000/v1".to_string()),
            default_model: Some("qwen3-coder-next".to_string()),
            tool_parser: Some("native".to_string()),
            enable_thinking: false,
            thinking_budget: None,
            region: None,
            top_p: None,
            top_k: None,
            repetition_penalty: None,
            images: Default::default(),
        };

        let provider = configure_qwen(
            QwenProvider::local(config.base_url.clone().unwrap()),
            &config,
        );

        assert_eq!(provider.tool_parser(), ToolCallParser::NativeQwen);
    }

    /// Other local Qwen3 models must keep the existing Hermes default -
    /// the auto-selection is scoped to Coder-Next specifically.
    #[test]
    fn configure_qwen_keeps_hermes_default_for_other_models() {
        let config = QwenProviderConfig {
            enabled: true,
            api_key: None,
            base_url: Some("http://localhost:8000/v1".to_string()),
            default_model: Some("qwen3-8b".to_string()),
            tool_parser: None,
            enable_thinking: false,
            thinking_budget: None,
            region: None,
            top_p: None,
            top_k: None,
            repetition_penalty: None,
            images: Default::default(),
        };

        let provider = configure_qwen(
            QwenProvider::local(config.base_url.clone().unwrap()),
            &config,
        );

        assert_eq!(provider.tool_parser(), ToolCallParser::Hermes);
    }

    #[test]
    fn test_create_provider_no_credentials() {
        let config = Config {
            providers: ProviderConfigs {
                anthropic: None,
                openai: None,
                qwen: None,
                ..Default::default()
            },
            ..Default::default()
        };

        let result = create_provider(&config);
        assert!(result.is_err());
        if let Err(e) = result {
            assert!(e.to_string().contains("No provider configured"));
        }
    }
}
