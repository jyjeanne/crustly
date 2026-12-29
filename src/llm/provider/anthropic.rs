//! Anthropic (Claude) Provider Implementation
//!
//! Implements the Provider trait for Anthropic's Claude models.
//!
//! ## Supported Models
//! See `supported_models`; any other `claude-*` ID is accepted too.
//!
//! ## Thinking
//! Current models think by default and return `thinking` blocks that carry a
//! signature tied to everything sent before them. Compaction rewrites that
//! history, so the blocks are never sent back: the API accepts a history with
//! all of them left out, but rejects one whose signatures no longer match.

use super::capability::Cap;
use super::error::{ProviderError, Result};
use super::r#trait::{Provider, ProviderStream};
use super::types::*;
use super::vision::ImageSettings;
use async_trait::async_trait;
use futures::stream::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;

const ANTHROPIC_API_URL: &str = "https://api.anthropic.com/v1/messages";
const ANTHROPIC_VERSION: &str = "2023-06-01";
const DEFAULT_MODEL: &str = "claude-sonnet-5-6";
/// For a stream, the deadline of its headers and the longest silence between
/// chunks (`deadline`, E-05).
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(120);
/// Total deadline of a non-streaming request, thinking included.
const COMPLETE_TIMEOUT: Duration = Duration::from_secs(300);
const DEFAULT_MAX_TOKENS: u32 = 4096;
/// Added to `max_tokens` for models that think by default: thinking counts
/// toward that limit, and could otherwise use it up before any answer.
const THINKING_HEADROOM: u32 = 16_000;
const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10); // Connection timeout
const DEFAULT_POOL_IDLE_TIMEOUT: Duration = Duration::from_secs(90); // Keep connections alive

/// Anthropic provider for Claude models
#[derive(Clone)]
pub struct AnthropicProvider {
    api_key: String,
    client: Client,
    images: ImageSettings,
}

impl AnthropicProvider {
    /// Create a new Anthropic provider
    pub fn new(api_key: String) -> Self {
        let client = crate::utils::http::build(|builder| {
            builder
                .connect_timeout(DEFAULT_CONNECT_TIMEOUT) // Connection establishment timeout
                .pool_idle_timeout(DEFAULT_POOL_IDLE_TIMEOUT) // Keep connections in pool
                .pool_max_idle_per_host(2) // Max idle connections per host
        })
        .expect("Failed to create HTTP client");

        Self {
            api_key,
            client,
            images: ImageSettings::default(),
        }
    }

    /// The user's `vision` and `image_tokens` keys.
    pub fn with_images(mut self, images: ImageSettings) -> Self {
        self.images = images;
        self
    }

    /// Build request headers.
    ///
    /// The API key is user/config-supplied (env var, keyring, file) and
    /// commonly picks up a trailing newline or other whitespace (e.g.
    /// `export KEY=$(cat key.txt)` without `-n`); `HeaderValue::parse`
    /// rejects any byte outside the printable-ASCII header range, so an
    /// `.expect()` here used to crash the whole process on the very first
    /// request. Trim first (covers the common case) and return a proper
    /// error for anything still invalid instead of panicking.
    fn headers(&self) -> Result<reqwest::header::HeaderMap> {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(
            "x-api-key",
            self.api_key
                .trim()
                .parse()
                .map_err(|_| ProviderError::InvalidApiKey)?,
        );
        headers.insert(
            "anthropic-version",
            ANTHROPIC_VERSION
                .parse()
                .expect("static version string is always a valid header value"),
        );
        headers.insert(
            reqwest::header::CONTENT_TYPE,
            "application/json"
                .parse()
                .expect("static content-type string is always a valid header value"),
        );
        Ok(headers)
    }

    /// Convert our generic request to Anthropic-specific format
    fn to_anthropic_request(&self, request: LLMRequest) -> Result<AnthropicRequest> {
        // Blocks go out as they are: anything but inline data would reach the
        // API as a block it does not know.
        let unusable = |b: &ContentBlock| matches!(b, ContentBlock::Image { source } if !matches!(source, ImageSource::Base64 { .. }));
        if request
            .messages
            .iter()
            .flat_map(|m| &m.content)
            .any(unusable)
        {
            return Err(super::types::unresolved_image());
        }
        let legacy = is_legacy_model(&request.model);
        let max_tokens = request.max_tokens.unwrap_or(DEFAULT_MAX_TOKENS);
        Ok(AnthropicRequest {
            messages: without_thinking(request.messages),
            system: request.system,
            max_tokens: if legacy {
                max_tokens
            } else {
                max_tokens.saturating_add(THINKING_HEADROOM)
            },
            temperature: request.temperature.filter(|_| legacy),
            tools: request.tools,
            stream: Some(request.stream),
            metadata: request.metadata,
            thinking: request.thinking.map(|config| {
                if legacy {
                    AnthropicThinking::Enabled {
                        budget_tokens: config.budget_tokens,
                    }
                } else {
                    AnthropicThinking::Adaptive
                }
            }),
            model: request.model,
        })
    }

    /// Convert Anthropic response to our generic format
    #[allow(clippy::wrong_self_convention)]
    fn from_anthropic_response(&self, response: AnthropicResponse) -> LLMResponse {
        let cache_metrics = if response.usage.cache_read_input_tokens > 0
            || response.usage.cache_creation_input_tokens > 0
        {
            Some(super::types::CacheMetrics {
                read_tokens: response.usage.cache_read_input_tokens,
                creation_tokens: response.usage.cache_creation_input_tokens,
            })
        } else {
            None
        };

        LLMResponse {
            id: response.id,
            model: response.model,
            content: response
                .content
                .into_iter()
                .filter_map(known_block)
                .collect(),
            stop_reason: response.stop_reason,
            usage: TokenUsage {
                input_tokens: response.usage.input_tokens,
                output_tokens: response.usage.output_tokens,
            },
            cache_metrics,
            perf_metrics: None,
        }
    }

    /// Handle API error response
    async fn handle_error(&self, response: reqwest::Response) -> ProviderError {
        let status = response.status().as_u16();

        // Extract Retry-After header for rate limits
        let retry_after = response.headers().get("retry-after").and_then(|v| {
            v.to_str().ok().and_then(|s| {
                // Retry-After can be either seconds or HTTP date
                // Try parsing as seconds first
                s.parse::<u64>().ok()
            })
        });

        // Try to parse error body
        if let Ok(error_body) = response.json::<AnthropicError>().await {
            let message = if status == 429 {
                // Enhance rate limit error message
                if let Some(secs) = retry_after {
                    format!(
                        "{} (retry after {} seconds)",
                        error_body.error.message, secs
                    )
                } else {
                    format!(
                        "{} (rate limited, please retry later)",
                        error_body.error.message
                    )
                }
            } else {
                error_body.error.message
            };

            return if status == 429 {
                ProviderError::RateLimitExceeded(message)
            } else {
                ProviderError::ApiError {
                    status,
                    message,
                    error_type: Some(error_body.error.error_type),
                }
            };
        }

        // Fallback error
        if status == 429 {
            let message = if let Some(secs) = retry_after {
                format!("Rate limit exceeded (retry after {} seconds)", secs)
            } else {
                "Rate limit exceeded, please retry later".to_string()
            };
            ProviderError::RateLimitExceeded(message)
        } else {
            ProviderError::ApiError {
                status,
                message: "Unknown error".to_string(),
                error_type: None,
            }
        }
    }
}

#[async_trait]
impl Provider for AnthropicProvider {
    async fn complete(&self, request: LLMRequest) -> Result<LLMResponse> {
        use super::retry::{retry_with_backoff, RetryConfig};

        let model = request.model.clone();
        let message_count = request.messages.len();
        tracing::info!(
            "Anthropic API request: model={}, messages={}, max_tokens={}",
            model,
            message_count,
            request.max_tokens.unwrap_or(DEFAULT_MAX_TOKENS)
        );

        let anthropic_request = self.to_anthropic_request(request)?;
        let retry_config = RetryConfig::default();

        // Retry the entire API call with exponential backoff
        let result = retry_with_backoff(
            || async {
                tracing::debug!("Sending request to Anthropic API");
                let response = self
                    .client
                    .post(ANTHROPIC_API_URL)
                    .headers(self.headers()?)
                    .json(&anthropic_request)
                    .timeout(COMPLETE_TIMEOUT)
                    .send()
                    .await?;

                let status = response.status();
                tracing::debug!("Anthropic API response status: {}", status);

                if !status.is_success() {
                    return Err(self.handle_error(response).await);
                }

                let anthropic_response: AnthropicResponse = response.json().await?;
                let llm_response = self.from_anthropic_response(anthropic_response);

                tracing::info!(
                    "Anthropic API response: input_tokens={}, output_tokens={}, stop_reason={:?}",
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
            tracing::error!("Anthropic API request failed: {}", e);
        }

        result
    }

    async fn stream(&self, request: LLMRequest) -> Result<ProviderStream> {
        use super::retry::{retry_with_backoff, RetryConfig};

        let model = request.model.clone();
        let message_count = request.messages.len();
        tracing::info!(
            "Anthropic streaming request: model={}, messages={}",
            model,
            message_count
        );

        let mut anthropic_request = self.to_anthropic_request(request)?;
        anthropic_request.stream = Some(true);
        let retry_config = RetryConfig::default();

        // Retry the stream connection establishment
        let response = retry_with_backoff(
            || async {
                let response = super::deadline::send_streaming(
                    self.client
                        .post(ANTHROPIC_API_URL)
                        .headers(self.headers()?)
                        .json(&anthropic_request),
                    DEFAULT_TIMEOUT,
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

        Ok(Box::pin(parse_anthropic_sse_stream(
            super::deadline::idle_bytes(response, DEFAULT_TIMEOUT),
        )))
    }

    fn supports_streaming(&self) -> bool {
        true
    }

    fn supports_tools(&self) -> bool {
        true
    }

    fn vision(&self, model: &str) -> Cap {
        self.images
            .vision_or(super::vision::anthropic_vision(model))
    }

    fn image_tokens(&self, _model: &str) -> Option<u32> {
        self.images.image_tokens
    }

    fn endpoint(&self) -> String {
        ANTHROPIC_API_URL.to_string()
    }

    fn name(&self) -> &str {
        "anthropic"
    }

    fn default_model(&self) -> &str {
        DEFAULT_MODEL
    }

    fn supported_models(&self) -> Vec<String> {
        vec![
            DEFAULT_MODEL.to_string(),
            "claude-opus-5-6".to_string(),
            "claude-opus-5-5".to_string(),
            "claude-sonnet-5-5".to_string(),
            "claude-haiku-5-5".to_string(),
            "claude-opus-4-7".to_string(),
            "claude-sonnet-4-6".to_string(),
            "claude-haiku-4-5".to_string(),
        ]
    }

    fn context_window(&self, model: &str) -> Option<u32> {
        match model {
            // Every current Claude model has at least a 200k window. The
            // newer ones accept 1M, but the whole history is sent, and billed,
            // every round, so the budget stays at 200k for all of them.
            m if m.starts_with("claude-") => Some(200_000),
            _ => None,
        }
    }

    fn calculate_cost(&self, model: &str, input_tokens: u32, output_tokens: u32) -> f64 {
        if let Some(cost) = llm_prices::Provider::Anthropic
            .lookup(model)
            .and_then(|p| p.cost(input_tokens as u64, output_tokens as u64))
        {
            return cost;
        }
        // Costs per million tokens, for models `llm_prices` does not know.
        let (input_cost, output_cost) = match model {
            "claude-opus-5-6" => (4.0, 20.0),
            "claude-sonnet-5-6" => (2.0, 10.0),
            "claude-3-opus-20240229" => (15.0, 75.0),
            "claude-3-sonnet-20240229" => (3.0, 15.0),
            "claude-3-5-sonnet-20240620" => (3.0, 15.0),
            "claude-3-haiku-20240307" => (0.25, 1.25),
            // `ModelRouter::default_anthropic()` (router.rs) routes real
            // traffic to dated model IDs newer than the exact matches above
            // (e.g. `claude-sonnet-4-6`), which fell through to `_ => 0.0`
            // and silently recorded every session's cost as free. Every new
            // model release would otherwise need a matching update here, so
            // fall back to family-tier pricing by substring instead of
            // requiring an exact, ever-growing list. Tier pricing is
            // consistently ordered opus > sonnet > haiku across Anthropic's
            // lineup, so this is an approximation, not exact - logged so a
            // stale/wrong tier price is discoverable rather than silent.
            _ if model.contains("opus") => (15.0, 75.0),
            _ if model.contains("sonnet") => (3.0, 15.0),
            _ if model.contains("haiku") => (0.25, 1.25),
            _ => {
                tracing::warn!(
                    "Unknown Anthropic model '{}' for cost calculation - recording $0.00",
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

/// Models that take `temperature` and a thinking budget and do not think unless
/// asked: up to the 4.6 generation. Later ones reject both parameters. A model
/// this does not recognise is treated as current.
fn is_legacy_model(model: &str) -> bool {
    const LEGACY: &[&str] = &[
        "claude-2", "claude-3", "-4-0", "-4-1", "-4-5", "-4-6", "-4-2025",
    ];
    LEGACY.iter().any(|part| model.contains(part))
}

/// The history without thinking blocks (see the module docs), and without the
/// messages that held nothing else: the API rejects empty content.
fn without_thinking(messages: Vec<Message>) -> Vec<Message> {
    messages
        .into_iter()
        .filter_map(|mut message| {
            let before = message.content.len();
            message
                .content
                .retain(|block| !matches!(block, ContentBlock::Thinking { .. }));
            (message.content.len() == before || !message.content.is_empty()).then_some(message)
        })
        .collect()
}

/// A content block of a reply, or `None` for a kind Crustly does not use
/// (`redacted_thinking`, for example) and for thinking whose text is omitted.
fn known_block(block: serde_json::Value) -> Option<ContentBlock> {
    match serde_json::from_value(block) {
        Ok(ContentBlock::Thinking { thinking }) if thinking.is_empty() => None,
        Ok(block) => Some(block),
        Err(e) => {
            tracing::debug!("Skipping an unsupported content block: {}", e);
            None
        }
    }
}

/// Decode one SSE event, or `None` for a kind Crustly does not use: the API
/// adds event, block and delta types (`signature_delta`, for example) without
/// a new version, and one of them must not end the stream.
///
/// `input_tokens` carries the prompt size from `message_start` to
/// `message_delta`, whose usage may give only the output tokens.
fn decode_event(json: &str, input_tokens: &mut u64) -> Result<Option<StreamEvent>> {
    let mut event: serde_json::Value = serde_json::from_str(json)?;
    let kind = |value: &serde_json::Value| value["type"].as_str().unwrap_or_default().to_string();
    let known = match kind(&event).as_str() {
        "message_start" => {
            if let Some(tokens) = event["message"]["usage"]["input_tokens"].as_u64() {
                *input_tokens = tokens;
            }
            true
        }
        "message_delta" => {
            if event["usage"]["input_tokens"].as_u64().is_none() {
                event["usage"]["input_tokens"] = (*input_tokens).into();
            }
            true
        }
        "content_block_start" => matches!(
            kind(&event["content_block"]).as_str(),
            "text" | "tool_use" | "thinking"
        ),
        "content_block_delta" => matches!(
            kind(&event["delta"]).as_str(),
            "text_delta" | "input_json_delta" | "thinking_delta"
        ),
        "error" => {
            let message = event["error"]["message"]
                .as_str()
                .unwrap_or("unknown error")
                .to_string();
            return Ok(Some(StreamEvent::Error { error: message }));
        }
        "content_block_stop" | "message_stop" | "ping" => true,
        _ => false,
    };
    if !known {
        tracing::trace!("Skipping an unsupported stream event");
        return Ok(None);
    }
    Ok(Some(serde_json::from_value(event)?))
}

/// Turn a raw HTTP byte stream into a stream of parsed Anthropic SSE events.
///
/// A 1:1 `.map()` over network chunks used to sit here, which is wrong on
/// both sides: a single chunk can carry more than one `"data: {json}\n\n"`
/// event (only the first was ever returned, silently dropping the rest),
/// and a single event's JSON can be split across two chunks (a normal
/// TCP/HTTP occurrence), which failed to parse and aborted the whole
/// stream. `scan` carries a byte buffer across chunks so a line is only
/// decoded once a `\n` has actually arrived, and `flat_map` lets one chunk
/// yield any number of events (including zero, for a chunk that only
/// advanced the buffer). Factored out of `stream()` so it can be exercised
/// directly with a synthetic chunk sequence, without a mock HTTP server.
fn parse_anthropic_sse_stream(
    byte_stream: impl futures::Stream<Item = Result<bytes::Bytes>> + Send + 'static,
) -> impl futures::Stream<Item = Result<StreamEvent>> + Send + 'static {
    byte_stream
        .scan(
            (Vec::<u8>::new(), 0u64),
            |(buf, input_tokens), chunk_result| {
                let events: Vec<Result<StreamEvent>> = match chunk_result {
                    Err(e) => vec![Err(e)],
                    Ok(chunk) => {
                        buf.extend_from_slice(&chunk);
                        let mut events = Vec::new();

                        // Splitting on the raw `\n` byte is safe even for UTF-8
                        // text containing multi-byte characters: 0x0A never
                        // appears as a continuation byte, so this never cuts a
                        // character in half.
                        while let Some(pos) = buf.iter().position(|&b| b == b'\n') {
                            let line_bytes: Vec<u8> = buf.drain(..=pos).collect();
                            let decoded = String::from_utf8_lossy(&line_bytes);
                            let line = decoded.trim_end_matches(['\r', '\n']);

                            if let Some(json_str) = line.strip_prefix("data: ") {
                                if json_str == "[DONE]" {
                                    tracing::trace!("Stream completed with [DONE] marker");
                                    continue;
                                }
                                match decode_event(json_str, input_tokens) {
                                    Ok(event) => events.extend(event.map(Ok)),
                                    Err(e) => {
                                        tracing::warn!(
                                            "Failed to parse SSE event JSON: {} ({} bytes)",
                                            e,
                                            json_str.len()
                                        );
                                        events.push(Err(e));
                                    }
                                }
                            } else if !line.trim().is_empty()
                                && !line.starts_with("event:")
                                && !line.starts_with("id:")
                                && !line.starts_with("retry:")
                            {
                                tracing::debug!("Unexpected SSE line format: {}", line);
                            }
                        }

                        events
                    }
                };
                futures::future::ready(Some(events))
            },
        )
        .flat_map(futures::stream::iter)
}

// Anthropic-specific request format
#[derive(Debug, Serialize)]
struct AnthropicRequest {
    model: String,
    messages: Vec<Message>,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<String>,
    max_tokens: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<Tool>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    metadata: Option<std::collections::HashMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    thinking: Option<AnthropicThinking>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum AnthropicThinking {
    /// Legacy models: a fixed budget. Requires a temperature of 1.0.
    Enabled { budget_tokens: u32 },
    /// Current models: the model decides how much to think.
    Adaptive,
}

// Anthropic-specific response format
#[derive(Debug, Deserialize)]
struct AnthropicResponse {
    id: String,
    model: String,
    /// Decoded one by one, so that a new kind of block is skipped.
    content: Vec<serde_json::Value>,
    stop_reason: Option<StopReason>,
    usage: AnthropicTokenUsage,
}

/// Anthropic's extended usage object includes prompt-cache fields.
#[derive(Debug, Deserialize)]
struct AnthropicTokenUsage {
    input_tokens: u32,
    output_tokens: u32,
    #[serde(default)]
    cache_read_input_tokens: u32,
    #[serde(default)]
    cache_creation_input_tokens: u32,
}

// Anthropic error format
#[derive(Debug, Deserialize)]
struct AnthropicError {
    error: AnthropicErrorDetail,
}

#[derive(Debug, Deserialize)]
struct AnthropicErrorDetail {
    #[serde(rename = "type")]
    error_type: String,
    message: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_anthropic_provider_creation() {
        let provider = AnthropicProvider::new("test-key".to_string());
        assert_eq!(provider.name(), "anthropic");
        assert_eq!(provider.default_model(), "claude-sonnet-5-6");
    }

    #[test]
    fn test_supported_models() {
        let provider = AnthropicProvider::new("test-key".to_string());
        let models = provider.supported_models();
        assert!(models.contains(&provider.default_model().to_string()));
        assert!(models.contains(&"claude-opus-5-6".to_string()));
    }

    #[test]
    fn test_context_window() {
        let provider = AnthropicProvider::new("test-key".to_string());
        assert_eq!(
            provider.context_window(provider.default_model()),
            Some(200_000)
        );
        // Claude models not listed by name still get their real window.
        assert_eq!(provider.context_window("claude-sonnet-4-5"), Some(200_000));
        assert_eq!(provider.context_window("unknown-model"), None);
    }

    #[test]
    fn test_cost_calculation() {
        let provider = AnthropicProvider::new("test-key".to_string());

        let cost = provider.calculate_cost(provider.default_model(), 1_000_000, 1_000_000);
        assert_eq!(cost, 12.0); // $2 input + $10 output

        // Test Opus pricing (most expensive)
        let cost = provider.calculate_cost("claude-3-opus-20240229", 1_000_000, 1_000_000);
        assert_eq!(cost, 90.0); // $15 input + $75 output

        // Test Haiku pricing (least expensive)
        let cost = provider.calculate_cost("claude-3-haiku-20240307", 1_000_000, 1_000_000);
        assert_eq!(cost, 1.5); // $0.25 input + $1.25 output
    }

    #[test]
    fn test_cost_calculation_falls_back_to_family_tier_for_unlisted_model_ids() {
        let provider = AnthropicProvider::new("test-key".to_string());

        // Newer dated model IDs (e.g. what `ModelRouter::default_anthropic`
        // routes to) aren't in the exact-match table, but should still be
        // priced via the opus/sonnet/haiku substring fallback instead of
        // silently returning $0.00.
        assert_eq!(
            provider.calculate_cost("claude-opus-4-7", 1_000_000, 1_000_000),
            30.0
        );
        assert_eq!(
            provider.calculate_cost("claude-sonnet-4-6", 1_000_000, 1_000_000),
            18.0
        );
        assert_eq!(
            provider.calculate_cost("claude-haiku-4-5-20251001", 1_000_000, 1_000_000),
            6.0
        );
    }

    #[test]
    fn test_cost_calculation_unknown_model_family_returns_zero() {
        let provider = AnthropicProvider::new("test-key".to_string());
        assert_eq!(
            provider.calculate_cost("totally-unknown-model", 1000, 1000),
            0.0
        );
    }

    fn wire_request(request: LLMRequest) -> serde_json::Value {
        let provider = AnthropicProvider::new("test-key".to_string());
        serde_json::to_value(provider.to_anthropic_request(request).unwrap()).unwrap()
    }

    #[test]
    fn current_models_get_no_parameter_they_reject() {
        for model in ["claude-sonnet-5-6", "claude-opus-4-7", "claude-haiku-5-5"] {
            let plain = LLMRequest::new(model, vec![Message::user("hi")])
                .with_max_tokens(1000)
                .with_temperature(0.0);
            let body = wire_request(plain.clone());
            assert!(body.get("temperature").is_none(), "{model}: {body}");
            assert!(body.get("thinking").is_none(), "{model}: {body}");
            assert_eq!(body["max_tokens"], 17_000, "{model}: room to think");

            let body = wire_request(plain.with_thinking(8192));
            assert_eq!(body["thinking"], serde_json::json!({"type": "adaptive"}));
            assert!(body.get("temperature").is_none(), "{model}: {body}");
        }
    }

    #[test]
    fn legacy_models_keep_temperature_and_thinking_budget() {
        for model in [
            "claude-haiku-4-5-20251001",
            "claude-sonnet-4-6",
            "claude-opus-4-1-20250805",
            "claude-sonnet-4-20250514",
        ] {
            let plain = LLMRequest::new(model, vec![Message::user("hi")])
                .with_max_tokens(1000)
                .with_temperature(0.0);
            let body = wire_request(plain.clone());
            assert_eq!(body["temperature"], 0.0, "{model}");
            assert_eq!(body["max_tokens"], 1000, "{model}");

            let body = wire_request(plain.with_thinking(8192));
            assert_eq!(
                body["thinking"],
                serde_json::json!({"type": "enabled", "budget_tokens": 8192})
            );
        }
    }

    #[test]
    fn thinking_is_never_sent_back() {
        let thinking = || ContentBlock::Thinking {
            thinking: "hmm".to_string(),
        };
        let assistant = |content| Message {
            role: Role::Assistant,
            content,
        };
        let body = wire_request(LLMRequest::new(
            "claude-sonnet-5-6",
            vec![
                Message::user("one"),
                assistant(vec![
                    thinking(),
                    ContentBlock::Text {
                        text: "answer".to_string(),
                    },
                ]),
                Message::user("two"),
                assistant(vec![thinking()]),
                Message::user("three"),
            ],
        ));
        let messages = body["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 4, "the message left empty is dropped");
        assert_eq!(
            messages[1]["content"],
            serde_json::json!([{"type": "text", "text": "answer"}])
        );
    }

    #[test]
    fn reply_with_unknown_blocks_and_stop_reason_is_read() {
        let provider = AnthropicProvider::new("test-key".to_string());
        let response: AnthropicResponse = serde_json::from_value(serde_json::json!({
            "id": "msg_1", "model": "claude-sonnet-5-6", "stop_reason": "something_new",
            "content": [
                {"type": "thinking", "thinking": "", "signature": "abc"},
                {"type": "redacted_thinking", "data": "abc"},
                {"type": "text", "text": "hello"}
            ],
            "usage": {"input_tokens": 3, "output_tokens": 5}
        }))
        .unwrap();
        let response = provider.from_anthropic_response(response);
        assert_eq!(response.stop_reason, Some(StopReason::Other));
        assert_eq!(response.content.len(), 1);
        assert!(matches!(&response.content[0], ContentBlock::Text { text } if text == "hello"));
    }

    /// A stream as current models send it. The signature delta alone used to
    /// end the stream with a JSON error.
    #[tokio::test]
    async fn sse_stream_of_a_thinking_model_is_read_to_the_end() {
        let body = concat!(
            r#"data: {"type":"message_start","message":{"id":"m","type":"message","role":"assistant","model":"claude-sonnet-5-6","content":[],"stop_reason":null,"stop_sequence":null,"usage":{"input_tokens":25,"output_tokens":1}}}"#,
            "\n",
            r#"data: {"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":"","signature":""}}"#,
            "\n",
            r#"data: {"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"","estimated_tokens":50}}"#,
            "\n",
            r#"data: {"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"abc"}}"#,
            "\n",
            r#"data: {"type":"content_block_stop","index":0}"#,
            "\n",
            r#"data: {"type":"brand_new_event"}"#,
            "\n",
            r#"data: {"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}}"#,
            "\n",
            r#"data: {"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"hello"}}"#,
            "\n",
            r#"data: {"type":"content_block_stop","index":1}"#,
            "\n",
            r#"data: {"type":"message_delta","delta":{"stop_reason":"refusal","stop_sequence":null},"usage":{"output_tokens":15}}"#,
            "\n",
            r#"data: {"type":"message_stop"}"#,
            "\n",
        );
        let events: Vec<StreamEvent> =
            parse_anthropic_sse_stream(futures::stream::iter(vec![Ok::<
                bytes::Bytes,
                ProviderError,
            >(
                bytes::Bytes::from(body)
            )]))
            .map(|r| r.expect("every event must be read or skipped"))
            .collect()
            .await;

        assert_eq!(events.len(), 9, "{events:?}");
        assert!(matches!(events.last(), Some(StreamEvent::MessageStop)));
        let Some(StreamEvent::MessageDelta { delta, usage, .. }) = events.get(7) else {
            panic!("expected MessageDelta, got {events:?}");
        };
        assert_eq!(delta.stop_reason, Some(StopReason::Refusal));
        assert_eq!((usage.input_tokens, usage.output_tokens), (25, 15));
    }

    #[test]
    fn error_event_carries_the_servers_message() {
        let json = r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#;
        match decode_event(json, &mut 0).unwrap() {
            Some(StreamEvent::Error { error }) => assert_eq!(error, "Overloaded"),
            other => panic!("expected Error, got {other:?}"),
        }
    }

    /// Regression: the old `.map()` over network chunks only ever returned
    /// the *first* `data:` line found in a chunk. Two complete SSE events
    /// delivered together in a single network read used to silently drop
    /// the second one.
    #[tokio::test]
    async fn sse_stream_yields_every_event_in_a_single_chunk() {
        let chunk = concat!(
            "data: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
            "data: {\"type\":\"content_block_stop\",\"index\":1}\n\n",
        );
        let byte_stream = futures::stream::iter(vec![Ok::<bytes::Bytes, ProviderError>(
            bytes::Bytes::from(chunk),
        )]);

        let events: Vec<StreamEvent> = parse_anthropic_sse_stream(byte_stream)
            .map(|r| r.expect("event must parse"))
            .collect()
            .await;

        let indices: Vec<usize> = events
            .iter()
            .map(|e| match e {
                StreamEvent::ContentBlockStop { index } => *index,
                other => panic!("expected ContentBlockStop, got {other:?}"),
            })
            .collect();
        assert_eq!(indices, vec![0, 1], "both events in the chunk must survive");
    }

    /// Regression: the old code decoded each network chunk independently,
    /// so a single SSE event's JSON split across two TCP reads (a normal
    /// occurrence, not a corner case) failed to parse as JSON and aborted
    /// the whole stream with a `JsonError`.
    #[tokio::test]
    async fn sse_stream_reassembles_an_event_split_across_chunks() {
        let full_line = "data: {\"type\":\"content_block_stop\",\"index\":7}\n\n";
        let split_at = full_line.find("\"index\"").unwrap();
        let (first_half, second_half) = full_line.split_at(split_at);

        let byte_stream = futures::stream::iter(vec![
            Ok::<bytes::Bytes, ProviderError>(bytes::Bytes::from(first_half.to_string())),
            Ok::<bytes::Bytes, ProviderError>(bytes::Bytes::from(second_half.to_string())),
        ]);

        let events: Vec<StreamEvent> = parse_anthropic_sse_stream(byte_stream)
            .map(|r| r.expect("event must parse even though its JSON arrived in two chunks"))
            .collect()
            .await;

        assert_eq!(events.len(), 1);
        match &events[0] {
            StreamEvent::ContentBlockStop { index } => assert_eq!(*index, 7),
            other => panic!("expected ContentBlockStop, got {other:?}"),
        }
    }

    #[test]
    fn test_capabilities() {
        let provider = AnthropicProvider::new("test-key".to_string());
        assert!(provider.supports_streaming());
        assert!(provider.supports_tools());
        assert_eq!(provider.vision(DEFAULT_MODEL), Cap::Declared(true));
    }
}
