//! Ollama Provider Implementation (native API, via `ollama-rs`)
//!
//! Implements the `Provider` trait against Ollama's native `/api/chat`
//! protocol (as opposed to `OpenAIProvider::local()`, which talks to
//! Ollama's OpenAI-compatible `/v1/chat/completions` shim). Both providers
//! can be used side by side; this one additionally exposes:
//!
//! - `keep_alive` / `num_ctx` control
//! - Runtime performance metrics (`PerfMetrics`): model load time, prefill
//!   and generation durations, derived tokens/second — none of these are
//!   present in Ollama's OpenAI-compatible response format.
//!
//! ## Note on error handling
//!
//! `ollama-rs` is built against `reqwest` 0.12, while the rest of this crate
//! (and `super::error::ProviderError::HttpError`) uses `reqwest` 0.11 — the
//! two major versions are distinct, incompatible Rust types and coexist in
//! the dependency tree without being shared. Because of this, network-level
//! errors from `ollama-rs` cannot be wrapped in `ProviderError::HttpError`
//! and are mapped to `ProviderError::ApiError` instead (see
//! `map_ollama_error`). As a consequence this provider does not go through
//! `retry::retry_with_backoff` in this initial version: `ApiError { status:
//! 0, .. }` is not classified as retryable, so a manual retry wrapper would
//! be a no-op. Revisit if/when `ollama-rs` migrates to `reqwest` 0.11 or
//! `ProviderError` grows a transport-agnostic "network error" variant.

use super::capability::Cap;
use super::error::{ProviderError, Result};
use super::r#trait::{Provider, ProviderStream};
use super::tool_call_recovery::{maybe_tool_call_json, tool_call_from_content};
use super::types::*;
use super::vision::{DetectedModels, ImageSettings, Relay};
use async_trait::async_trait;
use ollama_rs::{
    error::OllamaError,
    generation::chat::{
        request::ChatMessageRequest, ChatMessage, ChatMessageFinalResponseData,
        ChatMessageResponse, MessageRole,
    },
    generation::images::Image,
    generation::parameters::{FormatType, JsonStructure, KeepAlive, ThinkType, TimeUnit},
    generation::tools::{ToolCall, ToolCallFunction, ToolFunctionInfo, ToolInfo, ToolType},
    models::ModelOptions,
    Ollama,
};

/// Default local Ollama host, matching the `OLLAMA_HOST` CLI convention.
const DEFAULT_OLLAMA_HOST: &str = "http://127.0.0.1:11434";

/// Context window assumed - and, critically, actually requested via `num_ctx`
/// - when the user hasn't configured `providers.ollama.num_ctx`.
///
/// Ollama silently truncates the oldest turns server-side once its own
/// running context fills up, which is commonly *smaller* than what
/// `context_window()` used to unconditionally report (8192) for compaction
/// bookkeeping: `to_ollama_request()` only ever sent `num_ctx` when this
/// field was configured, so an unconfigured install ran at whatever
/// Ollama/the model's Modelfile defaults to - not the 8192 Crustly's own
/// compaction threshold assumed there was room for. That mismatch meant
/// context could be silently dropped by Ollama before Crustly's own
/// compaction ever got a chance to summarize it. Defaulting `num_ctx` itself
/// to this same constant (see `OllamaProvider::new`) guarantees what's
/// requested and what's assumed can never drift apart.
const DEFAULT_NUM_CTX: u64 = 8_192;

/// Per-model overrides for Ollama sampling/context. Any field left `None`
/// falls back to the provider-level default. Keyed by exact model name.
#[derive(Clone, Debug, Default)]
pub struct ModelOverrides {
    pub temperature: Option<f32>,
    pub top_p: Option<f32>,
    pub top_k: Option<u32>,
    pub num_ctx: Option<u64>,
    pub keep_alive: Option<KeepAlive>,
    /// Ollama's native `think` parameter for this model: `False` disables the
    /// reasoning channel, `True` enables it, levels set effort. Exists so a
    /// reasoning model that spirals in its thinking channel (gemma4) can be
    /// told to answer in visible content instead.
    pub think: Option<ThinkType>,
    pub images: ImageSettings,
}

impl ModelOverrides {
    /// Build from raw config values, parsing the `keep_alive` string with the
    /// same rules as `with_keep_alive` and the `think` string with
    /// `parse_think` (an invalid value is logged and dropped, so it falls back
    /// to the provider-level default rather than erroring).
    pub fn from_config(
        temperature: Option<f32>,
        top_p: Option<f32>,
        top_k: Option<u32>,
        num_ctx: Option<u32>,
        keep_alive: Option<&str>,
        think: Option<&str>,
    ) -> Self {
        let keep_alive = keep_alive.and_then(|s| match parse_keep_alive(s) {
            Some(ka) => Some(ka),
            None => {
                tracing::warn!("Invalid per-model keep_alive value '{}', ignoring", s);
                None
            }
        });
        Self {
            temperature,
            top_p,
            top_k,
            num_ctx: num_ctx.map(|c| c as u64),
            keep_alive,
            think: think.and_then(parse_think),
            images: ImageSettings::default(),
        }
    }
}

/// Parse a config `think` value ("true"/"false"/"low"/"medium"/"high") into
/// Ollama's `ThinkType`. Invalid values are logged and dropped.
fn parse_think(s: &str) -> Option<ThinkType> {
    match s {
        "true" => Some(ThinkType::True),
        "false" => Some(ThinkType::False),
        "low" => Some(ThinkType::Low),
        "medium" => Some(ThinkType::Medium),
        "high" => Some(ThinkType::High),
        other => {
            tracing::warn!(
                "Invalid think value '{}' (expected true/false/low/medium/high), ignoring",
                other
            );
            None
        }
    }
}

/// Ollama provider using the native `/api/chat` protocol.
#[derive(Clone)]
pub struct OllamaProvider {
    client: Ollama,
    custom_default_model: Option<String>,
    keep_alive: Option<KeepAlive>,
    num_ctx: Option<u64>,
    /// Sampling defaults applied when the request does not specify its own.
    ///
    /// Without these, Ollama falls back to its own generic defaults
    /// (temperature 0.8, top_p 0.9, top_k 40), which are not what a given model
    /// was tuned for - Ornith-1.0, for instance, documents 0.6 / 0.95 / 20.
    temperature: Option<f32>,
    top_p: Option<f32>,
    top_k: Option<u32>,
    /// Default `think` control sent when the request doesn't ask for
    /// extended thinking explicitly (see `ModelOverrides::think`).
    think: Option<ThinkType>,
    /// Per-model overrides, keyed by exact model name. A model present here
    /// gets its own sampling/context; anything unset per-model falls back to
    /// the provider-level fields above. Different Ollama models want different
    /// tuning, so a single global set silently degrades all but one.
    per_model: std::collections::HashMap<String, ModelOverrides>,
    /// The host is this machine or a private network (see `is_local`).
    local: bool,
    /// The server's address, for the requests ollama-rs does not cover.
    server: Option<reqwest::Url>,
    images: ImageSettings,
    /// What the server said about its models' vision.
    described: DetectedModels,
}

impl OllamaProvider {
    /// Create a provider pointing at the default local Ollama instance
    /// (`http://127.0.0.1:11434`).
    pub fn default_local() -> Self {
        Self::new(DEFAULT_OLLAMA_HOST)
    }

    /// Create a provider pointing at a custom Ollama host, e.g.
    /// `http://localhost:11434` or a remote instance.
    ///
    /// Falls back to the default local host if `host` fails to parse as a
    /// URL, to avoid a hard panic on a malformed config value.
    pub fn new(host: impl Into<String>) -> Self {
        let host = host.into();
        let client = super::ollama_models::client_for(&host).unwrap_or_else(|e| {
            tracing::warn!("{e}; falling back to {DEFAULT_OLLAMA_HOST}");
            super::ollama_models::client_for(DEFAULT_OLLAMA_HOST).expect("a valid address")
        });

        let with_scheme = if host.contains("://") {
            host.clone()
        } else {
            format!("http://{host}")
        };
        let server = reqwest::Url::parse(&with_scheme)
            .or_else(|_| reqwest::Url::parse(DEFAULT_OLLAMA_HOST))
            .ok();
        let local = server
            .as_ref()
            .is_none_or(super::openai_compatible::endpoint_is_local);
        Self {
            client,
            local,
            server,
            images: ImageSettings::default(),
            described: DetectedModels::default(),
            custom_default_model: None,
            keep_alive: None,
            num_ctx: Some(DEFAULT_NUM_CTX),
            temperature: None,
            top_p: None,
            top_k: None,
            think: None,
            per_model: std::collections::HashMap::new(),
        }
    }

    /// The user's `vision` and `image_tokens` keys; the per-model ones of
    /// [`ModelOverrides`] win.
    pub fn with_images(mut self, images: ImageSettings) -> Self {
        self.images = images;
        self
    }

    fn images_for(&self, model: &str) -> ImageSettings {
        self.per_model
            .get(model)
            .map(|m| m.images)
            .unwrap_or_default()
            .or(self.images)
    }

    /// Register per-model sampling/context overrides. Replaces any previously
    /// set map. See [`ModelOverrides`].
    pub fn with_per_model(
        mut self,
        per_model: std::collections::HashMap<String, ModelOverrides>,
    ) -> Self {
        self.per_model = per_model;
        self
    }

    /// Set the default `think` control ("true"/"false"/"low"/"medium"/"high")
    /// sent when a request doesn't ask for extended thinking explicitly.
    /// Invalid values are logged and ignored.
    pub fn with_think(mut self, think: &str) -> Self {
        self.think = parse_think(think);
        self
    }

    /// Resolve the effective override for `model` field-by-field: a per-model
    /// value wins, otherwise the provider-level default. `num_ctx` keeps its
    /// existing behaviour of defaulting to `DEFAULT_NUM_CTX` when nothing is
    /// configured at either level (set in `new`).
    fn overrides_for(&self, model: &str) -> ModelOverrides {
        // Provider-level defaults, used as-is when there's no per-model entry.
        let base = || ModelOverrides {
            temperature: self.temperature,
            top_p: self.top_p,
            top_k: self.top_k,
            num_ctx: self.num_ctx,
            keep_alive: self.keep_alive.clone(),
            think: self.think.clone(),
            images: self.images,
        };

        // Fast path for the common case (no per-model config at all): skip
        // hashing the model name entirely. This runs on every request (via
        // to_ollama_request and context_window).
        if self.per_model.is_empty() {
            return base();
        }

        match self.per_model.get(model) {
            None => base(),
            Some(m) => ModelOverrides {
                temperature: m.temperature.or(self.temperature),
                top_p: m.top_p.or(self.top_p),
                top_k: m.top_k.or(self.top_k),
                num_ctx: m.num_ctx.or(self.num_ctx),
                keep_alive: m.keep_alive.clone().or(self.keep_alive.clone()),
                think: m.think.clone().or(self.think.clone()),
                images: m.images.or(self.images),
            },
        }
    }

    /// Set custom default model (e.g. `qwen2.5-coder:7b`).
    pub fn with_default_model(mut self, model: String) -> Self {
        self.custom_default_model = Some(model);
        self
    }

    /// Control how long the model stays loaded in memory after this
    /// request. Accepts Ollama's own syntax: `"-1"` (indefinitely), `"0"`
    /// (unload immediately), or a duration like `"5m"`/`"30s"`/`"2h"`.
    /// Invalid values are ignored (logged, no `keep_alive` sent).
    pub fn with_keep_alive(mut self, keep_alive: &str) -> Self {
        match parse_keep_alive(keep_alive) {
            Some(ka) => self.keep_alive = Some(ka),
            None => tracing::warn!("Invalid keep_alive value '{}', ignoring", keep_alive),
        }
        self
    }

    /// Override the context window size (`num_ctx`) sent with every request.
    pub fn with_num_ctx(mut self, num_ctx: u32) -> Self {
        self.num_ctx = Some(num_ctx as u64);
        self
    }

    /// Set the sampling defaults used when a request does not specify its own.
    pub fn with_sampling(
        mut self,
        temperature: Option<f32>,
        top_p: Option<f32>,
        top_k: Option<u32>,
    ) -> Self {
        self.temperature = temperature;
        self.top_p = top_p;
        self.top_k = top_k;
        self
    }

    /// Convert our generic request into an `ollama-rs` `ChatMessageRequest`.
    fn to_ollama_request(&self, request: LLMRequest) -> Result<ChatMessageRequest> {
        let mut messages: Vec<ChatMessage> = Vec::new();

        if let Some(system) = &request.system {
            messages.push(ChatMessage::system(system.clone()));
        }

        for msg in request.messages {
            let role = match msg.role {
                Role::User => MessageRole::User,
                Role::Assistant => MessageRole::Assistant,
                Role::System => MessageRole::System,
            };

            let mut text_parts = Vec::new();
            let mut tool_uses = Vec::new();
            let mut tool_results = Vec::new();
            let mut images = Vec::new();

            for block in msg.content {
                match block {
                    ContentBlock::Text { text } => text_parts.push(text),
                    ContentBlock::ToolUse { name, input, .. } => tool_uses.push((name, input)),
                    ContentBlock::ToolResult { content, .. } => tool_results.push(content),
                    ContentBlock::Image { source } => match source {
                        ImageSource::Base64 { data, .. } => images.push(Image::from_base64(data)),
                        ImageSource::Url { .. } | ImageSource::Attachment(_) => {
                            return Err(super::types::unresolved_image());
                        }
                    },
                    ContentBlock::Thinking { .. } => {
                        // Anthropic-specific extended-thinking block; not replayed to Ollama.
                    }
                }
            }

            if !tool_uses.is_empty() {
                // Ollama's native tool_calls carry no id; ordering alone
                // correlates them with the `tool` role messages that follow.
                let mut chat_msg = ChatMessage::new(role, text_parts.join("\n"));
                chat_msg.tool_calls = tool_uses
                    .into_iter()
                    .map(|(name, arguments)| ToolCall {
                        id: None,
                        function: ToolCallFunction {
                            name,
                            index: None,
                            arguments,
                        },
                    })
                    .collect();
                messages.push(chat_msg);
            } else if !tool_results.is_empty() {
                for content in tool_results {
                    messages.push(ChatMessage::tool(content));
                }
                // Text sent with the results (notes saved about the files the
                // tools used) follows them as a user message.
                if !text_parts.is_empty() {
                    messages.push(ChatMessage::new(MessageRole::User, text_parts.join("\n")));
                }
            } else {
                let mut chat_msg = ChatMessage::new(role, text_parts.join("\n"));
                if !images.is_empty() {
                    chat_msg = chat_msg.with_images(images);
                }
                messages.push(chat_msg);
            }
        }

        // Resolve sampling/context for THIS model: a per-model override wins,
        // else the provider-level default. Different Ollama models want
        // different tuning, so this must be keyed on the model being called.
        let ov = self.overrides_for(&request.model);

        // Request values win; the resolved per-model defaults fill the gaps.
        // The agent sets neither today, so without these the model would run at
        // Ollama's generic defaults rather than the ones it was tuned for.
        let mut options = ModelOptions::default();
        if let Some(t) = request.temperature.or(ov.temperature) {
            options = options.temperature(t);
        }
        if let Some(p) = request.top_p.or(ov.top_p) {
            options = options.top_p(p);
        }
        if let Some(k) = ov.top_k {
            options = options.top_k(k);
        }
        if let Some(seed) = request.seed.and_then(|s| i32::try_from(s).ok()) {
            options = options.seed(seed);
        }
        if let Some(stop) = request.stop.clone() {
            options = options.stop(stop);
        }
        if let Some(max_tokens) = request.max_tokens.and_then(|m| i32::try_from(m).ok()) {
            options = options.num_predict(max_tokens);
        }
        if let Some(ctx) = ov.num_ctx {
            options = options.num_ctx(ctx);
        }
        // NOTE: Ollama's ModelOptions has no frequency_penalty/presence_penalty
        // equivalent (only `repeat_penalty`, a different knob) - silently
        // dropped rather than approximated.

        let tools: Vec<ToolInfo> = request
            .tools
            .as_ref()
            .map(|ts| ts.iter().map(to_ollama_tool).collect())
            .unwrap_or_default();

        let format = request.response_format.as_ref().and_then(to_ollama_format);

        // An explicit extended-thinking request wins; otherwise apply the
        // configured per-model/provider `think` control (e.g. `think = false`
        // to stop a reasoning model from spiralling in its thinking channel).
        let think = request
            .thinking
            .as_ref()
            .map(|t| match t.budget_tokens {
                0..=2_000 => ThinkType::Low,
                2_001..=8_000 => ThinkType::Medium,
                _ => ThinkType::High,
            })
            .or_else(|| ov.think.clone());

        let mut ollama_request = ChatMessageRequest::new(request.model, messages).options(options);
        if !tools.is_empty() {
            ollama_request = ollama_request.tools(tools);
        }
        if let Some(format) = format {
            ollama_request = ollama_request.format(format);
        }
        if let Some(think) = think {
            ollama_request = ollama_request.think(think);
        }
        if let Some(ka) = ov.keep_alive.clone() {
            ollama_request = ollama_request.keep_alive(ka);
        }

        Ok(ollama_request)
    }

    /// Convert an `ollama-rs` response into our generic `LLMResponse`,
    /// including `PerfMetrics` derived from the final-chunk timing data.
    #[allow(clippy::wrong_self_convention)]
    fn from_ollama_response(
        &self,
        response: ChatMessageResponse,
        offered_tools: &[Tool],
    ) -> LLMResponse {
        let mut content_blocks = Vec::new();

        // --- Reasoning / thinking block ---
        // Priority: explicit `message.thinking` field (native reasoning
        // models); fall back to `<think>...</think>` tags embedded in the
        // visible text (DeepSeek-R1/QwQ served through Ollama).
        let explicit_thinking = response.message.thinking.clone().filter(|t| !t.is_empty());
        let (tag_thinking, visible_text) = match &explicit_thinking {
            Some(_) => (String::new(), response.message.content.clone()),
            None => extract_think_tags(&response.message.content),
        };

        if let Some(thinking) = explicit_thinking {
            content_blocks.push(ContentBlock::Thinking { thinking });
        } else if !tag_thinking.is_empty() {
            content_blocks.push(ContentBlock::Thinking {
                thinking: tag_thinking,
            });
        }

        // Templates that never populate `tool_calls` print the call as content
        // instead. Recover it, and don't also render it as text - it is a call,
        // not something to show the user.
        let recovered = if response.message.tool_calls.is_empty() {
            tool_call_from_content(&visible_text, offered_tools)
        } else {
            None
        };

        if recovered.is_none() && !visible_text.is_empty() {
            content_blocks.push(ContentBlock::Text { text: visible_text });
        }

        for tool_call in &response.message.tool_calls {
            content_blocks.push(ContentBlock::ToolUse {
                id: uuid::Uuid::new_v4().to_string(),
                name: tool_call.function.name.clone(),
                input: tool_call.function.arguments.clone(),
            });
        }

        if let Some((name, input)) = &recovered {
            content_blocks.push(ContentBlock::ToolUse {
                id: uuid::Uuid::new_v4().to_string(),
                name: name.clone(),
                input: input.clone(),
            });
        }

        let stop_reason = if !response.message.tool_calls.is_empty() || recovered.is_some() {
            Some(StopReason::ToolUse)
        } else if response.done {
            Some(StopReason::EndTurn)
        } else {
            None
        };

        let (usage, perf_metrics) = match &response.final_data {
            Some(final_data) => (
                TokenUsage {
                    input_tokens: final_data.prompt_eval_count as u32,
                    output_tokens: final_data.eval_count as u32,
                },
                Some(perf_metrics_from_final_data(final_data)),
            ),
            None => (
                TokenUsage {
                    input_tokens: 0,
                    output_tokens: 0,
                },
                None,
            ),
        };

        LLMResponse {
            id: format!("ollama-{}", uuid::Uuid::new_v4()),
            model: response.model,
            content: content_blocks,
            stop_reason,
            usage,
            cache_metrics: None,
            perf_metrics,
        }
    }
}

#[async_trait]
impl Provider for OllamaProvider {
    async fn complete(&self, request: LLMRequest) -> Result<LLMResponse> {
        let model = request.model.clone();
        // Kept for the content-as-text tool-call fallback: a recovered call is
        // only honoured if it names a tool we actually offered.
        let offered_tools = request.tools.clone().unwrap_or_default();
        let ollama_request = self.to_ollama_request(request)?;

        tracing::info!(
            "Ollama API request: model={}, tools={}",
            model,
            ollama_request.tools.len()
        );

        let response = self
            .client
            .send_chat_messages(ollama_request)
            .await
            .map_err(map_ollama_error)?;

        let llm_response = self.from_ollama_response(response, &offered_tools);
        tracing::info!(
            "Ollama API response: input_tokens={}, output_tokens={}, stop_reason={:?}",
            llm_response.usage.input_tokens,
            llm_response.usage.output_tokens,
            llm_response.stop_reason
        );

        Ok(llm_response)
    }

    async fn stream(&self, request: LLMRequest) -> Result<ProviderStream> {
        let model = request.model.clone();
        let offered_tools = request.tools.clone().unwrap_or_default();
        let ollama_request = self.to_ollama_request(request)?;

        tracing::info!(
            "Ollama streaming request: model={}, tools={}",
            model,
            ollama_request.tools.len()
        );

        use futures::StreamExt as _;

        let chunk_stream = self
            .client
            .send_chat_messages_stream(ollama_request)
            .await
            .map_err(map_ollama_error)?;

        let message_start = StreamEvent::MessageStart {
            message: StreamMessage {
                id: format!("ollama-{}", uuid::Uuid::new_v4()),
                model,
                role: Role::Assistant,
                usage: TokenUsage {
                    input_tokens: 0,
                    output_tokens: 0,
                },
            },
        };

        // Emit events as each chunk arrives, so the caller can show the first
        // words while the model is still generating. Dropping the returned
        // stream drops the HTTP response with it.
        let events = futures::stream::unfold(
            (chunk_stream, Some(OllamaStreamState::new(offered_tools))),
            |(mut chunks, state)| async move {
                let mut state = state?;
                let events = match chunks.next().await {
                    Some(Ok(chunk)) => {
                        let events = state.on_chunk(chunk);
                        return Some((ok_events(events), (chunks, Some(state))));
                    }
                    Some(Err(err)) => vec![Err(ProviderError::StreamError(format!(
                        "Ollama stream terminated with an error: {err}"
                    )))],
                    None if state.done => ok_events(state.finish()),
                    // The reply ended without Ollama's final chunk: the model
                    // failed mid-reply without reporting an error.
                    None => vec![Err(ProviderError::StreamError(
                        "Ollama stopped before finishing the reply (the model may have \
                         failed or run out of memory)"
                            .to_string(),
                    ))],
                };
                Some((events, (chunks, None)))
            },
        )
        .flat_map(futures::stream::iter);

        Ok(Box::pin(
            futures::stream::once(async move { Ok::<_, ProviderError>(message_start) })
                .chain(events),
        ))
    }

    fn supports_streaming(&self) -> bool {
        true
    }

    fn supports_tools(&self) -> bool {
        true
    }

    fn vision(&self, model: &str) -> Cap {
        self.images_for(model)
            .vision_or(self.described.get(model).vision)
    }

    async fn describe_model(&self, model: &str) {
        if let Some(server) = &self.server {
            let client = match crate::utils::http::client() {
                Ok(client) => client,
                Err(e) => {
                    tracing::warn!("Cannot ask Ollama about {model}: {e}");
                    return;
                }
            };
            let found = super::vision::detect_ollama(&client, server, model).await;
            self.described.record(model, found);
        }
    }

    fn relay(&self, model: &str) -> Relay {
        self.described.get(model).relay
    }

    fn image_tokens(&self, model: &str) -> Option<u32> {
        self.images_for(model).image_tokens
    }

    fn endpoint(&self) -> String {
        self.server.as_ref().map_or_else(
            || DEFAULT_OLLAMA_HOST.to_string(),
            |url| super::vision::display_endpoint(url.as_str()),
        )
    }

    fn name(&self) -> &str {
        "ollama"
    }

    fn is_local(&self) -> bool {
        self.local
    }

    fn default_model(&self) -> &str {
        self.custom_default_model.as_deref().unwrap_or("llama3.2")
    }

    fn supported_models(&self) -> Vec<String> {
        // Non-exhaustive: Ollama's model catalog is whatever the user has
        // pulled locally. This is a curated list of common picks, used only
        // as a hint; `validate_model` below always accepts any model name.
        vec![
            "llama3.2:3b".to_string(),
            "llama3.1:8b".to_string(),
            "qwen2.5-coder:7b".to_string(),
            "gemma3:12b".to_string(),
            "gemma4:26b".to_string(),
            "mistral:latest".to_string(),
            "deepseek-r1:14b".to_string(),
            "ornith:9b".to_string(),
        ]
    }

    fn validate_model(&self, _model: &str) -> bool {
        // Accept any locally-installed model name/tag.
        true
    }

    fn context_window(&self, model: &str) -> Option<u32> {
        // Must reflect the `num_ctx` ACTUALLY requested for this model in
        // `to_ollama_request` - both go through `overrides_for(model)` so a
        // per-model `num_ctx` can never diverge from what compaction assumes.
        // If the two drifted, compaction would size its token budget against a
        // different window than Ollama was told to allocate, and Ollama would
        // silently truncate the oldest turns before Crustly's own compaction
        // ever fired. `num_ctx` defaults to `DEFAULT_NUM_CTX` (see
        // `OllamaProvider::new`) rather than being unset, so this is never a
        // number Ollama itself wasn't told to allocate.
        Some(
            self.overrides_for(model)
                .num_ctx
                .map(|c| c as u32)
                .unwrap_or(DEFAULT_NUM_CTX as u32),
        )
    }

    fn calculate_cost(&self, _model: &str, _input_tokens: u32, _output_tokens: u32) -> f64 {
        // Local inference: no per-token API cost.
        0.0
    }
}

/// Pull the (name, arguments) pairs out of one streamed chunk's tool calls.
///
/// Ollama emits `tool_calls` on the chunk where the model makes the call, then
/// sends a separate terminal `done` chunk carrying none. Callers must therefore
/// accumulate across every chunk rather than reading only the `done` one.
fn collect_tool_calls(tool_calls: &[ToolCall]) -> Vec<(String, serde_json::Value)> {
    tool_calls
        .iter()
        .map(|tc| (tc.function.name.clone(), tc.function.arguments.clone()))
        .collect()
}

/// A turn ends in `ToolUse` if the model called anything across the whole stream.
fn stop_reason_for(tool_calls: &[(String, serde_json::Value)]) -> StopReason {
    if tool_calls.is_empty() {
        StopReason::EndTurn
    } else {
        StopReason::ToolUse
    }
}

fn ok_events(events: Vec<StreamEvent>) -> Vec<Result<StreamEvent>> {
    events.into_iter().map(Ok).collect()
}

/// Turns Ollama chat chunks into [`StreamEvent`]s, one chunk at a time.
///
/// Text is forwarded as soon as it arrives, except at the start of a reply that
/// still looks like a tool call the model is printing as text (templates that
/// never fill `tool_calls`, e.g. qwen2.5-coder): that text is withheld so raw
/// JSON never reaches the caller. Once any text has been sent, the reply is
/// prose: later JSON or code is streamed as text and never run as a call, as in
/// `complete`. When the stream ends, withheld text is either recovered as a tool
/// call or flushed as ordinary text, so nothing is lost but a little latency.
struct OllamaStreamState {
    offered_tools: Vec<Tool>,
    text_block_started: bool,
    /// Text withheld because it may be a printed tool call.
    withheld_text: String,
    tool_calls: Vec<(String, serde_json::Value)>,
    usage: TokenUsage,
    perf_metrics: Option<PerfMetrics>,
    /// Set once the terminal `done` chunk has arrived.
    done: bool,
}

impl OllamaStreamState {
    fn new(offered_tools: Vec<Tool>) -> Self {
        Self {
            offered_tools,
            text_block_started: false,
            withheld_text: String::new(),
            tool_calls: Vec::new(),
            usage: TokenUsage {
                input_tokens: 0,
                output_tokens: 0,
            },
            perf_metrics: None,
            done: false,
        }
    }

    fn open_text_block(&mut self, events: &mut Vec<StreamEvent>) {
        if !self.text_block_started {
            self.text_block_started = true;
            events.push(StreamEvent::ContentBlockStart {
                index: 0,
                content_block: ContentBlock::Text {
                    text: String::new(),
                },
            });
        }
    }

    /// Events for one chunk, available immediately.
    fn on_chunk(&mut self, chunk: ChatMessageResponse) -> Vec<StreamEvent> {
        let mut events = Vec::new();

        if let Some(thinking) = chunk.message.thinking.as_ref().filter(|t| !t.is_empty()) {
            events.push(StreamEvent::ContentBlockDelta {
                index: 0,
                delta: ContentDelta::ThinkingDelta {
                    thinking: thinking.clone(),
                },
            });
        }

        if !chunk.message.content.is_empty() {
            self.withheld_text.push_str(&chunk.message.content);
            // Only the start of a reply can be a printed tool call.
            if self.text_block_started || !maybe_tool_call_json(&self.withheld_text) {
                self.open_text_block(&mut events);
                events.push(StreamEvent::ContentBlockDelta {
                    index: 0,
                    delta: ContentDelta::TextDelta {
                        text: std::mem::take(&mut self.withheld_text),
                    },
                });
            }
        }

        // Tool calls arrive on a mid-stream chunk, not on the `done` one.
        self.tool_calls
            .extend(collect_tool_calls(&chunk.message.tool_calls));

        if chunk.done {
            if let Some(final_data) = &chunk.final_data {
                self.usage = TokenUsage {
                    input_tokens: final_data.prompt_eval_count as u32,
                    output_tokens: final_data.eval_count as u32,
                };
                self.perf_metrics = Some(perf_metrics_from_final_data(final_data));
            }
            self.done = true;
        }

        events
    }

    /// Closing events once the chunk stream has ended.
    fn finish(mut self) -> Vec<StreamEvent> {
        let mut events = Vec::new();

        // Templates that never populate `tool_calls` print the call as content.
        // Recover it when the whole reply was withheld; on success the text is
        // the call, so it is not also sent as a message.
        if self.tool_calls.is_empty() && !self.text_block_started {
            if let Some(call) = tool_call_from_content(&self.withheld_text, &self.offered_tools) {
                self.tool_calls.push(call);
                self.withheld_text.clear();
            }
        }

        // Whatever was withheld but turned out not to be a tool call.
        if !self.withheld_text.is_empty() {
            self.open_text_block(&mut events);
            events.push(StreamEvent::ContentBlockDelta {
                index: 0,
                delta: ContentDelta::TextDelta {
                    text: std::mem::take(&mut self.withheld_text),
                },
            });
        }

        tracing::debug!("Ollama stream done: tool_calls={}", self.tool_calls.len());

        if self.text_block_started {
            events.push(StreamEvent::ContentBlockStop { index: 0 });
        }

        let stop_reason = self.done.then(|| stop_reason_for(&self.tool_calls));
        let first_tool_index = usize::from(self.text_block_started);
        for (i, (name, input)) in self.tool_calls.into_iter().enumerate() {
            let index = first_tool_index + i;
            events.push(StreamEvent::ContentBlockStart {
                index,
                content_block: ContentBlock::ToolUse {
                    id: uuid::Uuid::new_v4().to_string(),
                    name,
                    input,
                },
            });
            events.push(StreamEvent::ContentBlockStop { index });
        }

        if stop_reason.is_some() {
            events.push(StreamEvent::MessageDelta {
                delta: MessageDelta {
                    stop_reason,
                    stop_sequence: None,
                },
                usage: self.usage,
                perf_metrics: self.perf_metrics,
            });
        }
        events.push(StreamEvent::MessageStop);
        events
    }
}

/// Convert our generic `Tool` (name/description/JSON-Schema) into the
/// `ToolInfo` shape `ollama-rs` sends over the wire.
fn to_ollama_tool(tool: &Tool) -> ToolInfo {
    let schema = schemars::Schema::try_from(tool.input_schema.clone()).unwrap_or_else(|e| {
        tracing::warn!(
            "Tool '{}' has an invalid JSON Schema ({e}); sending an empty schema",
            tool.name
        );
        schemars::Schema::from(serde_json::Map::new())
    });

    ToolInfo {
        tool_type: ToolType::Function,
        function: ToolFunctionInfo {
            name: tool.name.clone(),
            description: tool.description.clone(),
            parameters: schema,
        },
    }
}

/// Map our generic `response_format` (JSON mode marker or a raw JSON Schema)
/// to Ollama's `FormatType`.
fn to_ollama_format(value: &serde_json::Value) -> Option<FormatType> {
    if value.get("type").and_then(|t| t.as_str()) == Some("json_object") {
        return Some(FormatType::Json);
    }
    schemars::Schema::try_from(value.clone())
        .ok()
        .map(|schema| FormatType::StructuredJson(Box::new(JsonStructure::from(schema))))
}

/// Parse a `keep_alive` config string using Ollama's own syntax:
/// `"-1"` (indefinitely), `"0"` (unload immediately), or `"<n><unit>"`
/// with unit `s`/`m`/`h` (e.g. `"5m"`).
fn parse_keep_alive(s: &str) -> Option<KeepAlive> {
    match s {
        "-1" => Some(KeepAlive::Indefinitely),
        "0" => Some(KeepAlive::UnloadOnCompletion),
        other => {
            let last_char = other.chars().next_back()?;
            let unit = match last_char {
                's' => TimeUnit::Seconds,
                'm' => TimeUnit::Minutes,
                'h' => TimeUnit::Hours,
                _ => return None,
            };
            let time = other[..other.len() - last_char.len_utf8()]
                .parse::<u64>()
                .ok()?;
            Some(KeepAlive::Until { time, unit })
        }
    }
}

/// Convert Ollama's nanosecond-resolution timing data into `PerfMetrics`
/// (millisecond resolution, plus derived warm/cold-start flag).
fn perf_metrics_from_final_data(final_data: &ChatMessageFinalResponseData) -> PerfMetrics {
    const NS_PER_MS: u64 = 1_000_000;
    // Ollama reports some milliseconds of "load" for a model that is already
    // in memory; reading one from the disk takes much longer.
    const COLD_START_NS: u64 = 500 * NS_PER_MS;
    PerfMetrics {
        load_duration_ms: Some(final_data.load_duration / NS_PER_MS),
        prompt_eval_duration_ms: Some(final_data.prompt_eval_duration / NS_PER_MS),
        eval_duration_ms: Some(final_data.eval_duration / NS_PER_MS),
        total_duration_ms: Some(final_data.total_duration / NS_PER_MS),
        model_was_loaded: Some(final_data.load_duration < COLD_START_NS),
        prompt_eval_count: u32::try_from(final_data.prompt_eval_count).ok(),
        cached_prompt_tokens: None,
    }
}

/// Map `ollama-rs`'s error type to our provider-agnostic `ProviderError`.
///
/// See the module-level doc comment for why `OllamaError::ReqwestError`
/// cannot become `ProviderError::HttpError` here.
fn map_ollama_error(err: OllamaError) -> ProviderError {
    match err {
        OllamaError::JsonError(e) => ProviderError::JsonError(e),
        OllamaError::ToolCallError(e) => ProviderError::InvalidRequest(e.to_string()),
        OllamaError::InternalError(inner) => ProviderError::ApiError {
            status: 0,
            message: inner.message,
            error_type: None,
        },
        OllamaError::ReqwestError(e) => ProviderError::ApiError {
            status: 0,
            message: format!("Ollama network error: {e}"),
            error_type: Some("network_error".to_string()),
        },
        OllamaError::Other(msg) => {
            if msg.to_lowercase().contains("not found") {
                // Ollama's body is raw JSON like {"error":"model 'x' not
                // found"}. Unwrap it and say what to DO about it: this is what
                // the user sees when the configured default_model (or a
                // switched-to model) has been deleted from Ollama - e.g.
                // deleting the active model via Ctrl+D and then relaunching,
                // where startup falls back to the config default that no
                // longer exists.
                let detail = serde_json::from_str::<serde_json::Value>(&msg)
                    .ok()
                    .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(String::from))
                    .unwrap_or(msg);
                ProviderError::ModelNotFound(format!(
                    "{detail}. Install it with `ollama pull <model>`, switch to an \
                     installed model (Ctrl+W in the TUI), or update `default_model` \
                     under [providers.ollama] in config.toml."
                ))
            } else {
                ProviderError::ApiError {
                    status: 0,
                    message: msg,
                    error_type: None,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ollama_provider_creation() {
        let provider = OllamaProvider::default_local();
        assert_eq!(provider.name(), "ollama");
        assert_eq!(provider.default_model(), "llama3.2");
    }

    #[test]
    fn test_with_default_model() {
        let provider =
            OllamaProvider::default_local().with_default_model("qwen2.5-coder:7b".to_string());
        assert_eq!(provider.default_model(), "qwen2.5-coder:7b");
    }

    #[test]
    fn per_model_override_wins_over_provider_default_for_that_model() {
        let mut per_model = std::collections::HashMap::new();
        per_model.insert(
            "ornith:9b".to_string(),
            ModelOverrides::from_config(Some(0.6), Some(0.95), Some(20), None, None, None),
        );
        let provider = OllamaProvider::default_local()
            .with_sampling(Some(0.2), Some(0.5), Some(40)) // provider-level fallback
            .with_per_model(per_model);

        // ornith gets its own tuning...
        let ornith = provider.overrides_for("ornith:9b");
        assert_eq!(ornith.temperature, Some(0.6));
        assert_eq!(ornith.top_p, Some(0.95));
        assert_eq!(ornith.top_k, Some(20));

        // ...while every other model still gets the provider-level defaults,
        // so tuning ornith can no longer degrade qwen.
        let qwen = provider.overrides_for("qwen2.5-coder:7b");
        assert_eq!(qwen.temperature, Some(0.2));
        assert_eq!(qwen.top_p, Some(0.5));
        assert_eq!(qwen.top_k, Some(40));
    }

    #[test]
    fn per_model_override_falls_back_field_by_field() {
        let mut per_model = std::collections::HashMap::new();
        // Only temperature is set per-model; the rest must fall back.
        per_model.insert(
            "ornith:9b".to_string(),
            ModelOverrides::from_config(Some(0.6), None, None, None, None, None),
        );
        let provider = OllamaProvider::default_local()
            .with_sampling(Some(0.2), Some(0.5), Some(40))
            .with_per_model(per_model);

        let ov = provider.overrides_for("ornith:9b");
        assert_eq!(ov.temperature, Some(0.6), "per-model value wins");
        assert_eq!(ov.top_p, Some(0.5), "unset per-model field falls back");
        assert_eq!(ov.top_k, Some(40), "unset per-model field falls back");
    }

    #[test]
    fn overrides_for_returns_provider_defaults_when_no_per_model_map() {
        // The empty-map fast path must yield exactly the provider-level values.
        let provider = OllamaProvider::default_local()
            .with_sampling(Some(0.3), Some(0.7), Some(25))
            .with_num_ctx(12000);

        let ov = provider.overrides_for("any:model");
        assert_eq!(ov.temperature, Some(0.3));
        assert_eq!(ov.top_p, Some(0.7));
        assert_eq!(ov.top_k, Some(25));
        assert_eq!(ov.num_ctx, Some(12000));
    }

    #[test]
    fn context_window_reflects_the_per_model_num_ctx_that_is_actually_requested() {
        // A model with its own num_ctx must report THAT window from
        // context_window, not the provider-level one - otherwise compaction
        // sizes its budget against a different window than Ollama was told to
        // allocate, and Ollama silently drops context first.
        let mut per_model = std::collections::HashMap::new();
        per_model.insert(
            "small-ctx:model".to_string(),
            ModelOverrides::from_config(None, None, None, Some(4096), None, None),
        );
        let provider = OllamaProvider::default_local()
            .with_num_ctx(16384) // provider-level default
            .with_per_model(per_model);

        assert_eq!(
            provider.context_window("small-ctx:model"),
            Some(4096),
            "per-model num_ctx must be reported"
        );
        assert_eq!(
            provider.context_window("other:model"),
            Some(16384),
            "a model without an override still reports the provider default"
        );
    }

    #[test]
    fn test_invalid_host_falls_back_to_default() {
        // Not a valid URL - must not panic, falls back to the default host.
        let provider = OllamaProvider::new("not a url");
        assert_eq!(provider.name(), "ollama");
    }

    #[test]
    fn test_validate_model_always_true() {
        let provider = OllamaProvider::default_local();
        assert!(provider.validate_model("anything-the-user-pulled:latest"));
    }

    #[test]
    fn test_supported_models_includes_gemma4() {
        let provider = OllamaProvider::default_local();
        assert!(provider
            .supported_models()
            .contains(&"gemma4:26b".to_string()));
    }

    #[test]
    fn test_supported_models_includes_ornith() {
        let provider = OllamaProvider::default_local();
        let models = provider.supported_models();
        assert!(models.contains(&"ornith:9b".to_string()));
    }

    #[test]
    fn test_context_window_default_and_custom() {
        let provider = OllamaProvider::default_local();
        assert_eq!(provider.context_window("llama3.2"), Some(8_192));

        let custom = OllamaProvider::default_local().with_num_ctx(32_768);
        assert_eq!(custom.context_window("llama3.2"), Some(32_768));
    }

    #[test]
    fn test_calculate_cost_is_always_zero() {
        let provider = OllamaProvider::default_local();
        assert_eq!(provider.calculate_cost("llama3.2", 10_000, 10_000), 0.0);
    }

    #[test]
    fn a_models_name_says_nothing_about_vision() {
        let models = std::collections::HashMap::from([(
            "mine".to_string(),
            ModelOverrides {
                images: ImageSettings {
                    vision: Some(true),
                    image_tokens: None,
                },
                ..Default::default()
            },
        )]);
        let provider = OllamaProvider::default_local()
            .with_images(ImageSettings {
                vision: None,
                image_tokens: Some(256),
            })
            .with_per_model(models);
        for model in ["llava:13b", "supervision-coder", "llama3.2:8b"] {
            assert_eq!(provider.vision(model), Cap::Unknown);
        }
        assert_eq!(provider.vision("mine"), Cap::Declared(true));
        assert_eq!(provider.image_tokens("mine"), Some(256));
        // Before Ollama answered, where the model runs is not established.
        assert_eq!(provider.relay("mine"), Relay::Unknown);
    }

    #[test]
    fn test_parse_keep_alive() {
        assert_eq!(parse_keep_alive("-1"), Some(KeepAlive::Indefinitely));
        assert_eq!(parse_keep_alive("0"), Some(KeepAlive::UnloadOnCompletion));
        assert_eq!(
            parse_keep_alive("5m"),
            Some(KeepAlive::Until {
                time: 5,
                unit: TimeUnit::Minutes
            })
        );
        assert_eq!(parse_keep_alive("garbage"), None);
    }

    #[test]
    fn test_perf_metrics_from_final_data() {
        let final_data = ChatMessageFinalResponseData {
            total_duration: 5_000_000_000,
            load_duration: 0,
            prompt_eval_count: 50,
            prompt_eval_cached_count: None,
            prompt_eval_duration: 500_000_000,
            eval_count: 200,
            eval_duration: 4_000_000_000,
        };
        let perf = perf_metrics_from_final_data(&final_data);
        assert_eq!(perf.total_duration_ms, Some(5_000));
        assert_eq!(perf.load_duration_ms, Some(0));
        assert_eq!(perf.prompt_eval_duration_ms, Some(500));
        assert_eq!(perf.eval_duration_ms, Some(4_000));
        assert_eq!(perf.model_was_loaded, Some(true));
        assert_eq!(perf.tokens_per_second(200), Some(50.0));

        for (load_ms, warm) in [(5, true), (120, true), (3_000, false)] {
            let mut data = final_data.clone();
            data.load_duration = load_ms * 1_000_000;
            let perf = perf_metrics_from_final_data(&data);
            assert_eq!(perf.model_was_loaded, Some(warm), "{load_ms} ms");
            assert_eq!(perf.load_duration_ms, Some(load_ms));
        }
    }

    #[test]
    fn test_map_ollama_error_not_found() {
        let err = map_ollama_error(OllamaError::Other(
            "model \"bogus\" not found, try pulling it first".to_string(),
        ));
        assert!(matches!(err, ProviderError::ModelNotFound(_)));
    }

    /// Regression: the user deleted the configured default model from Ollama,
    /// relaunched, and the first message failed with the raw JSON body
    /// `{"error":"model 'x' not found"}` - no hint of what to do. The message
    /// must unwrap the JSON and tell the user their options (pull, switch,
    /// or fix default_model in config).
    #[test]
    fn model_not_found_error_is_unwrapped_and_actionable() {
        let err = map_ollama_error(OllamaError::Other(
            "{\"error\":\"model 'qwen2.5-coder:7b' not found\"}".to_string(),
        ));
        let ProviderError::ModelNotFound(msg) = err else {
            panic!("expected ModelNotFound, got {err:?}");
        };
        assert!(
            msg.starts_with("model 'qwen2.5-coder:7b' not found"),
            "the raw JSON wrapper must be stripped, got: {msg}"
        );
        assert!(
            msg.contains("ollama pull") && msg.contains("default_model"),
            "the message must say what to do about it, got: {msg}"
        );
    }

    #[test]
    fn test_to_ollama_request_maps_common_fields() {
        let provider = OllamaProvider::default_local();
        let request = LLMRequest::new("llama3.2", vec![Message::user("hi")])
            .with_system("be terse")
            .with_temperature(0.5)
            .with_top_p(0.9)
            .with_seed(42)
            .with_stop(vec!["STOP".to_string()])
            .with_max_tokens(100);

        let ollama_request = provider.to_ollama_request(request).unwrap();
        assert_eq!(ollama_request.model_name, "llama3.2");
        // system message + user message
        assert_eq!(ollama_request.messages.len(), 2);
        assert_eq!(ollama_request.messages[0].role, MessageRole::System);
        assert_eq!(ollama_request.messages[1].role, MessageRole::User);
    }

    fn mock_response(message: ChatMessage, done: bool) -> ChatMessageResponse {
        ChatMessageResponse {
            model: "llama3.2".to_string(),
            created_at: "2026-01-01T00:00:00Z".to_string(),
            message,
            logprobs: None,
            done,
            done_reason: None,
            final_data: None,
        }
    }

    fn bash_tool() -> Tool {
        Tool {
            name: "bash".to_string(),
            description: "Run a shell command".to_string(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {"command": {"type": "string"}},
                "required": ["command"],
            }),
        }
    }

    // Pure tool-call-recovery-logic tests (tool_call_from_content,
    // maybe_tool_call_json, etc.) live in
    // `src/llm/provider/tool_call_recovery.rs` since
    // docs/plans/llama-cpp-integration.md Phase 4 - this module only keeps the
    // end-to-end tests below, which exercise OllamaProvider's own wiring
    // (from_ollama_response) around that shared logic, not the logic itself.

    /// End to end through the non-streaming path: the recovered call must surface
    /// as a ToolUse block with StopReason::ToolUse, and the JSON must NOT also be
    /// shown to the user as text.
    #[test]
    fn recovered_tool_call_becomes_a_tool_use_block() {
        let provider = OllamaProvider::default_local();
        let response = mock_response(
            ChatMessage::assistant(
                "{\"name\": \"bash\", \"arguments\": {\"command\": \"ls -la\"}}".to_string(),
            ),
            true,
        );

        let llm = provider.from_ollama_response(response, &[bash_tool()]);

        assert_eq!(llm.stop_reason, Some(StopReason::ToolUse));
        let tool_uses: Vec<_> = llm
            .content
            .iter()
            .filter(|b| matches!(b, ContentBlock::ToolUse { .. }))
            .collect();
        assert_eq!(tool_uses.len(), 1, "expected one ToolUse block");
        assert!(
            !llm.content
                .iter()
                .any(|b| matches!(b, ContentBlock::Text { .. })),
            "the JSON is the call - it must not also be rendered as a message"
        );
    }

    /// End to end for the reported bug: qwen2.5-coder apologised in prose and
    /// wrapped the retry `bash` call in a ```json fence. It must become a
    /// ToolUse block (executed), not be printed to the user as raw JSON.
    #[test]
    fn fenced_call_in_prose_becomes_a_tool_use_block() {
        let provider = OllamaProvider::default_local();
        let content = "I apologize for that. Let's try creating the folder \
             without using shell operators.\n\nFirst, let's create the folder:\n\n\
             ```json\n{\"name\": \"bash\", \"arguments\": {\"command\": \"mkdir exercice1\"}}\n```";
        let response = mock_response(ChatMessage::assistant(content.to_string()), true);

        let llm = provider.from_ollama_response(response, &[bash_tool()]);

        assert_eq!(llm.stop_reason, Some(StopReason::ToolUse));
        let tool_uses: Vec<_> = llm
            .content
            .iter()
            .filter(|b| matches!(b, ContentBlock::ToolUse { .. }))
            .collect();
        assert_eq!(tool_uses.len(), 1, "the fenced call must be executed");
        assert!(
            !llm.content
                .iter()
                .any(|b| matches!(b, ContentBlock::Text { .. })),
            "the recovered call must not also be shown as prose"
        );
    }

    #[test]
    fn from_ollama_response_plain_text_with_final_data() {
        let provider = OllamaProvider::default_local();
        let mut response = mock_response(ChatMessage::assistant("hello there".to_string()), true);
        response.final_data = Some(ChatMessageFinalResponseData {
            total_duration: 2_000_000_000,
            load_duration: 0,
            prompt_eval_count: 10,
            prompt_eval_cached_count: None,
            prompt_eval_duration: 100_000_000,
            eval_count: 20,
            eval_duration: 1_000_000_000,
        });

        let llm_response = provider.from_ollama_response(response, &[]);
        assert_eq!(llm_response.model, "llama3.2");
        assert_eq!(llm_response.stop_reason, Some(StopReason::EndTurn));
        assert_eq!(llm_response.usage.input_tokens, 10);
        assert_eq!(llm_response.usage.output_tokens, 20);
        assert!(llm_response.perf_metrics.is_some());
        assert_eq!(llm_response.content.len(), 1);
        assert!(matches!(
            &llm_response.content[0],
            ContentBlock::Text { text } if text == "hello there"
        ));
    }

    #[test]
    fn from_ollama_response_without_final_data_has_zero_usage_and_no_perf() {
        let provider = OllamaProvider::default_local();
        // Mid-stream chunk: done=false, no final_data yet.
        let response = mock_response(ChatMessage::assistant("partial".to_string()), false);

        let llm_response = provider.from_ollama_response(response, &[]);
        assert_eq!(llm_response.stop_reason, None);
        assert_eq!(llm_response.usage.input_tokens, 0);
        assert_eq!(llm_response.usage.output_tokens, 0);
        assert!(llm_response.perf_metrics.is_none());
    }

    #[test]
    fn from_ollama_response_extracts_tool_calls() {
        let provider = OllamaProvider::default_local();
        let mut message = ChatMessage::assistant(String::new());
        message.tool_calls = vec![ToolCall {
            id: None,
            function: ToolCallFunction {
                name: "read_file".to_string(),
                index: None,
                arguments: serde_json::json!({"path": "src/main.rs"}),
            },
        }];
        let response = mock_response(message, true);

        let llm_response = provider.from_ollama_response(response, &[]);
        assert_eq!(llm_response.stop_reason, Some(StopReason::ToolUse));
        assert_eq!(llm_response.content.len(), 1);
        match &llm_response.content[0] {
            ContentBlock::ToolUse { name, input, .. } => {
                assert_eq!(name, "read_file");
                assert_eq!(input["path"], "src/main.rs");
            }
            other => panic!("expected ToolUse block, got {other:?}"),
        }
    }

    /// Regression: Ollama streams tool_calls on a `done=false` chunk and then a
    /// terminal `done=true` chunk with none. Reading only the `done` chunk lost
    /// the call entirely and ended the turn as EndTurn, so no tool ever ran.
    #[test]
    fn streamed_tool_calls_arrive_before_the_done_chunk() {
        let call_chunk = vec![ToolCall {
            id: None,
            function: ToolCallFunction {
                name: "bash".to_string(),
                index: None,
                arguments: serde_json::json!({"command": "ls -la"}),
            },
        }];
        let done_chunk: Vec<ToolCall> = vec![];

        let mut accumulated = Vec::new();
        accumulated.extend(collect_tool_calls(&call_chunk));
        accumulated.extend(collect_tool_calls(&done_chunk));

        assert_eq!(accumulated.len(), 1, "tool call from mid-stream chunk kept");
        assert_eq!(accumulated[0].0, "bash");
        assert_eq!(accumulated[0].1["command"], "ls -la");
        assert_eq!(stop_reason_for(&accumulated), StopReason::ToolUse);
    }

    #[test]
    fn stream_without_tool_calls_ends_the_turn() {
        assert_eq!(stop_reason_for(&[]), StopReason::EndTurn);
    }

    /// End-to-end against a real Ollama daemon; ignored by default because it
    /// needs `ollama serve` and a tool-capable model pulled locally.
    ///
    ///   cargo test --features ollama -- --ignored streamed_tool_call_reaches_caller
    #[tokio::test]
    #[ignore = "requires a running Ollama with a tool-capable model"]
    async fn streamed_tool_call_reaches_caller() {
        use futures::StreamExt as _;

        let model = std::env::var("OLLAMA_MODEL").unwrap_or_else(|_| "ornith:9b".to_string());
        let provider = OllamaProvider::default_local().with_default_model(model.clone());

        let request = LLMRequest::new(
            &model,
            vec![Message::user("List the files here. Use the bash tool.")],
        )
        .with_tools(vec![Tool {
            name: "bash".to_string(),
            description: "Run a shell command".to_string(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {"command": {"type": "string"}},
                "required": ["command"],
            }),
        }]);

        let mut stream = provider.stream(request).await.expect("stream starts");

        let mut tool_uses = Vec::new();
        let mut stop_reason = None;
        while let Some(event) = stream.next().await {
            match event.expect("no stream error") {
                StreamEvent::ContentBlockStart {
                    content_block: ContentBlock::ToolUse { name, input, .. },
                    ..
                } => tool_uses.push((name, input)),
                StreamEvent::MessageDelta { delta, .. } => stop_reason = delta.stop_reason,
                _ => {}
            }
        }

        assert!(
            !tool_uses.is_empty(),
            "model asked to call a tool but no ToolUse block surfaced (tool calls \
             arrive on a pre-`done` chunk; regression if dropped)"
        );
        assert_eq!(tool_uses[0].0, "bash");
        assert_eq!(stop_reason, Some(StopReason::ToolUse));
    }

    #[test]
    fn from_ollama_response_uses_explicit_thinking_field() {
        let provider = OllamaProvider::default_local();
        let mut message = ChatMessage::assistant("the answer is 42".to_string());
        message.thinking = Some("reasoning about the question".to_string());
        let response = mock_response(message, true);

        let llm_response = provider.from_ollama_response(response, &[]);
        assert_eq!(llm_response.content.len(), 2);
        assert!(matches!(
            &llm_response.content[0],
            ContentBlock::Thinking { thinking } if thinking == "reasoning about the question"
        ));
        assert!(matches!(
            &llm_response.content[1],
            ContentBlock::Text { text } if text == "the answer is 42"
        ));
    }

    #[test]
    fn from_ollama_response_falls_back_to_think_tags() {
        let provider = OllamaProvider::default_local();
        // No explicit `thinking` field - reasoning embedded as <think> tags
        // in the visible text (DeepSeek-R1/QwQ style models via Ollama).
        let message =
            ChatMessage::assistant("<think>let me work this out</think>final answer".to_string());
        let response = mock_response(message, true);

        let llm_response = provider.from_ollama_response(response, &[]);
        assert!(matches!(
            &llm_response.content[0],
            ContentBlock::Thinking { thinking } if thinking == "let me work this out"
        ));
        assert!(matches!(
            &llm_response.content[1],
            ContentBlock::Text { text } if text == "final answer"
        ));
    }

    #[test]
    fn to_ollama_tool_converts_valid_schema() {
        let tool = Tool {
            name: "read_file".to_string(),
            description: "Reads a file".to_string(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": { "path": { "type": "string" } }
            }),
        };

        let info = to_ollama_tool(&tool);
        assert_eq!(info.function.name, "read_file");
        assert_eq!(info.function.description, "Reads a file");
    }

    #[test]
    fn to_ollama_tool_falls_back_on_invalid_schema() {
        // A bare string is neither a JSON object nor a bool, so
        // `Schema::try_from` fails and we fall back to an empty schema
        // instead of propagating the error.
        let tool = Tool {
            name: "broken".to_string(),
            description: "d".to_string(),
            input_schema: serde_json::json!("not a schema"),
        };

        let info = to_ollama_tool(&tool);
        assert_eq!(info.function.name, "broken");
    }

    #[test]
    fn to_ollama_format_json_object_marker() {
        let value = serde_json::json!({"type": "json_object"});
        assert!(matches!(to_ollama_format(&value), Some(FormatType::Json)));
    }

    #[test]
    fn to_ollama_format_structured_schema() {
        let value = serde_json::json!({
            "type": "object",
            "properties": { "answer": { "type": "string" } }
        });
        assert!(matches!(
            to_ollama_format(&value),
            Some(FormatType::StructuredJson(_))
        ));
    }

    #[test]
    fn to_ollama_request_maps_tool_messages() {
        let provider = OllamaProvider::default_local();
        let request = LLMRequest::new(
            "llama3.2",
            vec![
                Message {
                    role: Role::Assistant,
                    content: vec![ContentBlock::ToolUse {
                        id: "call_1".to_string(),
                        name: "read_file".to_string(),
                        input: serde_json::json!({"path": "a.rs"}),
                    }],
                },
                Message {
                    role: Role::User,
                    content: vec![ContentBlock::ToolResult {
                        tool_use_id: "call_1".to_string(),
                        content: "file contents".to_string(),
                        is_error: None,
                    }],
                },
            ],
        );

        let ollama_request = provider.to_ollama_request(request).unwrap();
        assert_eq!(ollama_request.messages.len(), 2);
        assert_eq!(ollama_request.messages[0].tool_calls.len(), 1);
        assert_eq!(
            ollama_request.messages[0].tool_calls[0].function.name,
            "read_file"
        );
        assert_eq!(ollama_request.messages[1].role, MessageRole::Tool);
        assert_eq!(ollama_request.messages[1].content, "file contents");
    }

    /// Notes about the files a tool used ride in the tool-result message as a
    /// text block; they must reach the model, after the tool messages.
    #[test]
    fn to_ollama_request_keeps_text_sent_with_tool_results() {
        let provider = OllamaProvider::default_local();
        let request = LLMRequest::new(
            "llama3.2",
            vec![Message {
                role: Role::User,
                content: vec![
                    ContentBlock::ToolResult {
                        tool_use_id: "call_1".to_string(),
                        content: "file contents".to_string(),
                        is_error: None,
                    },
                    ContentBlock::Text {
                        text: "<recalled_memories>note</recalled_memories>".to_string(),
                    },
                ],
            }],
        );

        let ollama_request = provider.to_ollama_request(request).unwrap();
        assert_eq!(ollama_request.messages.len(), 2);
        assert_eq!(ollama_request.messages[0].role, MessageRole::Tool);
        assert_eq!(ollama_request.messages[1].role, MessageRole::User);
        assert!(ollama_request.messages[1].content.contains("note"));
    }

    #[test]
    fn to_ollama_request_maps_thinking_and_response_format() {
        let provider = OllamaProvider::default_local();
        let request = LLMRequest::new("llama3.2", vec![Message::user("hi")])
            .with_thinking(4_000)
            .with_response_format(serde_json::json!({"type": "json_object"}));

        let ollama_request = provider.to_ollama_request(request).unwrap();
        assert!(matches!(ollama_request.think, Some(ThinkType::Medium)));
        assert!(matches!(ollama_request.format, Some(FormatType::Json)));
    }

    /// Regression: gemma4 spent two minutes and ~10k tokens spiralling in its
    /// thinking channel mid-plan-building, ending the turn with no tool call.
    /// A per-model `think = false` must reach the wire as Ollama's native
    /// `think` parameter so the model answers in visible content instead.
    #[test]
    fn per_model_think_false_is_sent_when_request_has_no_thinking() {
        let mut per_model = std::collections::HashMap::new();
        per_model.insert(
            "gemma4:12B".to_string(),
            ModelOverrides::from_config(None, None, None, None, None, Some("false")),
        );
        let provider = OllamaProvider::default_local().with_per_model(per_model);

        let request = LLMRequest::new("gemma4:12B", vec![Message::user("hi")]);
        let ollama_request = provider.to_ollama_request(request).unwrap();
        assert!(
            matches!(ollama_request.think, Some(ThinkType::False)),
            "configured think=false must be sent, got {:?}",
            ollama_request.think
        );

        // A model without a think override sends no think parameter at all.
        let provider = OllamaProvider::default_local();
        let request = LLMRequest::new("llama3.2", vec![Message::user("hi")]);
        assert!(provider.to_ollama_request(request).unwrap().think.is_none());
    }

    /// An explicit extended-thinking request must beat the configured default.
    #[test]
    fn request_thinking_wins_over_configured_think() {
        let provider = OllamaProvider::default_local().with_think("false");
        let request = LLMRequest::new("llama3.2", vec![Message::user("hi")]).with_thinking(4_000);
        let ollama_request = provider.to_ollama_request(request).unwrap();
        assert!(matches!(ollama_request.think, Some(ThinkType::Medium)));
    }

    /// Invalid think strings are dropped (logged), not sent.
    #[test]
    fn invalid_think_value_is_ignored() {
        let provider = OllamaProvider::default_local().with_think("sometimes");
        let request = LLMRequest::new("llama3.2", vec![Message::user("hi")]);
        assert!(provider.to_ollama_request(request).unwrap().think.is_none());
    }

    #[test]
    fn to_ollama_request_embeds_base64_image() {
        let provider = OllamaProvider::default_local();
        let request = LLMRequest::new(
            "llava:13b",
            vec![Message {
                role: Role::User,
                content: vec![
                    ContentBlock::Text {
                        text: "what is this?".to_string(),
                    },
                    ContentBlock::Image {
                        source: ImageSource::Base64 {
                            media_type: "image/png".to_string(),
                            data: "aGVsbG8=".to_string(),
                        },
                    },
                ],
            }],
        );

        let ollama_request = provider.to_ollama_request(request).unwrap();
        let images = ollama_request.messages[0]
            .images
            .as_ref()
            .expect("image should be attached");
        assert_eq!(images.len(), 1);
        assert_eq!(images[0].to_base64(), "aGVsbG8=");
    }
}

#[cfg(test)]
mod streaming_tests {
    use super::*;
    use crate::llm::provider::test_support::held_response_server;
    use futures::StreamExt as _;
    use std::time::Duration;

    fn chunk(content: &str, done: bool) -> ChatMessageResponse {
        ChatMessageResponse {
            model: "m".to_string(),
            created_at: "2026-01-01T00:00:00Z".to_string(),
            message: ChatMessage::assistant(content.to_string()),
            logprobs: None,
            done,
            done_reason: None,
            final_data: None,
        }
    }

    fn texts(events: &[StreamEvent]) -> Vec<String> {
        events
            .iter()
            .filter_map(|e| match e {
                StreamEvent::ContentBlockDelta {
                    delta: ContentDelta::TextDelta { text },
                    ..
                } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    fn stop_reason(events: &[StreamEvent]) -> Option<StopReason> {
        events.iter().find_map(|e| match e {
            StreamEvent::MessageDelta { delta, .. } => delta.stop_reason.clone(),
            _ => None,
        })
    }

    fn read_file_tool() -> Tool {
        Tool {
            name: "read_file".to_string(),
            description: "Reads a file".to_string(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": { "path": { "type": "string" } }
            }),
        }
    }

    #[test]
    fn text_is_forwarded_as_each_chunk_arrives() {
        let mut state = OllamaStreamState::new(vec![]);

        let first = state.on_chunk(chunk("Hello", false));
        assert!(matches!(
            first[0],
            StreamEvent::ContentBlockStart { index: 0, .. }
        ));
        assert_eq!(texts(&first), ["Hello"]);

        let second = state.on_chunk(chunk(" world.", false));
        assert_eq!(second.len(), 1, "the text block is opened only once");
        assert_eq!(texts(&second), [" world."]);
    }

    #[test]
    fn printed_tool_call_is_withheld_then_recovered() {
        let mut state = OllamaStreamState::new(vec![read_file_tool()]);

        assert!(state
            .on_chunk(chunk("{\"name\": \"read_file\", ", false))
            .is_empty());
        assert!(state
            .on_chunk(chunk("\"arguments\": {\"path\": \"a.rs\"}}", false))
            .is_empty());
        assert!(state.on_chunk(chunk("", true)).is_empty());

        let events = state.finish();
        assert!(
            texts(&events).is_empty(),
            "the JSON is a call, not text to show"
        );
        let (name, input, index) = events
            .iter()
            .find_map(|e| match e {
                StreamEvent::ContentBlockStart {
                    index,
                    content_block: ContentBlock::ToolUse { name, input, .. },
                } => Some((name.clone(), input.clone(), *index)),
                _ => None,
            })
            .expect("tool call recovered");
        assert_eq!(name, "read_file");
        assert_eq!(input["path"], "a.rs");
        assert_eq!(index, 0, "no text block was opened");
        assert_eq!(stop_reason(&events), Some(StopReason::ToolUse));
        assert!(matches!(events.last(), Some(StreamEvent::MessageStop)));
    }

    #[test]
    fn withheld_text_that_is_not_a_tool_call_is_flushed() {
        let mut state = OllamaStreamState::new(vec![read_file_tool()]);

        assert!(state.on_chunk(chunk("{ just braces }", true)).is_empty());

        let events = state.finish();
        assert_eq!(texts(&events), ["{ just braces }"]);
        assert_eq!(stop_reason(&events), Some(StopReason::EndTurn));
    }

    #[test]
    fn usage_comes_from_the_done_chunk() {
        let mut state = OllamaStreamState::new(vec![]);
        state.on_chunk(chunk("Hi.", false));
        let mut last = chunk("", true);
        last.final_data = Some(ChatMessageFinalResponseData {
            total_duration: 3_000_000,
            load_duration: 1_000_000,
            prompt_eval_count: 12,
            prompt_eval_cached_count: None,
            prompt_eval_duration: 1_000_000,
            eval_count: 3,
            eval_duration: 1_000_000,
        });
        state.on_chunk(last);

        let usage = state
            .finish()
            .iter()
            .find_map(|e| match e {
                StreamEvent::MessageDelta { usage, .. } => Some(*usage),
                _ => None,
            })
            .expect("usage reported");
        assert_eq!((usage.input_tokens, usage.output_tokens), (12, 3));
    }

    /// Regression: `stream()` used to read the whole response before yielding
    /// any event, so callers saw nothing until the model had finished.
    #[tokio::test]
    async fn text_arrives_before_the_response_is_complete() {
        let line = |content: &str, done: bool| {
            let mut value = serde_json::json!({
                "model": "m",
                "created_at": "2026-01-01T00:00:00Z",
                "message": { "role": "assistant", "content": content },
                "done": done,
            });
            if done {
                for key in [
                    "total_duration",
                    "load_duration",
                    "prompt_eval_count",
                    "prompt_eval_duration",
                    "eval_count",
                    "eval_duration",
                ] {
                    value[key] = serde_json::json!(1);
                }
            }
            format!("{value}\n")
        };
        let (release, held) = tokio::sync::oneshot::channel();
        let url = held_response_server(
            "application/x-ndjson",
            line("Hello", false),
            line(" there.", true),
            held,
        )
        .await;
        let provider = OllamaProvider::new(url);
        let request = LLMRequest::new("m", vec![Message::user("hi")]);

        // The server holds back the rest of the response: the first text must
        // already be here. A provider that buffers the body hangs instead.
        let mut stream = tokio::time::timeout(Duration::from_secs(10), async {
            let mut stream = provider.stream(request).await.expect("stream starts");
            loop {
                match stream.next().await {
                    Some(Ok(StreamEvent::ContentBlockDelta {
                        delta: ContentDelta::TextDelta { text },
                        ..
                    })) => {
                        assert_eq!(text, "Hello");
                        break stream;
                    }
                    Some(Ok(_)) => {}
                    other => panic!("stream ended before any text: {other:?}"),
                }
            }
        })
        .await
        .expect("first text arrives while the server is still holding the response");

        release.send(()).expect("server is waiting");
        let mut rest = Vec::new();
        while let Some(event) = stream.next().await {
            rest.push(event.expect("no stream error"));
        }
        assert_eq!(texts(&rest), [" there."]);
        assert_eq!(stop_reason(&rest), Some(StopReason::EndTurn));
        assert!(matches!(rest.last(), Some(StreamEvent::MessageStop)));
    }

    /// Regression: once text had been sent, a later `{...}` chunk was withheld
    /// and then run as a tool call, which `complete` treats as plain text.
    #[test]
    fn json_after_text_is_streamed_as_text_and_never_run() {
        let mut state = OllamaStreamState::new(vec![read_file_tool()]);
        let intro = "Here is the JSON you asked for:\n";
        assert_eq!(texts(&state.on_chunk(chunk(intro, false))), [intro]);

        let call = r#"{"name": "read_file", "arguments": {"path": "a.rs"}}"#;
        assert_eq!(
            texts(&state.on_chunk(chunk(call, false))),
            [call],
            "sent at once, not withheld"
        );
        state.on_chunk(chunk("", true));

        let events = state.finish();
        assert!(
            !events.iter().any(|e| matches!(
                e,
                StreamEvent::ContentBlockStart {
                    content_block: ContentBlock::ToolUse { .. },
                    ..
                }
            )),
            "prose followed by JSON is not a tool call"
        );
        assert_eq!(stop_reason(&events), Some(StopReason::EndTurn));
    }

    /// Regression: a code fence after some text held back the rest of the
    /// reply until the model finished.
    #[test]
    fn a_code_block_after_text_streams_immediately() {
        let mut state = OllamaStreamState::new(vec![]);
        state.on_chunk(chunk("Sure, here's the code:\n", false));
        assert_eq!(texts(&state.on_chunk(chunk("```", false))), ["```"]);
        assert_eq!(
            texts(&state.on_chunk(chunk("rust\nfn main() {}\n```", false))),
            ["rust\nfn main() {}\n```"]
        );
    }

    /// Regression: a reply that ended without Ollama's final `done` chunk
    /// (the model failed mid-reply) looked like a normal, complete reply.
    #[tokio::test]
    async fn a_reply_cut_off_before_the_done_chunk_is_an_error() {
        let line = serde_json::json!({
            "model": "m",
            "created_at": "2026-01-01T00:00:00Z",
            "message": { "role": "assistant", "content": "Half an ans" },
            "done": false,
        });
        let (release, held) = tokio::sync::oneshot::channel();
        let url = held_response_server(
            "application/x-ndjson",
            format!("{line}\n"),
            String::new(),
            held,
        )
        .await;
        let provider = OllamaProvider::new(url);
        let request = LLMRequest::new("m", vec![Message::user("hi")]);

        let last = tokio::time::timeout(Duration::from_secs(10), async {
            let mut stream = provider.stream(request).await.expect("stream starts");
            release.send(()).expect("server is waiting");
            let mut last = None;
            while let Some(event) = stream.next().await {
                last = Some(event);
            }
            last
        })
        .await
        .expect("the stream ends");

        match last {
            Some(Err(ProviderError::StreamError(message))) => {
                assert!(message.contains("before finishing"), "{message}")
            }
            other => panic!("expected a stream error at the end, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn ollama_stream_error_is_reported() {
        let (release, held) = tokio::sync::oneshot::channel();
        let url = held_response_server(
            "application/x-ndjson",
            "{\"error\":\"model failed\"}\n".to_string(),
            String::new(),
            held,
        )
        .await;
        let provider = OllamaProvider::new(url);
        let request = LLMRequest::new("m", vec![Message::user("hi")]);

        let last = tokio::time::timeout(Duration::from_secs(10), async {
            let mut stream = provider.stream(request).await.expect("stream starts");
            release.send(()).expect("server is waiting");
            let mut last = None;
            while let Some(event) = stream.next().await {
                last = Some(event);
            }
            last
        })
        .await
        .expect("the stream ends");

        match last {
            Some(Err(ProviderError::StreamError(message))) => {
                assert!(message.contains("model failed"), "{message}")
            }
            other => panic!("expected an Ollama stream error, got {other:?}"),
        }
    }
}
