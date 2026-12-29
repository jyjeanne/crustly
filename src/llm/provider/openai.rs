//! OpenAI Provider Implementation
//!
//! Implements the Provider trait for OpenAI's GPT models.
//!
//! ## Supported Models
//! - gpt-4-turbo-preview
//! - gpt-4
//! - gpt-4-32k
//! - gpt-3.5-turbo
//! - gpt-3.5-turbo-16k
//!
//! ## Compatibility
//! This implementation also works with OpenAI-compatible APIs:
//! - Local LLMs via LM Studio (http://localhost:1234/v1)
//! - Ollama with OpenAI compatibility (http://localhost:11434/v1)
//! - LocalAI and other compatible APIs
//!
//! ## Strict mode (named OpenAI-compatible instances)
//! [`OpenAIProvider::compatible`] serves `[providers.openai_compatible.<name>]`
//! (e.g. a local Strata server) through this same code, with stricter rules
//! that would change behaviour for cloud OpenAI users if applied everywhere:
//! no automatic retry, separate header / stream-idle / total timeouts, no
//! redirects, a stream that ends without `[DONE]` or a finish reason is an
//! [`ProviderError::IncompleteResponse`], malformed events and duplicate
//! tool-call ids are protocol errors, and `response_format` is not sent with
//! tools. See `docs/guides/STRATA_GUIDE.md`.

use super::capability::{Cap, Fingerprint};
use super::chat_content::{MessageContent, MessageParts};
use super::error::{ProviderError, Result};
use super::openai_compatible::{
    self as compat, error_message_from_body, error_type_from_body, is_host_check_rejection,
    sanitize_server_message, ContextWindow, HttpTimeouts,
};
use super::r#trait::{Provider, ProviderStream};
use super::sse::{SseDecoder, SseItem};
use super::types::*;
use super::vision::{DetectedModels, ImageSettings, Relay};
use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;

const DEFAULT_OPENAI_API_URL: &str = "https://api.openai.com/v1/chat/completions";
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(120);
const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const DEFAULT_POOL_IDLE_TIMEOUT: Duration = Duration::from_secs(90);

/// No real model emits more than a handful of parallel tool calls in one
/// response, so a streamed tool-call delta's `index` (read straight off the
/// wire with no upper bound from the, possibly third-party/local, endpoint)
/// is capped here.
const MAX_TOOL_CALL_INDEX: usize = 128;

/// Whether a streamed tool-call delta's index is safe to use for growing
/// `tool_call_builders`. Guards against a malformed/hostile response (e.g.
/// `"index": 500000000`) forcing a huge allocation - fatal here since the
/// crate is built with `panic = "abort"`.
fn tool_call_index_in_bounds(idx: usize) -> bool {
    idx <= MAX_TOOL_CALL_INDEX
}

/// How the API key is sent. OpenAI (and every OpenAI-compatible local
/// server this provider also drives) expects `Authorization: Bearer <key>`.
/// Azure OpenAI's REST API rejects that for key-based auth - it requires a
/// plain `api-key: <key>` header instead (`Bearer` is only valid there for
/// Entra ID/AAD tokens, which this provider doesn't implement) - so
/// `AzureOpenAIProvider` selects the other variant via
/// [`OpenAIProvider::with_api_key_header`].
#[derive(Clone, Copy, PartialEq, Eq)]
enum AuthStyle {
    Bearer,
    ApiKeyHeader,
}

/// The API-key placeholder of a provider that sends no key.
const NO_KEY: &str = "not-needed";

/// Settings of a named OpenAI-compatible instance (strict mode).
struct CompatState {
    timeouts: HttpTimeouts,
    local: bool,
    context: ContextWindow,
}

/// OpenAI provider for GPT models
#[derive(Clone)]
pub struct OpenAIProvider {
    api_key: String,
    base_url: String,
    client: Client,
    custom_default_model: Option<String>,
    auth_style: AuthStyle,
    /// `name()`: "openai", or the instance name in strict mode.
    name: String,
    /// Set for a named OpenAI-compatible instance.
    compat: Option<Arc<CompatState>>,
    images: ImageSettings,
    /// What the server said about its models' vision.
    described: DetectedModels,
}

impl OpenAIProvider {
    /// Create a new OpenAI provider with official API
    pub fn new(api_key: String) -> Self {
        // No client-wide total timeout: it would cut an active stream
        // (review E-05). `send` applies the deadlines per request.
        let client = crate::utils::http::build(|builder| {
            builder
                .connect_timeout(DEFAULT_CONNECT_TIMEOUT)
                .pool_idle_timeout(DEFAULT_POOL_IDLE_TIMEOUT)
                .pool_max_idle_per_host(2)
        })
        .expect("Failed to create HTTP client");

        Self {
            api_key,
            base_url: DEFAULT_OPENAI_API_URL.to_string(),
            client,
            custom_default_model: None,
            auth_style: AuthStyle::Bearer,
            name: "openai".to_string(),
            compat: None,
            images: ImageSettings::default(),
            described: DetectedModels::default(),
        }
    }

    /// Create provider for local LLM (LM Studio, Ollama, etc.)
    pub fn local(base_url: String) -> Self {
        // No client-wide total timeout: it would cut an active stream
        // (review E-05). `send` applies the deadlines per request.
        let client = crate::utils::http::build(|builder| {
            builder
                .connect_timeout(DEFAULT_CONNECT_TIMEOUT)
                .pool_idle_timeout(DEFAULT_POOL_IDLE_TIMEOUT)
                .pool_max_idle_per_host(2)
        })
        .expect("Failed to create HTTP client");

        Self {
            api_key: NO_KEY.to_string(),
            base_url,
            client,
            custom_default_model: None,
            auth_style: AuthStyle::Bearer,
            name: "openai".to_string(),
            compat: None,
            images: ImageSettings::default(),
            described: DetectedModels::default(),
        }
    }

    /// Create with custom base URL
    pub fn with_base_url(api_key: String, base_url: String) -> Self {
        // No client-wide total timeout: it would cut an active stream
        // (review E-05). `send` applies the deadlines per request.
        let client = crate::utils::http::build(|builder| {
            builder
                .connect_timeout(DEFAULT_CONNECT_TIMEOUT)
                .pool_idle_timeout(DEFAULT_POOL_IDLE_TIMEOUT)
                .pool_max_idle_per_host(2)
        })
        .expect("Failed to create HTTP client");

        Self {
            api_key,
            base_url,
            client,
            custom_default_model: None,
            auth_style: AuthStyle::Bearer,
            name: "openai".to_string(),
            compat: None,
            images: ImageSettings::default(),
            described: DetectedModels::default(),
        }
    }

    /// A named OpenAI-compatible instance (`[providers.openai_compatible.<name>]`)
    /// in strict mode: `endpoint` is the normalized Chat Completions URL,
    /// `api_key` is sent as a bearer token only when present, `model` is the
    /// label sent as `model`.
    pub fn compatible(
        name: &str,
        endpoint: reqwest::Url,
        api_key: Option<String>,
        model: String,
        timeouts: HttpTimeouts,
        local: bool,
        context_window: Option<u32>,
    ) -> Self {
        // No total timeout on the client: a streamed reply may legitimately
        // last longer than any fixed bound. `send` applies the header and
        // total deadlines per request, the stream applies the idle timeout.
        // No redirects, so the Authorization header never reaches another
        // origin.
        let client = crate::utils::http::build(|builder| {
            builder
                .connect_timeout(timeouts.connect)
                .pool_idle_timeout(DEFAULT_POOL_IDLE_TIMEOUT)
                .pool_max_idle_per_host(2)
                .redirect(reqwest::redirect::Policy::none())
        })
        .expect("Failed to create HTTP client");
        Self {
            api_key: api_key
                .map(|k| k.trim().to_string())
                .filter(|k| !k.is_empty())
                .unwrap_or_else(|| NO_KEY.to_string()),
            base_url: endpoint.to_string(),
            client,
            custom_default_model: Some(model),
            auth_style: AuthStyle::Bearer,
            name: name.to_string(),
            compat: Some(Arc::new(CompatState {
                timeouts,
                local,
                context: ContextWindow::new(context_window),
            })),
            images: ImageSettings::default(),
            described: DetectedModels::default(),
        }
    }

    /// The user's `vision` and `image_tokens` keys.
    pub fn with_images(mut self, images: ImageSettings) -> Self {
        self.images = images;
        self
    }

    /// Whether a tool call the model printed as text is recovered (review
    /// E-07): on OpenAI-compatible servers, whose templates sometimes print
    /// the call instead of returning it, and never on api.openai.com or
    /// Azure. A native call always wins; recovery is strict
    /// (`tool_call_recovery`): the whole reply, or a fenced block, must be
    /// one call to an offered tool.
    fn recovers_printed_calls(&self) -> bool {
        self.base_url != DEFAULT_OPENAI_API_URL && self.auth_style == AuthStyle::Bearer
    }

    /// Whether this is a named instance in strict mode.
    pub fn is_strict(&self) -> bool {
        self.compat.is_some()
    }

    /// Ask the server for its context size in the background (strict mode
    /// only; needs a Tokio runtime). The result applies from the next
    /// request; inference never waits for it.
    pub fn spawn_context_discovery(&self) {
        let Some(state) = self.compat.clone() else {
            return;
        };
        let Ok(handle) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let Ok(endpoint) = reqwest::Url::parse(&self.base_url) else {
            return;
        };
        let client = self.client.clone();
        let key = self.api_key().map(str::to_string);
        let name = self.name.clone();
        handle.spawn(async move {
            if let Some(n) =
                compat::discover_context_window(&client, &endpoint, key.as_deref()).await
            {
                tracing::info!("{name}: the server reports a {n}-token context window");
                state.context.record_discovered(n, &name);
            }
        });
    }

    /// The configured key, if any.
    fn api_key(&self) -> Option<&str> {
        (self.api_key != NO_KEY).then_some(self.api_key.as_str())
    }

    /// Send `request` with its deadlines. Strict mode: the configured header
    /// and total deadlines. Otherwise: a 120 s total deadline for a
    /// non-streaming request; 120 s for the headers of a streaming one, whose
    /// body then only has the idle limit (see `stream`).
    async fn send(
        &self,
        mut request: reqwest::RequestBuilder,
        streaming: bool,
    ) -> Result<reqwest::Response> {
        let Some(state) = &self.compat else {
            if streaming {
                return super::deadline::send_streaming(request, DEFAULT_TIMEOUT).await;
            }
            return Ok(super::deadline::bounded(request, DEFAULT_TIMEOUT)
                .send()
                .await?);
        };
        if let Some(total) = state.timeouts.request {
            request = request.timeout(total);
        }
        let wait = state.timeouts.response_headers;
        match tokio::time::timeout(wait, request.send()).await {
            Ok(response) => Ok(response?),
            Err(_) => Err(ProviderError::Timeout(wait.as_secs())),
        }
    }

    /// Set custom default model (useful for local LLMs with specific model names)
    pub fn with_default_model(mut self, model: String) -> Self {
        self.custom_default_model = Some(model);
        self
    }

    /// Send the API key as a plain `api-key` header instead of
    /// `Authorization: Bearer`. Azure OpenAI's REST API requires this for
    /// key-based auth - `Bearer` is only valid there for Entra ID/AAD
    /// tokens - so every request made with the default `Bearer` style
    /// failed with 401 Unauthorized for any Azure OpenAI user, with no
    /// working code path. Used by `AzureOpenAIProvider`.
    pub(crate) fn with_api_key_header(mut self) -> Self {
        self.auth_style = AuthStyle::ApiKeyHeader;
        self
    }

    /// Build request headers.
    ///
    /// The API key is user/config-supplied and commonly picks up a trailing
    /// newline or other whitespace (e.g. loaded from a file/env var);
    /// `HeaderValue::parse` rejects any byte outside the printable-ASCII
    /// header range, so an `.expect()` here used to crash the whole process
    /// on the very first request. Trim first and return a proper error for
    /// anything still invalid instead of panicking.
    fn headers(&self) -> Result<reqwest::header::HeaderMap> {
        let mut headers = reqwest::header::HeaderMap::new();

        // Only add authorization when a key is configured.
        if self.api_key != NO_KEY {
            match self.auth_style {
                AuthStyle::Bearer => {
                    headers.insert(
                        reqwest::header::AUTHORIZATION,
                        format!("Bearer {}", self.api_key.trim())
                            .parse()
                            .map_err(|_| ProviderError::InvalidApiKey)?,
                    );
                }
                AuthStyle::ApiKeyHeader => {
                    headers.insert(
                        "api-key",
                        self.api_key
                            .trim()
                            .parse()
                            .map_err(|_| ProviderError::InvalidApiKey)?,
                    );
                }
            }
        }

        headers.insert(
            reqwest::header::CONTENT_TYPE,
            "application/json"
                .parse()
                .expect("static content-type string is always a valid header value"),
        );

        Ok(headers)
    }

    /// Convert our generic request to OpenAI-specific format
    fn to_openai_request(&self, request: LLMRequest) -> Result<OpenAIRequest> {
        let mut messages = Vec::new();

        // Add system message if present
        if let Some(system) = request.system {
            messages.push(OpenAIRequestMessage {
                role: "system".to_string(),
                content: Some(system.into()),
                tool_calls: None,
                tool_call_id: None,
            });
        }

        // Add conversation messages
        for msg in request.messages {
            let role = match msg.role {
                Role::User => "user",
                Role::Assistant => "assistant",
                Role::System => "system",
            };

            // Separate content blocks by type
            let mut text_parts = Vec::new();
            let mut tool_uses = Vec::new();
            let mut tool_results = Vec::new();
            let mut parts = MessageParts::default();

            for block in msg.content {
                match block {
                    ContentBlock::Text { text } => {
                        parts.text(&text);
                        text_parts.push(text);
                    }
                    ContentBlock::ToolUse { id, name, input } => {
                        tool_uses.push((id, name, input));
                    }
                    ContentBlock::ToolResult {
                        tool_use_id,
                        content,
                        ..
                    } => {
                        tool_results.push((tool_use_id, content));
                    }
                    ContentBlock::Image { source } => parts.image(source)?,
                    ContentBlock::Thinking { .. } => {
                        // Thinking blocks are Anthropic-specific; skip for OpenAI
                    }
                }
            }

            // Handle assistant messages with tool calls
            if !tool_uses.is_empty() {
                let openai_tool_calls = tool_uses
                    .into_iter()
                    .map(|(id, name, input)| OpenAIToolCall {
                        id,
                        r#type: "function".to_string(),
                        function: OpenAIFunctionCall {
                            name,
                            arguments: serde_json::to_string(&input).unwrap_or_default(),
                        },
                    })
                    .collect();

                let content_str = if text_parts.is_empty() {
                    None
                } else {
                    Some(text_parts.join("\n").into())
                };

                messages.push(OpenAIRequestMessage {
                    role: role.to_string(),
                    content: content_str,
                    tool_calls: Some(openai_tool_calls),
                    tool_call_id: None,
                });
            }
            // Handle tool result messages
            else if !tool_results.is_empty() {
                for (tool_use_id, content) in tool_results {
                    messages.push(OpenAIRequestMessage {
                        role: "tool".to_string(),
                        content: Some(content.into()),
                        tool_calls: None,
                        tool_call_id: Some(tool_use_id),
                    });
                }
                // Text sent with the results (notes saved about the files the
                // tools used) follows them as a user message; `tool` messages
                // carry only results.
                if !text_parts.is_empty() {
                    messages.push(OpenAIRequestMessage {
                        role: "user".to_string(),
                        content: Some(text_parts.join("\n").into()),
                        tool_calls: None,
                        tool_call_id: None,
                    });
                }
            }
            // Handle regular text messages
            else {
                // A list only when there is an image: some servers accept
                // nothing but a string.
                let content = parts
                    .into_content()
                    .unwrap_or_else(|| text_parts.join("\n").into());

                messages.push(OpenAIRequestMessage {
                    role: role.to_string(),
                    content: Some(content),
                    tool_calls: None,
                    tool_call_id: None,
                });
            }
        }

        // Convert tools to OpenAI format
        let tools = request.tools.map(|tools| {
            tools
                .iter()
                .map(|tool| OpenAITool {
                    r#type: "function".to_string(),
                    function: OpenAIFunction {
                        name: tool.name.clone(),
                        description: tool.description.clone(),
                        parameters: tool.input_schema.clone(),
                    },
                })
                .collect()
        });

        // Set tool_choice to "auto" whenever tools are present so that models
        // (including Ollama-hosted ones) reliably invoke tools instead of
        // responding with plain text.
        let tool_choice = tools.as_ref().map(|_| "auto".to_string());

        // Some local runtimes (Strata) refuse `response_format` together
        // with tools; a named instance does not send the combination.
        let response_format = match request.response_format {
            Some(_) if self.is_strict() && tools.is_some() => {
                tracing::debug!("{}: response_format not sent with tools", self.name);
                None
            }
            other => other,
        };

        // Map Anthropic-style thinking config to OpenAI/Ollama reasoning_effort.
        // This enables the reasoning trace on thinking-capable models such as
        // DeepSeek-R1, Qwen3, and GPT-OSS served through Ollama.
        let reasoning_effort = request.thinking.as_ref().map(|t| match t.budget_tokens {
            0..=2_000 => "low".to_string(),
            2_001..=8_000 => "medium".to_string(),
            _ => "high".to_string(),
        });

        Ok(OpenAIRequest {
            model: request.model,
            messages,
            temperature: request.temperature,
            top_p: request.top_p,
            seed: request.seed,
            stop: request.stop,
            frequency_penalty: request.frequency_penalty,
            presence_penalty: request.presence_penalty,
            max_tokens: request.max_tokens,
            stream: Some(request.stream),
            stream_options: None, // set to include_usage=true by stream()
            tools,
            tool_choice,
            reasoning_effort,
            response_format,
        })
    }

    /// Convert OpenAI response to our generic format
    #[allow(clippy::wrong_self_convention)]
    fn from_openai_response(
        &self,
        response: OpenAIResponse,
        offered: &[Tool],
    ) -> Result<LLMResponse> {
        if self.is_strict() && response.choices.is_empty() {
            return Err(ProviderError::StreamError(
                "protocol error: the reply has no choices".to_string(),
            ));
        }
        let choice = response
            .choices
            .into_iter()
            .next()
            .unwrap_or_else(|| OpenAIChoice {
                index: 0,
                message: OpenAIMessage {
                    role: "assistant".to_string(),
                    content: Some(String::new()),
                    tool_calls: None,
                    tool_call_id: None,
                    reasoning_content: None,
                },
                finish_reason: Some("error".to_string()),
            });

        // Convert content to content blocks
        let mut content_blocks = Vec::new();

        // --- Reasoning / thinking block ---
        //
        // Priority:
        //  1. `reasoning_content` field (DeepSeek-R1 direct API, some OpenAI-compat servers)
        //  2. `<think>…</think>` tags embedded in the text content (Ollama DeepSeek-R1, QwQ-32B)
        let (thinking_text, visible_text) = {
            // Resolve reasoning_content first.
            let explicit_thinking = choice.message.reasoning_content.clone();

            match choice.message.content.as_deref() {
                Some(text) if !text.is_empty() => {
                    if let Some(r) = explicit_thinking.filter(|s| !s.is_empty()) {
                        // API provided reasoning separately — preserve content verbatim.
                        // Do NOT strip any tags, as they may be intentional display text.
                        (r, text.to_string())
                    } else {
                        // No separate reasoning field — extract from <think> tags if present.
                        let (tag_thinking, cleaned) =
                            crate::llm::provider::extract_think_tags(text);
                        (tag_thinking, cleaned)
                    }
                }
                _ => {
                    let thinking = explicit_thinking.unwrap_or_default();
                    (thinking, String::new())
                }
            }
        };

        if !thinking_text.is_empty() {
            content_blocks.push(ContentBlock::Thinking {
                thinking: thinking_text,
            });
        }

        // A call printed as text, when the server returned none natively.
        let has_native_calls = choice
            .message
            .tool_calls
            .as_ref()
            .is_some_and(|calls| !calls.is_empty());
        let recovered = if self.recovers_printed_calls() && !has_native_calls {
            super::tool_call_recovery::tool_call_from_content(&visible_text, offered)
        } else {
            None
        };

        // Add visible text content if present (not when it was the call).
        if recovered.is_none() && !visible_text.is_empty() {
            content_blocks.push(ContentBlock::Text { text: visible_text });
        }
        if let Some((name, input)) = &recovered {
            tracing::debug!("Recovered a tool call to '{name}' printed as text");
            content_blocks.push(ContentBlock::ToolUse {
                id: "call_recovered_0".to_string(),
                name: name.clone(),
                input: input.clone(),
            });
        }

        // Convert tool_calls to ToolUse content blocks
        if let Some(tool_calls) = choice.message.tool_calls {
            tracing::debug!(
                "Converting {} tool calls from OpenAI response",
                tool_calls.len()
            );
            let mut seen_ids = std::collections::HashSet::new();
            for (i, mut tool_call) in tool_calls.into_iter().enumerate() {
                if self.is_strict() {
                    if tool_call.function.name.is_empty() {
                        return Err(ProviderError::StreamError(format!(
                            "protocol error: tool call {i} has no name"
                        )));
                    }
                    if tool_call.id.is_empty() {
                        tool_call.id = format!("call_{i}");
                    }
                    if !seen_ids.insert(tool_call.id.clone()) {
                        return Err(ProviderError::StreamError(format!(
                            "protocol error: duplicate tool call id '{}'",
                            tool_call.id
                        )));
                    }
                }
                let input =
                    parse_tool_arguments(&tool_call.function.name, &tool_call.function.arguments);

                tracing::debug!(
                    "Converted tool call: {} with id {}",
                    tool_call.function.name,
                    tool_call.id
                );

                content_blocks.push(ContentBlock::ToolUse {
                    id: tool_call.id,
                    name: tool_call.function.name,
                    input,
                });
            }
        }

        // Map finish_reason to StopReason
        let stop_reason = choice
            .finish_reason
            .and_then(|reason| match reason.as_str() {
                "stop" => Some(StopReason::EndTurn),
                "length" => Some(StopReason::MaxTokens),
                "tool_calls" | "function_call" => Some(StopReason::ToolUse),
                _ => None,
            });
        let stop_reason = if recovered.is_some() {
            Some(StopReason::ToolUse)
        } else {
            stop_reason
        };

        let timings = response
            .timings
            .as_ref()
            .and_then(compat::timings_from_value);
        Ok(LLMResponse {
            id: response.id,
            model: response.model,
            content: content_blocks,
            stop_reason,
            usage: usage_with_timings(response.usage.as_ref(), timings.as_ref()),
            cache_metrics: None,
            perf_metrics: timings.map(|t| t.perf),
        })
    }

    /// Handle API error response.
    ///
    /// The server's message is kept (sanitized: the key, bearer tokens and
    /// home paths removed, at most 500 characters). A named instance adds
    /// a hint for the cases a local runtime produces: refused key, refused
    /// `Host` header, busy or loading server.
    async fn handle_error(&self, response: reqwest::Response) -> ProviderError {
        let status = response.status().as_u16();

        // Retry-After can be either seconds or an HTTP date; only seconds
        // are used.
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.trim().parse::<u64>().ok());

        let body = response.text().await.unwrap_or_default();
        let error_type = error_type_from_body(&body);
        let message = error_message_from_body(&body)
            .map(|m| sanitize_server_message(&m, self.api_key()))
            .unwrap_or_else(|| format!("HTTP {status} with no error message"));

        if status == 429 {
            let message = match retry_after {
                Some(secs) => format!("{message} (retry after {secs} seconds)"),
                None => format!("{message} (rate limited, please retry later)"),
            };
            return ProviderError::RateLimitExceeded(message);
        }

        let (message, error_type) = if self.is_strict() {
            self.explain_status(status, message, error_type, retry_after)
        } else {
            (message, error_type)
        };
        ProviderError::ApiError {
            status,
            message,
            error_type,
        }
    }

    /// Strict mode: the message of a failed request with what to do about it.
    fn explain_status(
        &self,
        status: u16,
        message: String,
        error_type: Option<String>,
        retry_after: Option<u64>,
    ) -> (String, Option<String>) {
        let name = &self.name;
        match status {
            401 => (
                format!(
                    "authentication failed: {message} (check the API key of \
                     [providers.openai_compatible.{name}])"
                ),
                error_type,
            ),
            403 if is_host_check_rejection(&message) => (
                format!(
                    "{message} (the server refused the Host header: add this host name to \
                     the server's allowed hosts, use its IP address, or configure an API key)"
                ),
                Some(super::error::HOST_NOT_ALLOWED.to_string()),
            ),
            403 => (
                format!(
                    "access refused: {message} (check the API key of \
                     [providers.openai_compatible.{name}])"
                ),
                error_type,
            ),
            503 => {
                let retry = retry_after
                    .map(|s| format!("; the server suggests retrying after {s} s"))
                    .unwrap_or_default();
                (
                    format!(
                        "{message} (the server is busy or cannot load the model right now{retry})"
                    ),
                    error_type,
                )
            }
            _ => (message, error_type),
        }
    }

    /// Strict mode: read a non-streaming body, bounded by the idle timeout.
    async fn read_json<T: serde::de::DeserializeOwned>(
        &self,
        response: reqwest::Response,
    ) -> Result<T> {
        let Some(state) = &self.compat else {
            return Ok(response.json().await?);
        };
        let idle = state.timeouts.stream_idle;
        let bytes = tokio::time::timeout(idle, response.bytes())
            .await
            .map_err(|_| ProviderError::Timeout(idle.as_secs()))??;
        serde_json::from_slice(&bytes).map_err(|e| {
            ProviderError::StreamError(format!("protocol error: the reply is not valid JSON ({e})"))
        })
    }
}

/// Tool-call arguments as JSON. Empty arguments are `{}` (a call without
/// arguments). Arguments that do not parse are kept as a JSON string: the
/// agent then refuses the call as "not a JSON object" with the expected
/// arguments listed. Replacing them with `{}` used to turn a malformed call
/// into a valid one for tools without required arguments.
fn parse_tool_arguments(name: &str, raw: &str) -> serde_json::Value {
    if raw.trim().is_empty() {
        return serde_json::json!({});
    }
    serde_json::from_str(raw).unwrap_or_else(|e| {
        tracing::warn!(
            "Tool arguments for '{}' are not valid JSON ({}; {} bytes); the call will be refused",
            name,
            e,
            raw.len()
        );
        serde_json::Value::String(raw.to_string())
    })
}

/// Strict mode: a streamed reply must be `text/event-stream` in UTF-8. A
/// missing `Content-Type` is accepted.
fn check_event_stream(headers: &reqwest::header::HeaderMap) -> Result<()> {
    let Some(value) = headers.get(reqwest::header::CONTENT_TYPE) else {
        return Ok(());
    };
    let value = value.to_str().unwrap_or_default().to_ascii_lowercase();
    let mut parts = value.split(';');
    let mime = parts.next().unwrap_or_default().trim();
    if mime != "text/event-stream" {
        return Err(ProviderError::StreamError(format!(
            "protocol error: expected a text/event-stream reply, got '{mime}'"
        )));
    }
    for part in parts {
        if let Some(charset) = part.trim().strip_prefix("charset=") {
            let charset = charset.trim_matches('"');
            if !charset.eq_ignore_ascii_case("utf-8") && !charset.eq_ignore_ascii_case("utf8") {
                return Err(ProviderError::StreamError(format!(
                    "protocol error: unsupported stream charset '{charset}'"
                )));
            }
        }
    }
    Ok(())
}

#[async_trait]
impl Provider for OpenAIProvider {
    async fn complete(&self, request: LLMRequest) -> Result<LLMResponse> {
        use super::retry::{retry_with_backoff, RetryConfig};

        let model = request.model.clone();
        let message_count = request.messages.len();
        let offered = request.tools.clone().unwrap_or_default();
        let openai_request = self.to_openai_request(request)?;
        // A named instance never retries: a generation request may use
        // minutes of compute even when no answer arrives (spec §8.3).
        let retry_config = if self.is_strict() {
            RetryConfig::no_retry()
        } else {
            RetryConfig::default()
        };

        let tool_count = openai_request.tools.as_ref().map(|t| t.len()).unwrap_or(0);
        tracing::info!(
            "OpenAI API request: model={}, messages={}, max_tokens={}, tools={}",
            model,
            message_count,
            openai_request.max_tokens.unwrap_or(4096),
            tool_count
        );
        if tool_count == 0 {
            tracing::warn!(
                "OpenAI request has NO tools - LLM won't know about file/bash operations!"
            );
        }

        // Retry the entire API call with exponential backoff
        let result = retry_with_backoff(
            || async {
                tracing::debug!("Sending request to OpenAI API: {}", self.base_url);
                let response = self
                    .send(
                        self.client
                            .post(&self.base_url)
                            .headers(self.headers()?)
                            .json(&openai_request),
                        false,
                    )
                    .await?;

                let status = response.status();
                tracing::debug!("OpenAI API response status: {}", status);

                if !status.is_success() {
                    return Err(self.handle_error(response).await);
                }

                let openai_response: OpenAIResponse = self.read_json(response).await?;
                let llm_response = self.from_openai_response(openai_response, &offered)?;

                tracing::info!(
                    "OpenAI API response: input_tokens={}, output_tokens={}, stop_reason={:?}",
                    llm_response.usage.input_tokens,
                    llm_response.usage.output_tokens,
                    llm_response.stop_reason
                );

                Ok(llm_response)
            },
            &retry_config,
        )
        .await;

        if let Err(ref e) = result {
            tracing::error!("OpenAI API request failed: {}", e);
        }

        result
    }

    async fn stream(&self, request: LLMRequest) -> Result<ProviderStream> {
        use super::retry::{retry_with_backoff, RetryConfig};

        let model = request.model.clone();
        let message_count = request.messages.len();
        tracing::info!(
            "OpenAI streaming request: model={}, messages={}",
            model,
            message_count
        );

        let offered = if self.recovers_printed_calls() {
            request.tools.clone().unwrap_or_default()
        } else {
            Vec::new()
        };
        let mut openai_request = self.to_openai_request(request)?;
        openai_request.stream = Some(true);
        // Request token usage in the final SSE chunk — required for Ollama to
        // report non-zero counts in streaming mode.
        openai_request.stream_options = Some(OpenAIStreamOptions {
            include_usage: true,
        });
        let strict = self.is_strict();
        let retry_config = if strict {
            RetryConfig::no_retry()
        } else {
            RetryConfig::default()
        };

        // Retry the stream connection establishment
        let response = retry_with_backoff(
            || async {
                let response = self
                    .send(
                        self.client
                            .post(&self.base_url)
                            .headers(self.headers()?)
                            .json(&openai_request),
                        true,
                    )
                    .await?;

                if !response.status().is_success() {
                    return Err(self.handle_error(response).await);
                }

                Ok(response)
            },
            &retry_config,
        )
        .await?;
        if strict {
            check_event_stream(response.headers())?;
        }
        // Strict: the configured idle limit. Otherwise 120 s of silence, the
        // bound the old client-wide timeout put on the whole reply.
        let idle = self
            .compat
            .as_ref()
            .map_or(DEFAULT_TIMEOUT, |c| c.timeouts.stream_idle);

        // Parse the Server-Sent Events as the bytes arrive, so text reaches the
        // caller token by token. Dropping the returned stream drops the HTTP
        // response with it.
        use futures::StreamExt as _;
        let bytes = Box::pin(response.bytes_stream());
        let events = futures::stream::unfold(
            (
                bytes,
                Some(
                    OpenAIStreamState::new(model)
                        .with_strict(strict)
                        .with_recovery(offered),
                ),
            ),
            move |(mut bytes, state)| async move {
                let mut state = state?;
                // Any bytes, keep-alive comments included, reset the idle timer.
                let next = match tokio::time::timeout(idle, bytes.next()).await {
                    Ok(next) => next,
                    Err(_) => {
                        return Some((
                            state.failed(ProviderError::Timeout(idle.as_secs())),
                            (bytes, None),
                        ))
                    }
                };
                let events = match next {
                    Some(Ok(chunk)) => {
                        let mut events = ok_events(state.on_bytes(&chunk));
                        if let Some(error) = state.error.take() {
                            events.extend(state.failed(error));
                        } else if !state.done {
                            return Some((events, (bytes, Some(state))));
                        } else {
                            // `[DONE]` arrived: finish without waiting for
                            // the server to close the connection.
                            events.extend(state.finish_checked());
                        }
                        events
                    }
                    Some(Err(e)) if strict => state.failed(ProviderError::IncompleteResponse {
                        reason: format!("the connection was lost mid-reply ({})", e.without_url()),
                        partial_text: String::new(),
                    }),
                    Some(Err(e)) => state.failed(ProviderError::StreamError(e.to_string())),
                    None => state.finish_checked(),
                };
                Some((events, (bytes, None)))
            },
        )
        .flat_map(futures::stream::iter);

        Ok(Box::pin(events))
    }

    fn supports_streaming(&self) -> bool {
        true
    }

    fn supports_tools(&self) -> bool {
        true
    }

    fn vision(&self, model: &str) -> Cap {
        self.images
            .vision_or(if self.base_url == DEFAULT_OPENAI_API_URL {
                super::vision::openai_vision(model)
            } else {
                self.described.get(model).vision
            })
    }

    async fn describe_model(&self, model: &str) {
        // OpenAI's own models are documented, and Azure's names are the
        // user's own: neither has anything to ask.
        if self.base_url == DEFAULT_OPENAI_API_URL || self.auth_style == AuthStyle::ApiKeyHeader {
            return;
        }
        let Ok(endpoint) = reqwest::Url::parse(&self.base_url) else {
            return;
        };
        let local = self.is_local();
        let found =
            super::vision::detect_compatible(&self.client, &endpoint, self.api_key(), model, local)
                .await;
        self.described.record(model, found);
    }

    fn relay(&self, model: &str) -> Relay {
        self.described.get(model).relay
    }

    fn fingerprint(&self, model: &str) -> Option<Fingerprint> {
        self.described.get(model).fingerprint
    }

    fn image_tokens(&self, _model: &str) -> Option<u32> {
        self.images.image_tokens
    }

    fn endpoint(&self) -> String {
        super::vision::display_endpoint(&self.base_url)
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn is_local(&self) -> bool {
        match &self.compat {
            Some(state) => state.local,
            // `[providers.openai] base_url` pointed at a local server.
            None => {
                self.base_url != DEFAULT_OPENAI_API_URL
                    && reqwest::Url::parse(&self.base_url)
                        .is_ok_and(|url| compat::endpoint_is_local(&url))
            }
        }
    }

    fn default_model(&self) -> &str {
        self.custom_default_model
            .as_deref()
            .unwrap_or("gpt-4-turbo-preview")
    }

    fn supported_models(&self) -> Vec<String> {
        if self.is_strict() {
            return vec![self.default_model().to_string()];
        }
        vec![
            "gpt-4-turbo-preview".to_string(),
            "gpt-4".to_string(),
            "gpt-4-32k".to_string(),
            "gpt-3.5-turbo".to_string(),
            "gpt-3.5-turbo-16k".to_string(),
        ]
    }

    fn context_window(&self, model: &str) -> Option<u32> {
        if let Some(state) = &self.compat {
            return Some(state.context.effective());
        }
        match model {
            "gpt-4-turbo-preview" => Some(128_000),
            "gpt-4" => Some(8_192),
            "gpt-4-32k" => Some(32_768),
            "gpt-3.5-turbo" => Some(4_096),
            "gpt-3.5-turbo-16k" => Some(16_384),
            // Return a conservative default for unknown models (e.g. Ollama-hosted models
            // like "llama3.2", "qwen2.5-coder:7b", etc.).  Most current local models
            // support at least 8 K tokens; without this, service.rs falls back to 4 096
            // and aggressively truncates conversation context.
            _ => Some(8_192),
        }
    }

    fn calculate_cost(&self, model: &str, input_tokens: u32, output_tokens: u32) -> f64 {
        if let Some(cost) = llm_prices::Provider::OpenAi
            .lookup(model)
            .and_then(|p| p.cost(input_tokens as u64, output_tokens as u64))
        {
            return cost;
        }
        if self.is_strict() {
            // A named instance usually serves a local model: no price.
            return 0.0;
        }
        // Costs per million tokens (as of 2024)
        let (input_cost, output_cost) = match model {
            "gpt-4-turbo-preview" => (10.0, 30.0),
            "gpt-4" => (30.0, 60.0),
            "gpt-4-32k" => (60.0, 120.0),
            "gpt-3.5-turbo" => (0.5, 1.5),
            "gpt-3.5-turbo-16k" => (3.0, 4.0),
            _ => {
                tracing::warn!(
                    "Unknown OpenAI model '{}' for cost calculation - recording $0.00",
                    model
                );
                return 0.0;
            }
        };

        let input_cost_total = (input_tokens as f64 / 1_000_000.0) * input_cost;
        let output_cost_total = (output_tokens as f64 / 1_000_000.0) * output_cost;

        input_cost_total + output_cost_total
    }
}

// ============================================================================
// OpenAI API Types
// ============================================================================

#[derive(Debug, Clone, Serialize)]
struct OpenAIRequest {
    model: String,
    messages: Vec<OpenAIRequestMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    /// Nucleus sampling (0.0–1.0). Use instead of temperature, not alongside.
    #[serde(skip_serializing_if = "Option::is_none")]
    top_p: Option<f32>,
    /// Random seed for reproducible outputs (Ollama + OpenAI).
    #[serde(skip_serializing_if = "Option::is_none")]
    seed: Option<u64>,
    /// Stop sequences — generation halts at first match.
    #[serde(skip_serializing_if = "Option::is_none")]
    stop: Option<Vec<String>>,
    /// Penalises already-seen tokens (−2.0..2.0); reduces repetition.
    #[serde(skip_serializing_if = "Option::is_none")]
    frequency_penalty: Option<f32>,
    /// Penalises tokens that have appeared at all (−2.0..2.0).
    #[serde(skip_serializing_if = "Option::is_none")]
    presence_penalty: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream: Option<bool>,
    /// When streaming, request token usage in the final SSE chunk.
    /// Required for Ollama — without this, streaming responses never include usage.
    #[serde(skip_serializing_if = "Option::is_none")]
    stream_options: Option<OpenAIStreamOptions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<OpenAITool>>,
    /// Set to "auto" whenever tools are present so local models (e.g. Ollama)
    /// reliably call tools instead of responding with plain text.
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_choice: Option<String>,
    /// Maps from ThinkingConfig to Ollama/OpenAI reasoning_effort levels.
    /// Enables reasoning traces for thinking models (DeepSeek-R1, Qwen3, etc.).
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_effort: Option<String>,
    /// JSON mode or structured output schema (OpenAI `response_format`).
    #[serde(skip_serializing_if = "Option::is_none")]
    response_format: Option<serde_json::Value>,
}

/// Controls streaming behaviour extras sent alongside `"stream": true`.
#[derive(Debug, Clone, Serialize)]
struct OpenAIStreamOptions {
    /// When true, the final SSE chunk includes a `usage` object with token counts.
    include_usage: bool,
}

#[derive(Debug, Clone, Serialize)]
struct OpenAIRequestMessage {
    role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<MessageContent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_calls: Option<Vec<OpenAIToolCall>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_call_id: Option<String>,
}

/// A message of a reply.
#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
struct OpenAIMessage {
    role: String,
    content: Option<String>,
    tool_calls: Option<Vec<OpenAIToolCall>>,
    tool_call_id: Option<String>,
    /// Reasoning trace returned by some models (e.g. DeepSeek-R1 via its own API).
    #[serde(default)]
    reasoning_content: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OpenAIToolCall {
    id: String,
    r#type: String,
    function: OpenAIFunctionCall,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct OpenAIFunctionCall {
    name: String,
    arguments: String,
}

#[derive(Debug, Clone, Serialize)]
struct OpenAITool {
    r#type: String,
    function: OpenAIFunction,
}

#[derive(Debug, Clone, Serialize)]
struct OpenAIFunction {
    name: String,
    description: String,
    parameters: serde_json::Value,
}

#[derive(Debug, Clone, Deserialize)]
struct OpenAIResponse {
    id: String,
    model: String,
    choices: Vec<OpenAIChoice>,
    // Ollama and some other local backends omit `usage` in certain responses.
    #[serde(default)]
    usage: Option<OpenAIUsage>,
    /// Per-reply timings (llama.cpp server, Strata); read tolerantly.
    #[serde(default)]
    timings: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
struct OpenAIChoice {
    index: u32,
    message: OpenAIMessage,
    finish_reason: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct OpenAIUsage {
    prompt_tokens: u32,
    completion_tokens: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
struct OpenAIStreamChunk {
    #[serde(default)]
    id: String,
    /// Some providers omit `model` from streaming chunks.
    #[serde(default)]
    model: Option<String>,
    choices: Vec<OpenAIStreamChoice>,
    /// Present in the final chunk when `stream_options.include_usage` is true.
    #[serde(default)]
    usage: Option<OpenAIUsage>,
    /// Per-reply timings, in the last chunk (llama.cpp server, Strata).
    #[serde(default)]
    timings: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
struct OpenAIStreamChoice {
    index: u32,
    delta: Option<OpenAIMessageDelta>,
    finish_reason: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
struct OpenAIMessageDelta {
    role: Option<String>,
    content: Option<String>,
    /// Streamed reasoning (DeepSeek, Strata, llama.cpp-based servers).
    #[serde(default)]
    reasoning_content: Option<String>,
    // Tool call deltas arrive as partial fragments across multiple SSE chunks.
    // Each entry may only carry `index`, `id`, `type`, or `function.{name,arguments}`.
    #[serde(default)]
    tool_calls: Vec<OpenAIToolCallDelta>,
}

/// A single streamed fragment of a tool call.
#[derive(Debug, Clone, Deserialize, Default)]
#[allow(dead_code)]
struct OpenAIToolCallDelta {
    /// Position in the tool_calls array (used to merge fragments).
    index: usize,
    /// Present only in the first chunk for this tool call.
    #[serde(default)]
    id: Option<String>,
    #[serde(rename = "type", default)]
    call_type: Option<String>,
    #[serde(default)]
    function: Option<OpenAIFunctionDelta>,
}

/// Streamed function name/arguments fragment.
#[derive(Debug, Clone, Deserialize, Default)]
struct OpenAIFunctionDelta {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    arguments: Option<String>,
}

/// Token counts from `usage`; where it is absent, from the reply's timings.
fn usage_with_timings(
    usage: Option<&OpenAIUsage>,
    timings: Option<&compat::ReplyTimings>,
) -> TokenUsage {
    TokenUsage {
        input_tokens: usage
            .map(|u| u.prompt_tokens)
            .or_else(|| timings.and_then(|t| t.prompt_tokens))
            .unwrap_or(0),
        output_tokens: usage
            .map(|u| u.completion_tokens)
            .or_else(|| timings.and_then(|t| t.output_tokens))
            .unwrap_or(0),
    }
}

fn ok_events(events: Vec<StreamEvent>) -> Vec<Result<StreamEvent>> {
    events.into_iter().map(Ok).collect()
}

/// A tool call assembled from its streamed fragments.
#[derive(Default)]
struct StreamedToolCall {
    id: String,
    name: String,
    arguments: String,
}

impl StreamedToolCall {
    /// A slot no fragment filled (a gap in the indices).
    fn is_empty(&self) -> bool {
        self.id.is_empty() && self.name.is_empty() && self.arguments.is_empty()
    }
}

/// Parses an OpenAI-compatible Server-Sent Events body into [`StreamEvent`]s
/// as the bytes arrive.
///
/// Text and reasoning deltas are forwarded as soon as their event is
/// complete. Tool calls arrive as fragments spread over many chunks:
///
/// ```text
/// chunk 1: { tool_calls: [{ index:0, id:"call_abc", type:"function", function:{name:"read_file"} }] }
/// chunk 2: { tool_calls: [{ index:0, function:{arguments:"{\"path\":"} }] }
/// chunk 3: { tool_calls: [{ index:0, function:{arguments:"\"src/main.rs\"}"} }] }
/// chunk N: { finish_reason: "tool_calls" }
/// ```
///
/// so they are assembled here and emitted as `ToolUse` blocks when the stream
/// ends. A fragment is never parsed on its own.
struct OpenAIStreamState {
    /// Model name from the request, used when the chunks don't carry one.
    request_model: String,
    decoder: SseDecoder,
    /// Named-instance rules (see the module documentation).
    strict: bool,
    message_started: bool,
    text_block_started: bool,
    tool_calls: Vec<StreamedToolCall>,
    finish_reason: Option<String>,
    /// From the final chunk when `stream_options.include_usage` is set.
    usage: Option<OpenAIUsage>,
    /// Set once the `[DONE]` marker has been read.
    done: bool,
    /// A protocol or server error that ends the stream.
    error: Option<ProviderError>,
    /// Tools offered with the request, when a call printed as text is
    /// recovered (E-07); empty otherwise.
    offered_tools: Vec<Tool>,
    /// Text held back while the reply could still be a printed call (it
    /// starts with `{` or a code fence).
    withheld: String,
    /// Per-reply timings, when the server sends them.
    timings: Option<compat::ReplyTimings>,
}

impl OpenAIStreamState {
    fn new(request_model: String) -> Self {
        Self {
            request_model,
            decoder: SseDecoder::lossy(),
            strict: false,
            message_started: false,
            text_block_started: false,
            tool_calls: Vec::new(),
            finish_reason: None,
            usage: None,
            done: false,
            error: None,
            offered_tools: Vec::new(),
            withheld: String::new(),
            timings: None,
        }
    }

    /// Recover a tool call printed as text, among `offered` (none: off).
    fn with_recovery(mut self, offered: Vec<Tool>) -> Self {
        self.offered_tools = offered;
        self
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

    fn emit_text(&mut self, text: String, events: &mut Vec<StreamEvent>) {
        if text.is_empty() {
            return;
        }
        self.open_text_block(events);
        events.push(StreamEvent::ContentBlockDelta {
            index: 0,
            delta: ContentDelta::TextDelta { text },
        });
    }

    /// At the end: the held-back text is a tool call (when no native call
    /// arrived and it parses as a call to an offered tool), else text.
    fn settle_withheld(&mut self, events: &mut Vec<StreamEvent>) {
        if self.withheld.is_empty() {
            return;
        }
        let native = self.tool_calls.iter().any(|c| !c.is_empty());
        if !native {
            if let Some((name, input)) = super::tool_call_recovery::tool_call_from_content(
                &self.withheld,
                &self.offered_tools,
            ) {
                tracing::debug!("Recovered a tool call to '{name}' printed as text");
                self.withheld.clear();
                self.tool_calls = vec![StreamedToolCall {
                    id: "call_recovered_0".to_string(),
                    name,
                    arguments: input.to_string(),
                }];
                self.finish_reason = Some("tool_calls".to_string());
                return;
            }
        }
        let text = std::mem::take(&mut self.withheld);
        self.emit_text(text, events);
    }

    fn with_strict(mut self, strict: bool) -> Self {
        self.strict = strict;
        self.decoder = if strict {
            SseDecoder::strict()
        } else {
            SseDecoder::lossy()
        };
        self
    }

    /// Events for the complete SSE events in `bytes`, available immediately.
    fn on_bytes(&mut self, bytes: &[u8]) -> Vec<StreamEvent> {
        let mut events = Vec::new();
        if self.done || self.error.is_some() {
            return events;
        }
        let items = self.decoder.feed(bytes);
        self.on_items(items, &mut events);
        events
    }

    fn on_items(&mut self, items: Vec<SseItem>, events: &mut Vec<StreamEvent>) {
        for item in items {
            match item {
                SseItem::Comment => {}
                SseItem::InvalidUtf8 => {
                    self.error = Some(ProviderError::StreamError(
                        "protocol error: the stream is not valid UTF-8".to_string(),
                    ));
                }
                SseItem::Data(data) => self.on_data(&data, events),
            }
            if self.done || self.error.is_some() {
                return;
            }
        }
    }

    fn on_data(&mut self, data: &str, events: &mut Vec<StreamEvent>) {
        let data = data.trim();
        if data.is_empty() {
            return;
        }
        if data == "[DONE]" {
            tracing::trace!("OpenAI stream completed with [DONE] marker");
            self.done = true;
            return;
        }

        match serde_json::from_str::<OpenAIStreamChunk>(data) {
            Ok(chunk) => self.on_chunk(chunk, events),
            // Servers that omit the blank line between events send several
            // `data:` lines that the SSE rules join into one: each line is
            // its own chunk.
            Err(_) if data.contains('\n') => {
                for line in data.lines() {
                    let line = line.trim();
                    self.on_data(line.strip_prefix("data:").unwrap_or(line), events);
                    if self.done || self.error.is_some() {
                        return;
                    }
                }
            }
            Err(e) => {
                // An error event mid-stream (`{"error": {...}}`).
                if let Some(message) = serde_json::from_str::<serde_json::Value>(data)
                    .ok()
                    .filter(|v| v.get("error").is_some())
                    .and_then(|_| error_message_from_body(data))
                {
                    self.error = Some(ProviderError::StreamError(format!(
                        "the server reported an error mid-reply: {}",
                        sanitize_server_message(&message, None)
                    )));
                } else if self.strict {
                    self.error = Some(ProviderError::StreamError(format!(
                        "protocol error: invalid stream event ({e})"
                    )));
                } else {
                    tracing::warn!(
                        "Failed to parse OpenAI stream chunk: {} ({} bytes)",
                        e,
                        data.len()
                    );
                }
            }
        }
    }

    fn on_chunk(&mut self, chunk: OpenAIStreamChunk, events: &mut Vec<StreamEvent>) {
        // The first chunk carries the id and model for MessageStart.
        if !self.message_started {
            self.message_started = true;
            events.push(StreamEvent::MessageStart {
                message: StreamMessage {
                    id: chunk.id.clone(),
                    model: chunk
                        .model
                        .clone()
                        .unwrap_or_else(|| self.request_model.clone()),
                    role: Role::Assistant,
                    usage: TokenUsage {
                        input_tokens: 0,
                        output_tokens: 0,
                    },
                },
            });
        }
        if chunk.usage.is_some() {
            self.usage = chunk.usage;
        }
        if let Some(timings) = chunk.timings.as_ref().and_then(compat::timings_from_value) {
            self.timings = Some(timings);
        }

        let Some(choice) = chunk.choices.first() else {
            return;
        };
        if let Some(reason) = choice.finish_reason.as_ref().filter(|r| !r.is_empty()) {
            self.finish_reason = Some(reason.clone());
        }
        let Some(delta) = &choice.delta else {
            return;
        };

        // Reasoning is routed apart from the answer: it is never shown as
        // the reply nor sent back as history.
        if let Some(reasoning) = delta.reasoning_content.as_ref().filter(|r| !r.is_empty()) {
            events.push(StreamEvent::ContentBlockDelta {
                index: 0,
                delta: ContentDelta::ThinkingDelta {
                    thinking: reasoning.clone(),
                },
            });
        }

        if let Some(content) = delta.content.as_ref().filter(|c| !c.is_empty()) {
            // Only the start of a reply can be a printed call: hold it back
            // while it may be one, stream everything else at once.
            if !self.offered_tools.is_empty() && !self.text_block_started {
                self.withheld.push_str(content);
                if super::tool_call_recovery::maybe_tool_call_json(&self.withheld) {
                    self.on_tool_fragments(delta);
                    return;
                }
                let text = std::mem::take(&mut self.withheld);
                self.emit_text(text, events);
            } else {
                self.emit_text(content.clone(), events);
            }
        }

        self.on_tool_fragments(delta);
    }

    fn on_tool_fragments(&mut self, delta: &OpenAIMessageDelta) {
        for fragment in &delta.tool_calls {
            let idx = fragment.index;
            if !tool_call_index_in_bounds(idx) {
                tracing::warn!("Ignoring tool call delta with out-of-range index {}", idx);
                continue;
            }
            if idx >= self.tool_calls.len() {
                self.tool_calls.resize_with(idx + 1, Default::default);
            }
            let call = &mut self.tool_calls[idx];
            if let Some(id) = fragment.id.as_ref().filter(|id| !id.is_empty()) {
                call.id.clone_from(id);
            }
            if let Some(function) = &fragment.function {
                if let Some(name) = function.name.as_ref().filter(|n| !n.is_empty()) {
                    call.name.clone_from(name);
                }
                if let Some(arguments) = &function.arguments {
                    call.arguments.push_str(arguments);
                }
            }
        }
    }

    /// Closing events once the byte stream has ended or `[DONE]` was read,
    /// or the error that makes the reply unusable.
    fn finish_checked(mut self) -> Vec<Result<StreamEvent>> {
        let mut events = Vec::new();

        // A last event the server did not terminate.
        if !self.done && self.error.is_none() {
            let items = self.decoder.finish();
            self.on_items(items, &mut events);
        }
        let mut out = ok_events(events);
        if let Some(error) = self.error.take() {
            out.extend(self.failed(error));
            return out;
        }
        if self.strict {
            // Receiving some content is not success: the server must say the
            // reply is over.
            if !self.done && self.finish_reason.is_none() {
                out.extend(
                    self.failed(ProviderError::IncompleteResponse {
                        reason: "the stream ended before the server signalled the end of the \
                             reply (no [DONE] and no finish reason)"
                            .to_string(),
                        partial_text: String::new(),
                    }),
                );
                return out;
            }
            if let Err(error) = self.check_tool_calls() {
                out.extend(self.failed(error));
                return out;
            }
        }
        out.extend(ok_events(self.closing_events()));
        out
    }

    /// The events of a reply that fails with `error`: the text held back as
    /// a possible printed call first, as plain text (a failed reply is never
    /// a call, and the agent keeps its text as the partial reply), then the
    /// error.
    fn failed(&mut self, error: ProviderError) -> Vec<Result<StreamEvent>> {
        let mut events = Vec::new();
        let text = std::mem::take(&mut self.withheld);
        self.emit_text(text, &mut events);
        let mut out = ok_events(events);
        out.push(Err(error));
        out
    }

    /// Strict mode: every assembled call has a name and a unique id. A call
    /// without an id gets `call_<index>`; one without a name was cut short.
    fn check_tool_calls(&mut self) -> Result<()> {
        let mut seen = std::collections::HashSet::new();
        for (i, call) in self.tool_calls.iter_mut().enumerate() {
            if call.is_empty() {
                continue;
            }
            if call.name.is_empty() {
                return Err(ProviderError::IncompleteResponse {
                    reason: format!("tool call {i} arrived without a name"),
                    partial_text: String::new(),
                });
            }
            if call.id.is_empty() {
                call.id = format!("call_{i}");
            }
            if !seen.insert(call.id.clone()) {
                return Err(ProviderError::StreamError(format!(
                    "protocol error: duplicate tool call id '{}'",
                    call.id
                )));
            }
        }
        Ok(())
    }

    fn closing_events(mut self) -> Vec<StreamEvent> {
        let mut events = Vec::new();

        // MessageStart must be the first event even if no chunk parsed.
        if !self.message_started {
            events.push(StreamEvent::MessageStart {
                message: StreamMessage {
                    id: "unknown".to_string(),
                    model: self.request_model.clone(),
                    role: Role::Assistant,
                    usage: TokenUsage {
                        input_tokens: 0,
                        output_tokens: 0,
                    },
                },
            });
        }

        self.settle_withheld(&mut events);

        // Close the text block before emitting any tool call blocks.
        if self.text_block_started {
            events.push(StreamEvent::ContentBlockStop { index: 0 });
        }

        if !self.tool_calls.is_empty() {
            tracing::debug!(
                "OpenAI stream: flushing {} tool call(s) accumulated from deltas",
                self.tool_calls.len()
            );
            // Block indices start at 1 when a text block was opened at index 0.
            let base_index = usize::from(self.text_block_started);
            for (i, call) in std::mem::take(&mut self.tool_calls).into_iter().enumerate() {
                if call.is_empty() {
                    continue;
                }
                // A call without a name cannot be run: skipped, and said so.
                // One without an id gets `call_<index>`, so it reaches the
                // agent and is validated like any other (review M-11); it
                // used to vanish with no result and no notice.
                if call.name.is_empty() {
                    tracing::warn!("Skipping streamed tool call {} without a name", i);
                    continue;
                }
                let mut call = call;
                if call.id.is_empty() {
                    call.id = format!("call_{i}");
                }
                let input = parse_tool_arguments(&call.name, &call.arguments);
                let block_index = base_index + i;
                events.push(StreamEvent::ContentBlockStart {
                    index: block_index,
                    content_block: ContentBlock::ToolUse {
                        id: call.id,
                        name: call.name,
                        input,
                    },
                });
                events.push(StreamEvent::ContentBlockStop { index: block_index });
            }
        }

        let stop_reason = self.finish_reason.as_deref().and_then(|r| match r {
            "tool_calls" | "function_call" => Some(StopReason::ToolUse),
            "length" => Some(StopReason::MaxTokens),
            "stop" => Some(StopReason::EndTurn),
            _ => None,
        });
        if stop_reason.is_some() {
            events.push(StreamEvent::MessageDelta {
                delta: MessageDelta {
                    stop_reason,
                    stop_sequence: None,
                },
                usage: usage_with_timings(self.usage.as_ref(), self.timings.as_ref()),
                perf_metrics: self.timings.take().map(|t| t.perf),
            });
        }
        events.push(StreamEvent::MessageStop);
        events
    }

    /// The closing events, errors dropped (tests of the lenient mode).
    #[cfg(test)]
    fn finish(self) -> Vec<StreamEvent> {
        self.finish_checked()
            .into_iter()
            .filter_map(|e| e.ok())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_openai_provider_creation() {
        let provider = OpenAIProvider::new("test-key".to_string());
        assert_eq!(provider.name(), "openai");
        assert_eq!(provider.base_url, DEFAULT_OPENAI_API_URL);
    }

    #[test]
    fn test_local_provider_creation() {
        let provider =
            OpenAIProvider::local("http://localhost:1234/v1/chat/completions".to_string());
        assert_eq!(provider.api_key, "not-needed");
    }

    /// Regression: `AzureOpenAIProvider` wraps `OpenAIProvider`, whose
    /// `headers()` unconditionally sent `Authorization: Bearer <key>`.
    /// Azure OpenAI's REST API requires the plain `api-key: <key>` header
    /// for key-based auth - `Bearer` is only valid there for Entra ID/AAD
    /// tokens - so every real Azure OpenAI request failed 401 Unauthorized
    /// regardless of how valid the configured key was.
    #[test]
    fn with_api_key_header_sends_api_key_not_bearer() {
        let provider = OpenAIProvider::with_base_url(
            "azure-secret".to_string(),
            "https://example.openai.azure.com/openai/deployments/x/chat/completions".to_string(),
        )
        .with_api_key_header();

        let headers = provider.headers().expect("headers build");
        assert_eq!(
            headers.get("api-key").and_then(|v| v.to_str().ok()),
            Some("azure-secret"),
            "Azure auth must use a plain api-key header"
        );
        assert!(
            !headers.contains_key(reqwest::header::AUTHORIZATION),
            "must not also send Authorization: Bearer - Azure key-based auth doesn't accept it"
        );
    }

    /// The default (non-Azure) auth style must be unaffected.
    #[test]
    fn default_auth_style_still_sends_bearer() {
        let provider = OpenAIProvider::new("plain-openai-key".to_string());
        let headers = provider.headers().expect("headers build");
        assert_eq!(
            headers
                .get(reqwest::header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok()),
            Some("Bearer plain-openai-key")
        );
        assert!(!headers.contains_key("api-key"));
    }

    #[test]
    fn test_supported_models() {
        let provider = OpenAIProvider::new("test-key".to_string());
        let models = provider.supported_models();
        assert!(models.contains(&"gpt-4".to_string()));
        assert!(models.contains(&"gpt-3.5-turbo".to_string()));
    }

    #[test]
    fn test_context_window() {
        let provider = OpenAIProvider::new("test-key".to_string());
        assert_eq!(provider.context_window("gpt-4"), Some(8_192));
        assert_eq!(
            provider.context_window("gpt-4-turbo-preview"),
            Some(128_000)
        );
        // Unknown models (e.g. Ollama-hosted) get a conservative 8 K default
        // instead of None so service.rs does not hard-cap context at 4 096.
        assert_eq!(provider.context_window("unknown"), Some(8_192));
        assert_eq!(provider.context_window("llama3.2"), Some(8_192));
    }

    #[test]
    fn vision_is_documented_only_on_openais_own_api() {
        let own = OpenAIProvider::new("test-key".to_string());
        assert_eq!(own.vision("gpt-4o"), Cap::Declared(true));
        assert_eq!(own.vision("gpt-4"), Cap::Unknown);
        let no = ImageSettings {
            vision: Some(false),
            image_tokens: Some(256),
        };
        let own = own.with_images(no);
        assert_eq!(own.vision("gpt-4o"), Cap::Declared(false));
        assert_eq!(own.image_tokens("gpt-4o"), Some(256));

        // Elsewhere a name proves nothing, whatever it contains.
        let url = "http://localhost:11434/v1/chat/completions".to_string();
        for model in ["gpt-4o", "llava:13b", "supervision-coder"] {
            assert_eq!(
                OpenAIProvider::local(url.clone()).vision(model),
                Cap::Unknown
            );
        }
    }

    #[test]
    fn test_llm_request_new_fields() {
        use crate::llm::provider::types::{LLMRequest, Message};
        let req = LLMRequest::new("llama3.2", vec![Message::user("hi")])
            .with_top_p(0.9)
            .with_seed(42)
            .with_stop(vec!["</s>".to_string()])
            .with_frequency_penalty(0.5)
            .with_presence_penalty(0.3)
            .with_response_format(serde_json::json!({"type": "json_object"}));

        assert_eq!(req.top_p, Some(0.9));
        assert_eq!(req.seed, Some(42));
        assert_eq!(req.stop, Some(vec!["</s>".to_string()]));
        assert_eq!(req.frequency_penalty, Some(0.5));
        assert_eq!(req.presence_penalty, Some(0.3));
        assert!(req.response_format.is_some());
    }

    #[test]
    fn test_new_fields_forwarded_to_openai_request() {
        use crate::llm::provider::types::{LLMRequest, Message};
        let provider = OpenAIProvider::new("test-key".to_string());
        let req = LLMRequest::new("gpt-4", vec![Message::user("hi")])
            .with_top_p(0.8)
            .with_seed(99)
            .with_stop(vec!["STOP".to_string()])
            .with_frequency_penalty(0.2)
            .with_presence_penalty(0.1)
            .with_response_format(serde_json::json!({"type": "json_object"}));

        let openai_req = provider.to_openai_request(req).unwrap();
        assert_eq!(openai_req.top_p, Some(0.8));
        assert_eq!(openai_req.seed, Some(99));
        assert_eq!(openai_req.stop, Some(vec!["STOP".to_string()]));
        assert_eq!(openai_req.frequency_penalty, Some(0.2));
        assert_eq!(openai_req.presence_penalty, Some(0.1));
        assert!(openai_req.response_format.is_some());
    }

    /// Notes about the files a tool used ride in the tool-result message as a
    /// text block; they must reach the model as a user message after the
    /// `tool` messages, not be dropped.
    #[test]
    fn test_text_sent_with_tool_results_follows_them() {
        use crate::llm::provider::types::{ContentBlock, LLMRequest, Message, Role};
        let provider = OpenAIProvider::new("test-key".to_string());
        let req = LLMRequest::new(
            "gpt-4",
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

        let openai_req = provider.to_openai_request(req).unwrap();
        let n = openai_req.messages.len();
        assert!(n >= 2);
        assert_eq!(openai_req.messages[n - 2].role, "tool");
        assert_eq!(openai_req.messages[n - 1].role, "user");
        assert!(openai_req.messages[n - 1]
            .content
            .as_ref()
            .is_some_and(|content| content.text().contains("note")));
    }

    #[test]
    fn test_calculate_cost() {
        let provider = OpenAIProvider::new("test-key".to_string());
        // 1000 input + 1000 output tokens on gpt-3.5-turbo
        // Cost: (1000/1M * 0.5) + (1000/1M * 1.5) = 0.0005 + 0.0015 = 0.002
        let cost = provider.calculate_cost("gpt-3.5-turbo", 1000, 1000);
        assert!((cost - 0.002).abs() < 0.0001);
    }

    #[test]
    fn test_calculate_cost_current_models_are_not_free() {
        let provider = OpenAIProvider::new("test-key".to_string());
        // gpt-4o: $2.50 input + $10.00 output per 1M tokens
        let cost = provider.calculate_cost("gpt-4o", 1_000_000, 1_000_000);
        assert!((cost - 12.5).abs() < 1e-9);
        for model in ["gpt-4o-mini", "gpt-4.1", "gpt-5", "o3"] {
            assert!(provider.calculate_cost(model, 1000, 1000) > 0.0, "{model}");
        }
    }

    #[test]
    fn test_calculate_cost_unknown_model_returns_zero() {
        let provider = OpenAIProvider::new("test-key".to_string());
        assert_eq!(
            provider.calculate_cost("gpt-5-nonexistent", 1000, 1000),
            0.0
        );
    }

    #[test]
    fn test_tool_call_index_in_bounds() {
        assert!(tool_call_index_in_bounds(0));
        assert!(tool_call_index_in_bounds(MAX_TOOL_CALL_INDEX));
        assert!(!tool_call_index_in_bounds(MAX_TOOL_CALL_INDEX + 1));
        assert!(!tool_call_index_in_bounds(500_000_000));
    }
}

#[cfg(test)]
mod streaming_tests {
    use super::*;
    use crate::llm::provider::test_support::held_response_server;
    use futures::StreamExt as _;
    use serde_json::json;
    use std::time::Duration;

    fn sse(value: serde_json::Value) -> String {
        format!("data: {value}\n\n")
    }

    fn text_chunk(text: &str, finish_reason: Option<&str>) -> serde_json::Value {
        json!({
            "id": "c1",
            "model": "m",
            "choices": [{ "index": 0, "delta": { "content": text }, "finish_reason": finish_reason }]
        })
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

    #[test]
    fn text_is_forwarded_once_its_line_is_complete() {
        let mut state = OpenAIStreamState::new("m".to_string());
        let line = sse(text_chunk("Café", None));
        // Split the bytes inside the two-byte "é".
        let split = line.find('é').expect("accent present") + 1;

        assert!(state.on_bytes(&line.as_bytes()[..split]).is_empty());
        let events = state.on_bytes(&line.as_bytes()[split..]);
        assert!(matches!(events[0], StreamEvent::MessageStart { .. }));
        assert_eq!(texts(&events), ["Café"]);

        let next = state.on_bytes(sse(text_chunk(" au lait", None)).as_bytes());
        assert!(
            !next
                .iter()
                .any(|e| matches!(e, StreamEvent::MessageStart { .. })),
            "MessageStart is sent once"
        );
        assert_eq!(texts(&next), [" au lait"]);
    }

    #[test]
    fn fragmented_tool_call_is_assembled_when_done() {
        let mut state = OpenAIStreamState::new("m".to_string());
        let body = [
            sse(json!({"id": "c1", "choices": [{"index": 0, "delta": {"tool_calls": [
                {"index": 0, "id": "call_1", "type": "function", "function": {"name": "read_file"}}
            ]}, "finish_reason": null}]})),
            sse(json!({"id": "c1", "choices": [{"index": 0, "delta": {"tool_calls": [
                {"index": 0, "function": {"arguments": "{\"path\":"}}
            ]}, "finish_reason": null}]})),
            sse(json!({"id": "c1", "choices": [{"index": 0, "delta": {"tool_calls": [
                {"index": 0, "function": {"arguments": "\"a.rs\"}"}}
            ]}, "finish_reason": null}]})),
            sse(json!({"id": "c1", "choices": [{"index": 0, "delta": {}, "finish_reason": "tool_calls"}],
                       "usage": {"prompt_tokens": 7, "completion_tokens": 5}})),
            "data: [DONE]\n\n".to_string(),
        ]
        .concat();

        let mut events = state.on_bytes(body.as_bytes());
        assert!(state.done, "[DONE] read");
        assert!(
            state.on_bytes(b"data: ignored\n\n").is_empty(),
            "nothing after [DONE]"
        );
        events.extend(state.finish());

        let (name, input) = events
            .iter()
            .find_map(|e| match e {
                StreamEvent::ContentBlockStart {
                    content_block: ContentBlock::ToolUse { name, input, .. },
                    ..
                } => Some((name.clone(), input.clone())),
                _ => None,
            })
            .expect("tool call assembled");
        assert_eq!(name, "read_file");
        assert_eq!(input["path"], "a.rs");
        let (stop, usage) = events
            .iter()
            .find_map(|e| match e {
                StreamEvent::MessageDelta { delta, usage, .. } => {
                    Some((delta.stop_reason.clone(), *usage))
                }
                _ => None,
            })
            .expect("stop reason sent");
        assert_eq!(stop, Some(StopReason::ToolUse));
        assert_eq!((usage.input_tokens, usage.output_tokens), (7, 5));
        assert!(matches!(events.last(), Some(StreamEvent::MessageStop)));
    }

    #[test]
    fn last_line_without_newline_is_parsed_at_the_end() {
        let mut state = OpenAIStreamState::new("m".to_string());
        let line = format!("data: {}", text_chunk("Bye", Some("stop")));

        assert!(state.on_bytes(line.as_bytes()).is_empty());
        let events = state.finish();
        assert!(matches!(events[0], StreamEvent::MessageStart { .. }));
        assert_eq!(texts(&events), ["Bye"]);
        assert!(matches!(events.last(), Some(StreamEvent::MessageStop)));
    }

    #[test]
    fn empty_stream_still_starts_and_stops_the_message() {
        let events = OpenAIStreamState::new("m".to_string()).finish();
        assert!(
            matches!(&events[0], StreamEvent::MessageStart { message } if message.model == "m")
        );
        assert!(matches!(events.last(), Some(StreamEvent::MessageStop)));
    }

    /// Regression: `stream()` used to read the whole response body before
    /// yielding any event, so callers saw nothing until the model had finished.
    #[tokio::test]
    async fn text_arrives_before_the_response_is_complete() {
        let (release, held) = tokio::sync::oneshot::channel();
        let url = held_response_server(
            "text/event-stream",
            sse(text_chunk("Hello", None)),
            sse(text_chunk(" there.", Some("stop"))) + "data: [DONE]\n\n",
            held,
        )
        .await;
        let provider = OpenAIProvider::local(format!("{url}/v1/chat/completions"));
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
        assert!(matches!(rest.last(), Some(StreamEvent::MessageStop)));
    }

    // ── Printed tool calls (E-07) and calls without an id (M-11) ─────────

    fn offered() -> Vec<Tool> {
        vec![Tool {
            name: "read_file".to_string(),
            description: "Read a file".to_string(),
            input_schema: json!({"type": "object", "properties": {"path": {"type": "string"}}}),
        }]
    }

    fn tool_uses(events: &[StreamEvent]) -> Vec<(String, String, serde_json::Value)> {
        events
            .iter()
            .filter_map(|e| match e {
                StreamEvent::ContentBlockStart {
                    content_block: ContentBlock::ToolUse { id, name, input },
                    ..
                } => Some((id.clone(), name.clone(), input.clone())),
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

    fn run_stream(state: &mut OpenAIStreamState, parts: &[&str]) -> Vec<StreamEvent> {
        let mut events = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            let finish = (i + 1 == parts.len()).then_some("stop");
            events.extend(state.on_bytes(sse(text_chunk(part, finish)).as_bytes()));
        }
        events
    }

    /// A call printed as the whole reply, split over chunks, becomes a
    /// tool call; it is never shown as text.
    #[test]
    fn a_printed_call_is_recovered_from_the_stream() {
        let mut state = OpenAIStreamState::new("m".into()).with_recovery(offered());
        let mut events = run_stream(
            &mut state,
            &[
                r#"{"name": "read_file", "#,
                r#""arguments": {"path": "a.rs"}}"#,
            ],
        );
        assert!(
            texts(&events).is_empty(),
            "held back while it may be a call"
        );
        events.extend(state.finish());
        assert!(texts(&events).is_empty());
        assert_eq!(
            tool_uses(&events),
            [(
                "call_recovered_0".to_string(),
                "read_file".to_string(),
                json!({"path": "a.rs"})
            )]
        );
        assert_eq!(stop_reason(&events), Some(StopReason::ToolUse));
    }

    /// A reply cut while its start was held back as a possible call keeps
    /// that text, ahead of the error, so it reaches the partial reply.
    #[test]
    fn held_back_text_is_released_when_the_reply_fails() {
        let mut state = OpenAIStreamState::new("m".into())
            .with_strict(true)
            .with_recovery(offered());
        let first = state.on_bytes(sse(text_chunk("```rust\nfn main() {}", None)).as_bytes());
        assert!(texts(&first).is_empty(), "held back while it may be a call");
        let rest = state.finish_checked();
        let error_at = rest.iter().position(Result::is_err).expect("an error");
        let before: Vec<StreamEvent> = rest[..error_at]
            .iter()
            .filter_map(|e| e.as_ref().ok().cloned())
            .collect();
        assert_eq!(texts(&before).concat(), "```rust\nfn main() {}");
        assert!(matches!(
            rest[error_at],
            Err(ProviderError::IncompleteResponse { .. })
        ));
    }

    /// Prose streams at once; only a reply that starts like a call waits.
    #[test]
    fn prose_is_not_held_back() {
        let mut state = OpenAIStreamState::new("m".into()).with_recovery(offered());
        let first = state.on_bytes(sse(text_chunk("Here is ", None)).as_bytes());
        assert_eq!(texts(&first), ["Here is "]);
        let rest = state.finish();
        assert!(tool_uses(&rest).is_empty());
    }

    /// JSON that is not a call to an offered tool stays text, in full.
    #[test]
    fn json_that_is_not_an_offered_call_stays_text() {
        let mut state = OpenAIStreamState::new("m".into()).with_recovery(offered());
        let mut events = run_stream(
            &mut state,
            &[r#"{"name": "rm_rf", "#, r#""arguments": {}}"#],
        );
        events.extend(state.finish());
        assert!(tool_uses(&events).is_empty());
        assert_eq!(
            texts(&events).concat(),
            r#"{"name": "rm_rf", "arguments": {}}"#
        );
        assert_eq!(stop_reason(&events), Some(StopReason::EndTurn));
    }

    /// Without offered tools (api.openai.com, Azure) nothing is held back.
    #[test]
    fn recovery_is_off_without_offered_tools() {
        let mut state = OpenAIStreamState::new("m".into());
        let first = state.on_bytes(
            sse(text_chunk(
                r#"{"name": "read_file", "arguments": {}}"#,
                None,
            ))
            .as_bytes(),
        );
        assert_eq!(texts(&first).len(), 1);
        assert!(tool_uses(&state.finish()).is_empty());
    }

    /// A native call wins: the printed text is not handled a second time.
    #[test]
    fn a_native_call_is_never_doubled_by_recovery() {
        let mut state = OpenAIStreamState::new("m".into()).with_recovery(offered());
        let printed = r#"{"name": "read_file", "arguments": {"path": "b.rs"}}"#;
        let mut events = state.on_bytes(sse(text_chunk(printed, None)).as_bytes());
        events.extend(
            state.on_bytes(
                sse(
                    json!({"id": "c1", "choices": [{"index": 0, "delta": {"tool_calls": [
                {"index": 0, "id": "call_9", "type": "function",
                 "function": {"name": "read_file", "arguments": "{\"path\":\"a.rs\"}"}}
            ]}, "finish_reason": "tool_calls"}]}),
                )
                .as_bytes(),
            ),
        );
        events.extend(state.finish());
        let calls = tool_uses(&events);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, "call_9");
        assert_eq!(texts(&events).concat(), printed);
    }

    /// M-11: a streamed call with a name and no id is kept (it used to be
    /// dropped silently); one without a name is still skipped.
    #[test]
    fn a_streamed_call_without_an_id_is_kept() {
        let mut state = OpenAIStreamState::new("m".into());
        let mut events = state.on_bytes(
            sse(
                json!({"id": "c1", "choices": [{"index": 0, "delta": {"tool_calls": [
                {"index": 0, "type": "function",
                 "function": {"name": "read_file", "arguments": "{\"path\":\"a.rs\"}"}},
                {"index": 1, "type": "function", "function": {"arguments": "{}"}}
            ]}, "finish_reason": "tool_calls"}]}),
            )
            .as_bytes(),
        );
        events.extend(state.finish());
        let calls = tool_uses(&events);
        assert_eq!(calls.len(), 1);
        assert_eq!(
            (calls[0].0.as_str(), calls[0].1.as_str()),
            ("call_0", "read_file")
        );
    }

    fn reply(content: &str) -> OpenAIResponse {
        serde_json::from_value(json!({
            "id": "r1",
            "model": "m",
            "choices": [{"index": 0, "finish_reason": "stop",
                         "message": {"role": "assistant", "content": content}}]
        }))
        .unwrap()
    }

    /// Non-streaming: recovered on an OpenAI-compatible server, never on
    /// api.openai.com.
    #[test]
    fn a_printed_call_is_recovered_from_a_complete_reply() {
        let printed =
            "```json\n{\"name\": \"read_file\", \"arguments\": {\"path\": \"a.rs\"}}\n```";
        let local = OpenAIProvider::local("http://localhost:1234/v1/chat/completions".into());
        let response = local
            .from_openai_response(reply(printed), &offered())
            .unwrap();
        assert_eq!(response.stop_reason, Some(StopReason::ToolUse));
        assert!(matches!(
            response.content.as_slice(),
            [ContentBlock::ToolUse { name, .. }] if name == "read_file"
        ));

        let cloud = OpenAIProvider::new(format!("{}-{}", "test", "key"));
        let response = cloud
            .from_openai_response(reply(printed), &offered())
            .unwrap();
        assert!(matches!(
            response.content.as_slice(),
            [ContentBlock::Text { .. }]
        ));
    }

    /// ADR-012: the last chunk's `timings` become the reply's perf metrics;
    /// without `usage`, its token counts fill in.
    #[test]
    fn stream_timings_become_perf_metrics() {
        let mut state = OpenAIStreamState::new("m".into());
        let mut events = state.on_bytes(sse(text_chunk("Hi", None)).as_bytes());
        events.extend(state.on_bytes(
            sse(json!({"id": "c1", "choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}],
                       "timings": {"prompt_n": 10, "prompt_ms": 20.0,
                                   "predicted_n": 8, "predicted_ms": 200.0}}))
            .as_bytes(),
        ));
        events.extend(state.on_bytes(b"data: [DONE]\n\n"));
        events.extend(state.finish());
        let (usage, perf) = events
            .iter()
            .find_map(|e| match e {
                StreamEvent::MessageDelta {
                    usage,
                    perf_metrics,
                    ..
                } => Some((*usage, perf_metrics.clone())),
                _ => None,
            })
            .expect("a message delta");
        assert_eq!((usage.input_tokens, usage.output_tokens), (10, 8));
        let perf = perf.expect("perf metrics from timings");
        assert_eq!(perf.eval_duration_ms, Some(200));
        assert_eq!(perf.tokens_per_second(8), Some(40.0));
    }

    /// No `timings`: no perf metrics, as before.
    #[test]
    fn a_reply_without_timings_has_no_perf_metrics() {
        let mut state = OpenAIStreamState::new("m".into());
        let mut events = state.on_bytes(sse(text_chunk("Hi", Some("stop"))).as_bytes());
        events.extend(state.finish());
        assert!(events.iter().all(|e| !matches!(
            e,
            StreamEvent::MessageDelta {
                perf_metrics: Some(_),
                ..
            }
        )));
    }
}
