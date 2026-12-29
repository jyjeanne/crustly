//! Qwen Provider Implementation
//!
//! Implements the Provider trait for Alibaba's Qwen models with:
//! - Hermes-style tool calling for optimal function calling performance
//! - Qwen3 thinking mode support
//! - Local deployment (vLLM, LM Studio) and DashScope cloud API
//!
//! ## Supported Models
//! - qwen3-coder-next (Qwen3-Coder-Next MoE, 80B/~3B active, 256K context)
//! - qwen3.6-27b (Qwen3.6 reasoning + coding, 256K context)
//! - qwen3-235b-a22b (Qwen3 MoE flagship)
//! - qwen3-32b (Qwen3 32B)
//! - qwen3-14b (Qwen3 14B)
//! - qwen3-8b (Qwen3 8B)
//! - qwen2.5-coder-32b-instruct
//! - qwen2.5-coder-14b-instruct
//! - qwen2.5-coder-7b-instruct
//! - qwen2.5-72b-instruct
//! - qwen2.5-32b-instruct

use super::capability::{Cap, Fingerprint};
use super::chat_content::{MessageContent, MessageParts};
use super::error::{ProviderError, Result};
use super::r#trait::{Provider, ProviderStream};
use super::types::*;
use super::vision::{DetectedModels, ImageSettings, Relay};
use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;

// DashScope API endpoints
const DASHSCOPE_INTL_URL: &str =
    "https://dashscope-intl.aliyuncs.com/compatible-mode/v1/chat/completions";
const DASHSCOPE_CN_URL: &str = "https://dashscope.aliyuncs.com/compatible-mode/v1/chat/completions";

/// Total deadline of a non-streaming request; for a stream, the deadline of
/// its headers and the longest silence between chunks (`deadline`, E-05).
/// Longer than the other providers' for reasoning models.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(180);
const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const DEFAULT_POOL_IDLE_TIMEOUT: Duration = Duration::from_secs(90);

/// No real model emits more than a handful of parallel tool calls in one
/// response, so a streamed tool-call delta's `index` (read straight off the
/// wire with no upper bound from the endpoint) is capped here.
const MAX_TOOL_CALL_INDEX: usize = 128;

/// Whether a streamed tool-call delta's index is safe to use for growing
/// `tool_call_builders`. Guards against a malformed/hostile endpoint
/// response (e.g. `"index": 500000000`) forcing a huge allocation - fatal
/// here since the crate is built with `panic = "abort"`.
fn tool_call_index_in_bounds(idx: usize) -> bool {
    idx <= MAX_TOOL_CALL_INDEX
}

/// Tool call parsing mode for Qwen models
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolCallParser {
    /// Standard OpenAI format (works with LM Studio auto-parsing)
    OpenAI,
    /// Hermes-style parsing with XML tags (recommended for Qwen3 via vLLM)
    Hermes,
    /// Native Qwen format with Unicode markers (✿FUNCTION✿, ✿ARGS✿, etc.)
    NativeQwen,
}

// Native Qwen function calling markers (from qwen_fncall_prompt.py)
const FN_NAME: &str = "✿FUNCTION✿";
const FN_ARGS: &str = "✿ARGS✿";
const FN_RESULT: &str = "✿RESULT✿";
const FN_EXIT: &str = "✿RETURN✿";

// Stop words for native Qwen format - prevent model from generating these
#[allow(dead_code)] // Used in tests, will be used for stop word configuration
const QWEN_FN_STOP_WORDS: &[&str] = &["✿RESULT✿", "✿RETURN✿"];

/// Qwen thinking mode configuration
#[derive(Debug, Clone, Default)]
pub struct ThinkingConfig {
    /// Enable thinking mode (Qwen3 feature)
    pub enabled: bool,
    /// Budget tokens for thinking (optional)
    pub budget_tokens: Option<u32>,
}

/// User-supplied sampling overrides. `None` fields fall back to
/// [`QwenProvider::default_sampling`]'s model-family-aware defaults.
#[derive(Debug, Clone, Default)]
struct SamplingOverrides {
    top_p: Option<f32>,
    top_k: Option<u32>,
    repetition_penalty: Option<f32>,
}

/// Find `needle` in `haystack`, searching only from byte offset `start`
/// onward, and return its absolute byte offset in `haystack` if found.
///
/// This crate's tag-stripping code (Hermes `<tool_call>`, `<think>`, native
/// Qwen `FN_NAME`/`FN_RESULT`/`FN_EXIT` markers) all need this same
/// operation: find a closing marker that comes *after* a given opening
/// marker's position. Searching the whole string instead of `haystack[start..]`
/// is the specific bug shape that hit two of the four call sites this
/// replaces: a stray occurrence of `needle` earlier in the string produces
/// an offset before `start`, and code that then slices `haystack[start..end]`
/// panics (`end < start`), or - if it instead treats that offset as "still
/// ahead of us" and removes text up to it before looping - can end up
/// re-including the unconsumed opening marker on every iteration and never
/// make progress, growing the string without bound instead of shrinking it.
fn find_after(haystack: &str, start: usize, needle: &str) -> Option<usize> {
    haystack[start..].find(needle).map(|rel| start + rel)
}

/// Qwen provider for Alibaba's Qwen models
#[derive(Clone)]
pub struct QwenProvider {
    api_key: String,
    base_url: String,
    client: Client,
    custom_default_model: Option<String>,
    tool_parser: ToolCallParser,
    thinking_config: ThinkingConfig,
    sampling: SamplingOverrides,
    images: ImageSettings,
    /// What the server said about its models' vision.
    described: DetectedModels,
}

impl QwenProvider {
    /// The user's `vision` and `image_tokens` keys.
    pub fn with_images(mut self, images: ImageSettings) -> Self {
        self.images = images;
        self
    }

    /// Create provider for DashScope International (Singapore)
    pub fn dashscope_intl(api_key: String) -> Self {
        Self::with_base_url(api_key, DASHSCOPE_INTL_URL.to_string())
    }

    /// Create provider for DashScope China (Beijing)
    pub fn dashscope_cn(api_key: String) -> Self {
        Self::with_base_url(api_key, DASHSCOPE_CN_URL.to_string())
    }

    /// Create provider for local Qwen deployment (vLLM, LM Studio, Ollama)
    pub fn local(base_url: String) -> Self {
        let client = Self::build_client();

        Self {
            api_key: "not-needed".to_string(),
            base_url,
            client,
            custom_default_model: None,
            tool_parser: ToolCallParser::Hermes, // Default to Hermes for local
            thinking_config: ThinkingConfig::default(),
            sampling: SamplingOverrides::default(),
            images: ImageSettings::default(),
            described: DetectedModels::default(),
        }
    }

    /// Create with custom base URL and API key
    pub fn with_base_url(api_key: String, base_url: String) -> Self {
        let client = Self::build_client();

        Self {
            api_key,
            base_url,
            client,
            custom_default_model: None,
            tool_parser: ToolCallParser::OpenAI, // Default to OpenAI for cloud
            thinking_config: ThinkingConfig::default(),
            sampling: SamplingOverrides::default(),
            images: ImageSettings::default(),
            described: DetectedModels::default(),
        }
    }

    /// Set custom default model
    pub fn with_default_model(mut self, model: String) -> Self {
        self.custom_default_model = Some(model);
        self
    }

    /// Set tool call parsing mode
    pub fn with_tool_parser(mut self, parser: ToolCallParser) -> Self {
        self.tool_parser = parser;
        self
    }

    /// Current tool-call parsing mode, for tests in other modules (e.g.
    /// `factory::configure_qwen`'s auto-selection logic).
    #[cfg(test)]
    pub(crate) fn tool_parser(&self) -> ToolCallParser {
        self.tool_parser
    }

    /// Override sampling parameters sent with every request. Any field left
    /// `None` falls back to [`QwenProvider::default_sampling`]'s
    /// model-family-aware defaults (Qwen2.5/Coder vs Qwen3), which are
    /// applied automatically because vLLM's OpenAI-compatible server does
    /// not apply sensible defaults itself and is prone to repetition
    /// without them.
    pub fn with_sampling(
        mut self,
        top_p: Option<f32>,
        top_k: Option<u32>,
        repetition_penalty: Option<f32>,
    ) -> Self {
        self.sampling = SamplingOverrides {
            top_p,
            top_k,
            repetition_penalty,
        };
        self
    }

    /// Enable Qwen3 thinking mode
    pub fn with_thinking(mut self, enabled: bool) -> Self {
        self.thinking_config.enabled = enabled;
        self
    }

    /// Set thinking budget tokens (optional)
    pub fn with_thinking_budget(mut self, budget_tokens: u32) -> Self {
        self.thinking_config.budget_tokens = Some(budget_tokens);
        self
    }

    fn build_client() -> Client {
        crate::utils::http::build(|builder| {
            builder
                .connect_timeout(DEFAULT_CONNECT_TIMEOUT)
                .pool_idle_timeout(DEFAULT_POOL_IDLE_TIMEOUT)
                .pool_max_idle_per_host(2)
        })
        .expect("Failed to create HTTP client")
    }

    /// Whether this provider talks to a local deployment (vLLM, LM Studio)
    /// rather than DashScope cloud. Centralizes the sentinel used by
    /// [`QwenProvider::local`] so callers don't repeat the string comparison.
    fn is_dashscope(&self) -> bool {
        [DASHSCOPE_INTL_URL, DASHSCOPE_CN_URL].contains(&self.base_url.as_str())
    }

    fn is_local(&self) -> bool {
        self.api_key == "not-needed"
    }

    /// Generate a synthetic tool-call id in the `call_<24 hex chars>` shape
    /// used across all tool-call parsers in this file.
    fn generate_call_id() -> String {
        format!(
            "call_{}",
            &uuid::Uuid::new_v4().to_string().replace('-', "")[..24]
        )
    }

    /// Build request headers.
    ///
    /// The API key is user/config-supplied and commonly picks up a trailing
    /// newline or other whitespace; `HeaderValue::parse` rejects any byte
    /// outside the printable-ASCII header range, so an `.expect()` here used
    /// to crash the whole process on the very first request. Trim first and
    /// return a proper error for anything still invalid instead of panicking.
    fn headers(&self) -> Result<reqwest::header::HeaderMap> {
        let mut headers = reqwest::header::HeaderMap::new();

        // Only add authorization if not using local
        if !self.is_local() {
            headers.insert(
                reqwest::header::AUTHORIZATION,
                format!("Bearer {}", self.api_key.trim())
                    .parse()
                    .map_err(|_| ProviderError::InvalidApiKey)?,
            );
        }

        headers.insert(
            reqwest::header::CONTENT_TYPE,
            "application/json"
                .parse()
                .expect("static content-type string is always a valid header value"),
        );

        Ok(headers)
    }

    /// Format tools in Hermes style for Qwen3
    fn format_hermes_tools(&self, tools: &[Tool]) -> String {
        let mut result = String::from("You are a function calling AI model. You are provided with function signatures within <tools></tools> XML tags. You may call one or more functions to assist with the user query. Don't make assumptions about what values to plug into functions. Here are the available tools:\n<tools>\n");

        for tool in tools {
            result.push_str(&format!(
                r#"{{"type": "function", "function": {{"name": "{}", "description": "{}", "parameters": {}}}}}"#,
                tool.name,
                tool.description.replace('"', r#"\""#),
                serde_json::to_string(&tool.input_schema).unwrap_or_default()
            ));
            result.push('\n');
        }

        result.push_str("</tools>\n\n");
        result.push_str("Use the following pydantic model json schema for each tool call you will make: {\"properties\": {\"arguments\": {\"title\": \"Arguments\", \"type\": \"object\"}, \"name\": {\"title\": \"Name\", \"type\": \"string\"}}, \"required\": [\"arguments\", \"name\"], \"title\": \"FunctionCall\", \"type\": \"object\"}\n\n");
        result.push_str("For each function call return a json object with function name and arguments within <tool_call></tool_call> XML tags as follows:\n");
        result.push_str(
            "<tool_call>\n{\"name\": <function-name>, \"arguments\": <args-dict>}\n</tool_call>",
        );

        result
    }

    /// Parse Hermes-style tool calls from response text
    fn parse_hermes_tool_calls(&self, text: &str) -> Vec<(String, String, serde_json::Value)> {
        let mut tool_calls = Vec::new();

        // Find all <tool_call> ... </tool_call> blocks
        let mut remaining = text;
        while let Some(start) = remaining.find("<tool_call>") {
            if let Some(end) = find_after(remaining, start, "</tool_call>") {
                let tool_call_content = &remaining[start + 11..end];
                let trimmed = tool_call_content.trim();

                // Parse the JSON inside. Failures are logged rather than
                // silently dropped: without this, a malformed tool call
                // vanishes with no trace, and the agent loop sees a model
                // turn with no tool use and no explanation why.
                match serde_json::from_str::<serde_json::Value>(trimmed) {
                    Ok(parsed) => match (
                        parsed.get("name").and_then(|v| v.as_str()),
                        parsed.get("arguments"),
                    ) {
                        (Some(name), Some(arguments)) => {
                            let id = Self::generate_call_id();
                            tool_calls.push((id, name.to_string(), arguments.clone()));
                        }
                        _ => {
                            tracing::warn!(
                                "Hermes <tool_call> block parsed as JSON but is missing \
                                 'name' or 'arguments': {}",
                                trimmed
                            );
                        }
                    },
                    Err(e) => {
                        tracing::warn!(
                            "Failed to parse Hermes <tool_call> block as JSON: {} (content: {})",
                            e,
                            trimmed
                        );
                    }
                }

                remaining = &remaining[end + 12..];
            } else {
                break;
            }
        }

        tool_calls
    }

    /// Extract balanced top-level JSON objects from `text`, returning their
    /// byte span (start, end-exclusive) and parsed value.
    ///
    /// Used as a fallback for Qwen2.5-Coder, which — unlike Qwen3 — was not
    /// trained on Hermes `<tool_call>` tokens (see vLLM issues #10952,
    /// #29192, #32926) and frequently emits bare JSON or a ```json fenced
    /// block instead of the wrapped tag format.
    fn find_json_objects(text: &str) -> Vec<(usize, usize, serde_json::Value)> {
        let bytes = text.as_bytes();
        let mut result = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'{' {
                let mut depth = 0i32;
                let mut in_string = false;
                let mut escape = false;
                let mut j = i;
                let mut end = None;
                while j < bytes.len() {
                    let c = bytes[j];
                    if in_string {
                        if escape {
                            escape = false;
                        } else if c == b'\\' {
                            escape = true;
                        } else if c == b'"' {
                            in_string = false;
                        }
                    } else {
                        match c {
                            b'"' => in_string = true,
                            b'{' => depth += 1,
                            b'}' => {
                                depth -= 1;
                                if depth == 0 {
                                    end = Some(j + 1);
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    j += 1;
                }

                if let Some(end) = end {
                    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text[i..end]) {
                        result.push((i, end, value));
                        i = end;
                        continue;
                    }
                    // The whole balanced span failed to parse (e.g. an
                    // unquoted key in an enclosing object) — don't skip
                    // past it. A validly-formed JSON object can still be
                    // nested inside, so just advance one byte; the next
                    // `{` encountered (including one inside this span)
                    // will be scanned on its own.
                }
            }
            i += 1;
        }
        result
    }

    /// Expand a matched JSON span to also swallow an immediately adjacent
    /// fence marker (```json or ```) directly before/after it — separated
    /// only by whitespace — so a ```json fenced tool call's fence markers
    /// are removed along with the JSON, without touching an unrelated fence
    /// elsewhere in the message.
    fn expand_span_over_adjacent_fences(text: &str, start: usize, end: usize) -> (usize, usize) {
        let before = text[..start].trim_end();
        let new_start = before
            .strip_suffix("```json")
            .or_else(|| before.strip_suffix("```"))
            .map_or(start, str::len);

        let after = text[end..].trim_start();
        let new_end = after
            .strip_prefix("```")
            .map_or(end, |rest| text.len() - rest.len());

        (new_start, new_end)
    }

    /// Fallback tool-call extraction for Qwen2.5-Coder models, which
    /// frequently skip the Hermes `<tool_call>` wrapper and emit bare JSON
    /// or a ```json fenced block shaped like
    /// `{"name": ..., "arguments": {...}}` instead. A match is only
    /// accepted when `name` is one of `known_tools` (the tools offered in
    /// the request) — without that check, ordinary JSON the model prints
    /// while explaining something (e.g. an example payload) can look
    /// identical to a real tool call.
    ///
    /// Returns the parsed calls and the input text with matched JSON spans
    /// (and their immediately adjacent ```json fence markers, if any)
    /// removed for display.
    fn parse_fallback_tool_calls(
        &self,
        text: &str,
        known_tools: &[String],
    ) -> (Vec<(String, String, serde_json::Value)>, String) {
        let mut calls = Vec::new();
        let mut spans = Vec::new();

        for (start, end, value) in Self::find_json_objects(text) {
            let name = value.get("name").and_then(|v| v.as_str());
            let arguments = value.get("arguments");
            if let (Some(name), Some(arguments)) = (name, arguments) {
                if !known_tools.iter().any(|t| t == name) {
                    continue;
                }
                let args_value = match arguments {
                    serde_json::Value::String(s) => {
                        serde_json::from_str(s).unwrap_or_else(|_| serde_json::json!({}))
                    }
                    other => other.clone(),
                };
                let id = Self::generate_call_id();
                calls.push((id, name.to_string(), args_value));
                spans.push(Self::expand_span_over_adjacent_fences(text, start, end));
            }
        }

        if calls.is_empty() {
            return (calls, text.to_string());
        }

        // Remove matched (fence-expanded) spans, highest offset first so
        // earlier spans (computed against the original text) stay valid.
        let mut clean_text = text.to_string();
        for (start, end) in spans.into_iter().rev() {
            clean_text.replace_range(start..end, "");
        }

        (calls, clean_text)
    }

    /// Extract thinking content from Qwen3 response
    fn extract_thinking(&self, text: &str) -> (Option<String>, String) {
        if !self.thinking_config.enabled {
            return (None, text.to_string());
        }

        // Look for <think> ... </think> blocks. See `find_after`'s doc
        // comment for why the closing tag must be searched for after the
        // opening one, not across the whole string.
        if let Some(start) = text.find("<think>") {
            if let Some(end) = find_after(text, start + 7, "</think>") {
                let thinking = text[start + 7..end].trim().to_string();
                let before = &text[..start];
                let after = &text[end + 8..];
                let remaining = format!("{}{}", before.trim(), after.trim());
                return (Some(thinking), remaining);
            }
        }

        (None, text.to_string())
    }

    /// Format tools in native Qwen format (with Unicode markers)
    fn format_native_qwen_tools(&self, tools: &[Tool]) -> String {
        let mut result = String::from(
            "# Tools\n\nYou may call one or more functions to assist with the user query.\n\n\
             You are provided with function signatures within <tool_info></tool_info> XML tags:\n\
             <tool_info>\n",
        );

        for tool in tools {
            // Format each tool in Qwen-Agent style
            result.push_str(&format!(
                "### {}\n\n{}: {} Parameters: {} Format the arguments as a JSON object.\n\n",
                tool.name,
                tool.name,
                tool.description,
                serde_json::to_string(&tool.input_schema).unwrap_or_default()
            ));
        }

        result.push_str("</tool_info>\n\n");
        result.push_str(&format!(
            "For each function call, return a line with the function name prefixed by '{}:', \
             followed by a line with arguments prefixed by '{}:'.\n\
             Example:\n\
             {}: function_name\n\
             {}: {{\"arg1\": \"value1\"}}\n\n\
             When you have received the results and are ready to respond to the user, \
             output '{}:' followed by your final response.",
            FN_NAME, FN_ARGS, FN_NAME, FN_ARGS, FN_EXIT
        ));

        result
    }

    /// Parse native Qwen function calls (with Unicode markers)
    fn parse_native_qwen_tool_calls(&self, text: &str) -> Vec<(String, String, serde_json::Value)> {
        let mut tool_calls = Vec::new();

        // Split by function marker and parse each call
        let parts: Vec<&str> = text.split(FN_NAME).collect();

        for part in parts.iter().skip(1) {
            // Skip the first part (before any function call)
            let part = part.trim();

            // Extract function name (after ": ")
            if let Some(colon_pos) = part.find(':') {
                let after_colon = &part[colon_pos + 1..].trim_start();

                // Find the function name (up to newline or FN_ARGS)
                let fn_name = if let Some(newline_pos) = after_colon.find('\n') {
                    after_colon[..newline_pos].trim().to_string()
                } else if let Some(args_pos) = after_colon.find(FN_ARGS) {
                    after_colon[..args_pos].trim().to_string()
                } else {
                    after_colon.trim().to_string()
                };

                // Extract arguments
                if let Some(args_start) = part.find(FN_ARGS) {
                    let args_section = &part[args_start + FN_ARGS.len()..];
                    let args_text = if let Some(colon) = args_section.find(':') {
                        let after_args_colon = &args_section[colon + 1..];
                        // Find end of JSON (next marker or end of string)
                        let end_pos = after_args_colon
                            .find(FN_NAME)
                            .or_else(|| after_args_colon.find(FN_RESULT))
                            .or_else(|| after_args_colon.find(FN_EXIT))
                            .unwrap_or(after_args_colon.len());
                        after_args_colon[..end_pos].trim()
                    } else {
                        ""
                    };

                    // Parse arguments JSON
                    if !fn_name.is_empty() && !args_text.is_empty() {
                        match serde_json::from_str::<serde_json::Value>(args_text) {
                            Ok(args) => {
                                let id = Self::generate_call_id();
                                tool_calls.push((id, fn_name, args));
                            }
                            Err(e) => {
                                tracing::warn!("Failed to parse native Qwen tool arguments: {}", e);
                            }
                        }
                    }
                }
            }
        }

        tool_calls
    }

    /// Format tool result for native Qwen format
    fn format_native_qwen_result(&self, result: &str) -> String {
        format!("\n{}: {}\n{}:", FN_RESULT, result, FN_EXIT)
    }

    /// Remove incomplete markers from streamed text
    fn clean_incomplete_markers(&self, text: &str) -> String {
        let markers = [FN_NAME, FN_ARGS, FN_RESULT, FN_EXIT];
        let mut result = text.to_string();

        // Remove partial markers at the end of text
        // Handle multi-byte Unicode characters properly
        for marker in &markers {
            let marker_chars: Vec<char> = marker.chars().collect();
            for i in 1..marker_chars.len() {
                let partial: String = marker_chars[..i].iter().collect();
                if result.ends_with(&partial) {
                    let new_len = result.len() - partial.len();
                    result = result[..new_len].to_string();
                    break;
                }
            }
        }

        result
    }

    /// Convert our generic request to Qwen-specific format
    fn to_qwen_request(&self, request: LLMRequest) -> Result<QwenRequest> {
        let mut messages = Vec::new();
        let mut system_content = String::new();

        // Add system message with Hermes tool instructions if using Hermes parser
        if let Some(system) = &request.system {
            system_content = system.clone();
        }

        // Add tool instructions to system prompt based on parser type
        match self.tool_parser {
            ToolCallParser::Hermes => {
                if let Some(tools) = &request.tools {
                    if !tools.is_empty() {
                        let hermes_tools = self.format_hermes_tools(tools);
                        if system_content.is_empty() {
                            system_content = hermes_tools;
                        } else {
                            system_content = format!("{}\n\n{}", hermes_tools, system_content);
                        }
                    }
                }
            }
            ToolCallParser::NativeQwen => {
                if let Some(tools) = &request.tools {
                    if !tools.is_empty() {
                        let native_tools = self.format_native_qwen_tools(tools);
                        if system_content.is_empty() {
                            system_content = native_tools;
                        } else {
                            system_content = format!("{}\n\n{}", native_tools, system_content);
                        }
                    }
                }
            }
            ToolCallParser::OpenAI => {
                // OpenAI format uses the tools field in the request, not system prompt
            }
        }

        // Add thinking mode instruction
        if self.thinking_config.enabled {
            let thinking_instruction = if let Some(budget) = self.thinking_config.budget_tokens {
                format!("\n\nIMPORTANT: You have thinking mode enabled. Use <think></think> tags to show your reasoning process. Budget: {} tokens for thinking.", budget)
            } else {
                "\n\nIMPORTANT: You have thinking mode enabled. Use <think></think> tags to show your reasoning process before providing your final answer.".to_string()
            };
            system_content.push_str(&thinking_instruction);
        }

        if !system_content.is_empty() {
            messages.push(QwenRequestMessage {
                role: "system".to_string(),
                content: Some(system_content.into()),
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
                        // Thinking blocks are Anthropic-specific; skip for Qwen
                    }
                }
            }

            // Handle assistant messages with tool calls
            if !tool_uses.is_empty() {
                match self.tool_parser {
                    ToolCallParser::Hermes => {
                        // Format as Hermes-style tool calls in text
                        let mut content = text_parts.join("\n");
                        for (_, name, input) in tool_uses {
                            content.push_str(&format!(
                                "\n<tool_call>\n{{\"name\": \"{}\", \"arguments\": {}}}\n</tool_call>",
                                name,
                                serde_json::to_string(&input).unwrap_or_default()
                            ));
                        }
                        messages.push(QwenRequestMessage {
                            role: role.to_string(),
                            content: Some(content.into()),
                            tool_calls: None,
                            tool_call_id: None,
                        });
                    }
                    ToolCallParser::NativeQwen => {
                        // Format as native Qwen-style tool calls with Unicode markers
                        let mut content = text_parts.join("\n");
                        for (_, name, input) in tool_uses {
                            content.push_str(&format!(
                                "\n{}: {}\n{}: {}",
                                FN_NAME,
                                name,
                                FN_ARGS,
                                serde_json::to_string(&input).unwrap_or_default()
                            ));
                        }
                        messages.push(QwenRequestMessage {
                            role: role.to_string(),
                            content: Some(content.into()),
                            tool_calls: None,
                            tool_call_id: None,
                        });
                    }
                    ToolCallParser::OpenAI => {
                        // OpenAI-style tool calls
                        let qwen_tool_calls = tool_uses
                            .into_iter()
                            .map(|(id, name, input)| QwenToolCall {
                                id,
                                r#type: "function".to_string(),
                                function: QwenFunctionCall {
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

                        messages.push(QwenRequestMessage {
                            role: role.to_string(),
                            content: content_str,
                            tool_calls: Some(qwen_tool_calls),
                            tool_call_id: None,
                        });
                    }
                }
            }
            // Handle tool result messages
            else if !tool_results.is_empty() {
                match self.tool_parser {
                    ToolCallParser::Hermes => {
                        // Format tool results as user message with context
                        for (tool_use_id, content) in tool_results {
                            messages.push(QwenRequestMessage {
                                role: "user".to_string(),
                                content: Some(format!(
                                    "<tool_response>\nTool call ID: {}\nResult: {}\n</tool_response>",
                                    tool_use_id, content
                                ).into()),
                                tool_calls: None,
                                tool_call_id: None,
                            });
                        }
                    }
                    ToolCallParser::NativeQwen => {
                        // Format tool results with native Qwen markers
                        for (_tool_use_id, content) in tool_results {
                            messages.push(QwenRequestMessage {
                                role: "user".to_string(),
                                content: Some(self.format_native_qwen_result(&content).into()),
                                tool_calls: None,
                                tool_call_id: None,
                            });
                        }
                    }
                    ToolCallParser::OpenAI => {
                        // OpenAI-style tool results
                        for (tool_use_id, content) in tool_results {
                            messages.push(QwenRequestMessage {
                                role: "tool".to_string(),
                                content: Some(content.into()),
                                tool_calls: None,
                                tool_call_id: Some(tool_use_id),
                            });
                        }
                    }
                }
                // Text sent with the results (notes saved about the files the
                // tools used) follows them as a user message.
                if !text_parts.is_empty() {
                    messages.push(QwenRequestMessage {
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

                messages.push(QwenRequestMessage {
                    role: role.to_string(),
                    content: Some(content),
                    tool_calls: None,
                    tool_call_id: None,
                });
            }
        }

        // Convert tools to OpenAI format (only if not using Hermes)
        let tools = if self.tool_parser == ToolCallParser::OpenAI {
            request.tools.map(|tools| {
                tools
                    .iter()
                    .map(|tool| QwenTool {
                        r#type: "function".to_string(),
                        function: QwenFunction {
                            name: tool.name.clone(),
                            description: tool.description.clone(),
                            parameters: tool.input_schema.clone(),
                        },
                    })
                    .collect()
            })
        } else {
            None // Hermes-style uses system prompt instead
        };

        // vLLM's OpenAI-compatible server does not apply model-appropriate
        // sampling defaults and is prone to repetition without them (see
        // https://qwen.readthedocs.io/en/latest/deployment/vllm.html), so
        // fall back to Qwen's recommended values when neither the caller
        // nor provider config specified an override. top_p is safe to send
        // to any backend (including DashScope); top_k/repetition_penalty
        // are vLLM/LM Studio extensions, so auto-injected defaults are only
        // sent to local deployments unless explicitly configured.
        let is_local = self.is_local();
        let (default_top_p, default_top_k, default_repetition_penalty) =
            Self::default_sampling(&request.model, self.thinking_config.enabled);
        let top_p = request.top_p.or(self.sampling.top_p).or(default_top_p);
        let top_k = self
            .sampling
            .top_k
            .or(Self::local_only(is_local, default_top_k));
        let repetition_penalty = self
            .sampling
            .repetition_penalty
            .or(Self::local_only(is_local, default_repetition_penalty));

        Ok(QwenRequest {
            model: request.model,
            messages,
            temperature: request.temperature,
            top_p,
            top_k,
            repetition_penalty,
            max_tokens: request.max_tokens,
            stream: Some(request.stream),
            tools,
        })
    }

    /// Only forward `value` when this is a local deployment. `top_k` and
    /// `repetition_penalty` are vLLM/LM Studio extensions to the OpenAI
    /// schema, not part of it, so auto-injected defaults should never reach
    /// DashScope.
    fn local_only<T>(is_local: bool, value: Option<T>) -> Option<T> {
        if is_local {
            value
        } else {
            None
        }
    }

    /// Model-family-aware default sampling parameters recommended by Qwen
    /// for vLLM deployments. Returns `(top_p, top_k, repetition_penalty)`.
    ///
    /// Qwen3 recommends `top_k=20` and a higher `top_p` for thinking mode,
    /// and explicitly does *not* recommend a repetition penalty (it can
    /// degrade naturally repetitive text like tables). Qwen2.5 / Qwen2.5-Coder
    /// recommend `top_p=0.8` and `repetition_penalty=1.05` to counter vLLM's
    /// default sampling, which is prone to repetition/looping output.
    fn default_sampling(
        model: &str,
        thinking_enabled: bool,
    ) -> (Option<f32>, Option<u32>, Option<f32>) {
        let lower = model.to_lowercase();
        if lower.contains("qwen3") {
            let top_p = if thinking_enabled { 0.95 } else { 0.8 };
            (Some(top_p), Some(20), None)
        } else if lower.contains("qwen2") || lower.contains("coder") {
            (Some(0.8), None, Some(1.05))
        } else {
            // Model name doesn't identify a known family (e.g. a custom
            // --served-model-name on a local deployment). We can't tell
            // whether Qwen3's or Qwen2.5's tuning applies, so only send the
            // top_p baseline both agree on — never guess repetition_penalty,
            // which Qwen explicitly advises against for Qwen3.
            (Some(0.8), None, None)
        }
    }

    /// Try the fallback JSON tool-call detector on `remaining`; on a match,
    /// push text/tool-use blocks and set `has_tool_calls`. Falls back to
    /// pushing `remaining` verbatim as text when nothing matches. Shared by
    /// the Hermes and OpenAI branches of [`QwenProvider::from_qwen_response`],
    /// since Qwen2.5-Coder's untrained tool-call format can surface as bare
    /// or fenced JSON regardless of which parser mode is configured.
    fn push_fallback_or_text(
        &self,
        remaining: String,
        known_tools: &[String],
        has_tool_calls: &mut bool,
        content_blocks: &mut Vec<ContentBlock>,
    ) {
        let (fallback_calls, clean_text) = self.parse_fallback_tool_calls(&remaining, known_tools);
        if !fallback_calls.is_empty() {
            *has_tool_calls = true;
            let clean_text = clean_text.trim();
            if !clean_text.is_empty() {
                content_blocks.push(ContentBlock::Text {
                    text: clean_text.to_string(),
                });
            }
            for (id, name, input) in fallback_calls {
                tracing::debug!(
                    "Parsed fallback JSON tool call (non-Hermes format): {} with id {}",
                    name,
                    id
                );
                content_blocks.push(ContentBlock::ToolUse { id, name, input });
            }
        } else if !remaining.is_empty() {
            content_blocks.push(ContentBlock::Text { text: remaining });
        }
    }

    /// Convert Qwen response to our generic format. `known_tools` are the
    /// tool names offered in the originating request — used to gate the
    /// fallback JSON tool-call detector against false positives (see
    /// [`QwenProvider::parse_fallback_tool_calls`]).
    #[allow(clippy::wrong_self_convention)]
    fn from_qwen_response(&self, response: QwenResponse, known_tools: &[String]) -> LLMResponse {
        let choice = response
            .choices
            .into_iter()
            .next()
            .unwrap_or_else(|| QwenChoice {
                index: 0,
                message: QwenMessage {
                    role: "assistant".to_string(),
                    content: Some(String::new()),
                    tool_calls: None,
                    tool_call_id: None,
                },
                finish_reason: Some("error".to_string()),
            });

        let mut content_blocks = Vec::new();
        let mut has_tool_calls = false;

        // Process content text
        if let Some(content) = choice.message.content {
            if !content.is_empty() {
                // Extract thinking if enabled
                let (thinking, remaining) = self.extract_thinking(&content);

                if let Some(think_content) = thinking {
                    tracing::info!("🧠 Qwen3 thinking: {}", think_content);
                    // Optionally add thinking as a separate content block
                    content_blocks.push(ContentBlock::Text {
                        text: format!("💭 *Thinking:* {}", think_content),
                    });
                }

                // Parse tool calls based on parser type
                match self.tool_parser {
                    ToolCallParser::Hermes => {
                        let hermes_calls = self.parse_hermes_tool_calls(&remaining);

                        if !hermes_calls.is_empty() {
                            has_tool_calls = true;

                            // Remove tool_call tags from text for display. An
                            // opening tag with no closing tag (e.g. the
                            // response was cut off mid-argument by
                            // max_tokens) has no valid span to remove up to,
                            // so drop everything from the opening tag to the
                            // end of the text instead of leaving the raw,
                            // truncated JSON fragment visible to the user.
                            let mut clean_text = remaining.clone();
                            while let Some(start) = clean_text.find("<tool_call>") {
                                // See `find_after`'s doc comment: searching
                                // the whole string here (instead of from
                                // `start`) is what used to make this loop
                                // spin forever, growing `clean_text` without
                                // bound instead of shrinking it.
                                if let Some(end) = find_after(&clean_text, start, "</tool_call>") {
                                    clean_text = format!(
                                        "{}{}",
                                        &clean_text[..start],
                                        &clean_text[end + 12..]
                                    );
                                } else {
                                    tracing::warn!(
                                        "Dropping truncated <tool_call> block with no closing \
                                         tag (likely cut off by max_tokens): {}",
                                        &clean_text[start..]
                                    );
                                    clean_text.truncate(start);
                                    break;
                                }
                            }

                            // Qwen2.5-Coder can mix one correctly Hermes-tagged
                            // call with a second call emitted as bare/fenced
                            // JSON in the same reply; scan what's left after
                            // stripping Hermes tags for that too, instead of
                            // only ever detecting the first.
                            let (extra_calls, clean_text) =
                                self.parse_fallback_tool_calls(&clean_text, known_tools);
                            let clean_text = clean_text.trim();

                            if !clean_text.is_empty() {
                                content_blocks.push(ContentBlock::Text {
                                    text: clean_text.to_string(),
                                });
                            }

                            // Add tool use blocks
                            for (id, name, input) in hermes_calls {
                                tracing::debug!("Parsed Hermes tool call: {} with id {}", name, id);
                                content_blocks.push(ContentBlock::ToolUse { id, name, input });
                            }
                            for (id, name, input) in extra_calls {
                                tracing::debug!(
                                    "Parsed additional fallback JSON tool call alongside Hermes calls: {} with id {}",
                                    name,
                                    id
                                );
                                content_blocks.push(ContentBlock::ToolUse { id, name, input });
                            }
                        } else {
                            // Qwen2.5-Coder was not trained on Hermes
                            // `<tool_call>` tokens and often emits bare or
                            // fenced JSON instead; fall back to detecting
                            // that shape before treating the reply as plain
                            // text.
                            self.push_fallback_or_text(
                                remaining,
                                known_tools,
                                &mut has_tool_calls,
                                &mut content_blocks,
                            );
                        }
                    }
                    ToolCallParser::NativeQwen => {
                        let native_calls = self.parse_native_qwen_tool_calls(&remaining);

                        if !native_calls.is_empty() {
                            has_tool_calls = true;

                            // Remove native Qwen markers from text for display
                            let mut clean_text = remaining.clone();
                            // Remove function call blocks
                            while let Some(start) = clean_text.find(FN_NAME) {
                                let end_pos = find_after(&clean_text, start, FN_RESULT)
                                    .or_else(|| find_after(&clean_text, start, FN_EXIT))
                                    .unwrap_or(clean_text.len());
                                clean_text =
                                    format!("{}{}", &clean_text[..start], &clean_text[end_pos..]);
                            }
                            // Also remove trailing markers
                            clean_text = clean_text.replace(FN_RESULT, "").replace(FN_EXIT, "");
                            let clean_text = self.clean_incomplete_markers(&clean_text);
                            let clean_text = clean_text.trim();

                            if !clean_text.is_empty() {
                                content_blocks.push(ContentBlock::Text {
                                    text: clean_text.to_string(),
                                });
                            }

                            // Add tool use blocks
                            for (id, name, input) in native_calls {
                                tracing::debug!(
                                    "Parsed native Qwen tool call: {} with id {}",
                                    name,
                                    id
                                );
                                content_blocks.push(ContentBlock::ToolUse { id, name, input });
                            }
                        } else if !remaining.is_empty() {
                            // Clean any markers from text
                            let clean = self.clean_incomplete_markers(&remaining);
                            if !clean.is_empty() {
                                content_blocks.push(ContentBlock::Text { text: clean });
                            }
                        }
                    }
                    ToolCallParser::OpenAI => {
                        // The API's structured `tool_calls` field (handled
                        // below, independent of `self.tool_parser`) is the
                        // primary path here. But Qwen2.5-Coder's untrained
                        // tool-call format means it can still emit bare or
                        // fenced JSON in `content` even when the client
                        // requested OpenAI-style tool_calls, so fall back to
                        // detecting that shape too instead of only ever
                        // treating this content as plain text.
                        self.push_fallback_or_text(
                            remaining,
                            known_tools,
                            &mut has_tool_calls,
                            &mut content_blocks,
                        );
                    }
                }
            }
        }

        // Convert OpenAI-style tool_calls to ToolUse content blocks
        if let Some(tool_calls) = choice.message.tool_calls {
            if !tool_calls.is_empty() {
                has_tool_calls = true;
                tracing::debug!(
                    "Converting {} tool calls from Qwen response",
                    tool_calls.len()
                );
                for tool_call in tool_calls {
                    let input =
                        serde_json::from_str(&tool_call.function.arguments).unwrap_or_else(|e| {
                            tracing::warn!(
                                "Failed to parse tool arguments for {}: {}",
                                tool_call.function.name,
                                e
                            );
                            serde_json::json!({})
                        });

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
        }

        // Map finish_reason to StopReason
        let stop_reason = if has_tool_calls {
            Some(StopReason::ToolUse)
        } else {
            choice
                .finish_reason
                .and_then(|reason| match reason.as_str() {
                    "stop" => Some(StopReason::EndTurn),
                    "length" => Some(StopReason::MaxTokens),
                    "tool_calls" | "function_call" => Some(StopReason::ToolUse),
                    _ => None,
                })
        };

        LLMResponse {
            id: response.id,
            model: response.model,
            content: content_blocks,
            stop_reason,
            usage: TokenUsage {
                input_tokens: response.usage.prompt_tokens,
                output_tokens: response.usage.completion_tokens,
            },
            cache_metrics: None,
            perf_metrics: None,
        }
    }

    /// Handle API error response
    async fn handle_error(&self, response: reqwest::Response) -> ProviderError {
        let status = response.status().as_u16();

        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok().and_then(|s| s.parse::<u64>().ok()));

        // Read the body once so structured API errors retain their typed
        // fields while non-standard local servers (such as vLLM) still
        // expose a useful diagnostic instead of being collapsed to
        // "Unknown error".
        let body = response.text().await.unwrap_or_default();

        if let Ok(error_body) = serde_json::from_str::<QwenErrorResponse>(&body) {
            let message = if status == 429 {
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
                    error_type: error_body.error.error_type,
                }
            };
        }

        if status == 429 {
            let message = if let Some(secs) = retry_after {
                format!("Rate limit exceeded (retry after {} seconds)", secs)
            } else {
                "Rate limit exceeded, please retry later".to_string()
            };
            ProviderError::RateLimitExceeded(message)
        } else {
            let message = if body.trim().is_empty() {
                "Unknown error".to_string()
            } else {
                body.chars().take(1024).collect()
            };
            ProviderError::ApiError {
                status,
                message,
                error_type: None,
            }
        }
    }
}

#[async_trait]
impl Provider for QwenProvider {
    async fn complete(&self, request: LLMRequest) -> Result<LLMResponse> {
        use super::retry::{retry_with_backoff, RetryConfig};

        let known_tools: Vec<String> = request
            .tools
            .as_ref()
            .map(|tools| tools.iter().map(|t| t.name.clone()).collect())
            .unwrap_or_default();

        let qwen_request = self.to_qwen_request(request)?;
        let retry_config = RetryConfig::default();

        let tool_count = qwen_request.tools.as_ref().map(|t| t.len()).unwrap_or(0);
        tracing::debug!(
            "Sending Qwen request to {} with model {} and {} tools (parser: {:?})",
            self.base_url,
            qwen_request.model,
            tool_count,
            self.tool_parser
        );

        if self.tool_parser == ToolCallParser::Hermes {
            tracing::info!("🔧 Using Hermes-style tool calling for Qwen");
        }

        if self.thinking_config.enabled {
            tracing::info!("🧠 Qwen3 thinking mode enabled");
        }

        retry_with_backoff(
            || async {
                let response = self
                    .client
                    .post(&self.base_url)
                    .headers(self.headers()?)
                    .json(&qwen_request)
                    .timeout(DEFAULT_TIMEOUT)
                    .send()
                    .await?;

                if !response.status().is_success() {
                    return Err(self.handle_error(response).await);
                }

                let qwen_response: QwenResponse = response.json().await?;
                Ok(self.from_qwen_response(qwen_response, &known_tools))
            },
            &retry_config,
        )
        .await
    }

    async fn stream(&self, request: LLMRequest) -> Result<ProviderStream> {
        use super::retry::{retry_with_backoff, RetryConfig};

        let known_tools: Vec<String> = request
            .tools
            .as_ref()
            .map(|tools| tools.iter().map(|t| t.name.clone()).collect())
            .unwrap_or_default();

        let mut qwen_request = self.to_qwen_request(request)?;
        qwen_request.stream = Some(true);
        let retry_config = RetryConfig::default();

        tracing::debug!(
            "Starting Qwen stream to {} with model {}",
            self.base_url,
            qwen_request.model
        );

        let response = retry_with_backoff(
            || async {
                let response = super::deadline::send_streaming(
                    self.client
                        .post(&self.base_url)
                        .headers(self.headers()?)
                        .json(&qwen_request),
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

        // Collect the full SSE stream before emitting events.
        //
        // Qwen embeds tool calls inside the assistant text (Hermes
        // `<tool_call>` blocks or native Qwen markers), so a call can't be
        // recognised until its closing marker has been seen. Buffering the
        // whole response — then reusing `from_qwen_response`, the same parser
        // the non-streaming path uses — guarantees streaming and blocking
        // requests detect tool calls identically. (Mirrors the OpenAI
        // provider, which buffers for the analogous reason.)
        let raw_bytes = super::deadline::collect_body(response, DEFAULT_TIMEOUT).await?;
        let text = String::from_utf8_lossy(&raw_bytes);

        let mut full_content = String::new();
        let mut response_id: Option<String> = None;
        let mut stream_model: Option<String> = None;
        let mut finish_reason: Option<String> = None;
        let mut stream_usage: Option<QwenUsage> = None;
        // OpenAI-style tool-call fragments, accumulated by index.
        let mut tool_call_builders: Vec<QwenToolCall> = Vec::new();

        for line in text.lines() {
            let Some(json_str) = line.strip_prefix("data: ") else {
                continue;
            };
            if json_str == "[DONE]" {
                break;
            }
            let chunk = match serde_json::from_str::<QwenStreamChunk>(json_str) {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!(
                        "Failed to parse Qwen stream chunk: {} ({} bytes)",
                        e,
                        json_str.len()
                    );
                    continue;
                }
            };

            if response_id.is_none() {
                response_id = Some(chunk.id.clone());
                stream_model = chunk.model.clone();
            }
            if chunk.usage.is_some() {
                stream_usage = chunk.usage;
            }

            if let Some(choice) = chunk.choices.first() {
                if let Some(ref reason) = choice.finish_reason {
                    if !reason.is_empty() {
                        finish_reason = Some(reason.clone());
                    }
                }
                if let Some(ref delta) = choice.delta {
                    if let Some(ref content) = delta.content {
                        full_content.push_str(content);
                    }
                    for tc in &delta.tool_calls {
                        if !tool_call_index_in_bounds(tc.index) {
                            tracing::warn!(
                                "Ignoring tool call delta with out-of-range index {}",
                                tc.index
                            );
                            continue;
                        }
                        if tc.index >= tool_call_builders.len() {
                            tool_call_builders.resize_with(tc.index + 1, || QwenToolCall {
                                id: String::new(),
                                r#type: "function".to_string(),
                                function: QwenFunctionCall {
                                    name: String::new(),
                                    arguments: String::new(),
                                },
                            });
                        }
                        let builder = &mut tool_call_builders[tc.index];
                        if let Some(ref id) = tc.id {
                            builder.id.clone_from(id);
                        }
                        if let Some(ref func) = tc.function {
                            if let Some(ref name) = func.name {
                                builder.function.name.clone_from(name);
                            }
                            if let Some(ref args) = func.arguments {
                                builder.function.arguments.push_str(args);
                            }
                        }
                    }
                }
            }
        }

        // Drop tool-call fragments that never received an id/name (truncated).
        let assembled_tool_calls: Vec<QwenToolCall> = tool_call_builders
            .into_iter()
            .filter(|tc| !tc.id.is_empty() && !tc.function.name.is_empty())
            .collect();

        // Reuse the shared parser so embedded (Hermes/native) and OpenAI-style
        // tool calls are handled exactly as in the non-streaming path.
        let synthetic = QwenResponse {
            id: response_id.unwrap_or_else(|| format!("qwen-stream-{}", uuid::Uuid::new_v4())),
            model: stream_model.unwrap_or_else(|| qwen_request.model.clone()),
            choices: vec![QwenChoice {
                index: 0,
                message: QwenMessage {
                    role: "assistant".to_string(),
                    content: Some(full_content),
                    tool_calls: if assembled_tool_calls.is_empty() {
                        None
                    } else {
                        Some(assembled_tool_calls)
                    },
                    tool_call_id: None,
                },
                finish_reason,
            }],
            usage: stream_usage.unwrap_or(QwenUsage {
                prompt_tokens: 0,
                completion_tokens: 0,
            }),
        };
        let llm_response = self.from_qwen_response(synthetic, &known_tools);

        Ok(Box::pin(futures::stream::iter(
            llm_response_to_stream_events(llm_response)
                .into_iter()
                .map(Ok),
        )))
    }

    fn supports_streaming(&self) -> bool {
        true
    }

    fn supports_tools(&self) -> bool {
        true
    }

    fn vision(&self, model: &str) -> Cap {
        self.images.vision_or(if self.is_dashscope() {
            super::vision::qwen_vision(model)
        } else {
            self.described.get(model).vision
        })
    }

    async fn describe_model(&self, model: &str) {
        if self.is_dashscope() {
            return;
        }
        let Ok(endpoint) = reqwest::Url::parse(&self.base_url) else {
            return;
        };
        let key = (self.api_key != "not-needed").then_some(self.api_key.as_str());
        // The trait's answer, by address; the inherent one is about the key.
        let local = Provider::is_local(self);
        let found =
            super::vision::detect_compatible(&self.client, &endpoint, key, model, local).await;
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
        "qwen"
    }

    /// A `base_url` on this machine or a private network (vLLM, LM Studio);
    /// DashScope is not local.
    fn is_local(&self) -> bool {
        reqwest::Url::parse(&self.base_url)
            .is_ok_and(|url| super::openai_compatible::endpoint_is_local(&url))
    }

    fn default_model(&self) -> &str {
        self.custom_default_model.as_deref().unwrap_or("qwen3-8b")
    }

    fn supported_models(&self) -> Vec<String> {
        vec![
            // Qwen3-Coder-Next and Qwen3.6 (256K context)
            "qwen3-coder-next".to_string(),
            "qwen3.6-27b".to_string(),
            // Qwen3 models
            "qwen3-235b-a22b".to_string(),
            "qwen3-32b".to_string(),
            "qwen3-14b".to_string(),
            "qwen3-8b".to_string(),
            // Qwen2.5 Coder models
            "qwen2.5-coder-32b-instruct".to_string(),
            "qwen2.5-coder-14b-instruct".to_string(),
            "qwen2.5-coder-7b-instruct".to_string(),
            // Qwen2.5 base models
            "qwen2.5-72b-instruct".to_string(),
            "qwen2.5-32b-instruct".to_string(),
            "qwen2.5-14b-instruct".to_string(),
            "qwen2.5-7b-instruct".to_string(),
            // Qwen Max (DashScope)
            "qwen-max".to_string(),
            "qwen-plus".to_string(),
            "qwen-turbo".to_string(),
        ]
    }

    fn validate_model(&self, model: &str) -> bool {
        // Accept any model for local deployments
        if self.is_local() {
            return true;
        }
        self.supported_models().contains(&model.to_string()) || model.starts_with("qwen")
    }

    fn context_window(&self, model: &str) -> Option<u32> {
        match model {
            // Qwen3-Coder-Next and Qwen3.6 (256K native context)
            "qwen3-coder-next" => Some(262_144),
            "qwen3.6-27b" => Some(262_144),
            // Qwen3 models
            "qwen3-235b-a22b" => Some(131_072),
            "qwen3-32b" => Some(131_072),
            "qwen3-14b" => Some(131_072),
            "qwen3-8b" => Some(131_072),
            // Qwen2.5 Coder models
            "qwen2.5-coder-32b-instruct" => Some(131_072),
            "qwen2.5-coder-14b-instruct" => Some(131_072),
            "qwen2.5-coder-7b-instruct" => Some(131_072),
            // Qwen2.5 base models
            "qwen2.5-72b-instruct" => Some(131_072),
            "qwen2.5-32b-instruct" => Some(131_072),
            "qwen2.5-14b-instruct" => Some(131_072),
            "qwen2.5-7b-instruct" => Some(131_072),
            // DashScope models
            "qwen-max" => Some(32_768),
            "qwen-plus" => Some(131_072),
            "qwen-turbo" => Some(131_072),
            // Local OpenAI-compatible servers commonly run with an 8K
            // context unless explicitly configured otherwise. Keep the
            // local fallback conservative so the agent's prompt-aware
            // completion budget does not overrun vLLM's limit.
            _ if self.is_local() => Some(8_192),
            _ => Some(32_768), // Conservative cloud default
        }
    }

    fn calculate_cost(&self, model: &str, input_tokens: u32, output_tokens: u32) -> f64 {
        // DashScope pricing (as of 2025) in USD per million tokens
        // Local models have no cost
        if self.is_local() {
            return 0.0;
        }

        let (input_cost, output_cost) = match model {
            "qwen-max" => (2.4, 9.6),   // Premium tier
            "qwen-plus" => (0.8, 2.0),  // Standard tier
            "qwen-turbo" => (0.3, 0.6), // Economy tier
            _ => {
                // Unknown cloud model (e.g. newer SKUs like qwen3-coder-next /
                // qwen3.6-27b that `supported_models()` lists but this table
                // hasn't been updated for) - log it so a silently-$0 cost on
                // a real paid endpoint is discoverable instead of invisible.
                tracing::warn!(
                    "Unknown Qwen cloud model '{}' for cost calculation - recording $0.00",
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

/// Convert an assembled [`LLMResponse`] into the ordered [`StreamEvent`]
/// sequence a consumer expects: `MessageStart`, one content block per
/// response block (text/thinking streamed as deltas, tool use as start/stop),
/// then `MessageDelta` (stop reason + usage) and the terminal `MessageStop`.
///
/// Used by the buffered Qwen streaming path so that tool calls parsed from the
/// full response are surfaced as real `ToolUse` blocks instead of being lost.
fn llm_response_to_stream_events(response: LLMResponse) -> Vec<StreamEvent> {
    let mut events = vec![StreamEvent::MessageStart {
        message: StreamMessage {
            id: response.id.clone(),
            model: response.model.clone(),
            role: Role::Assistant,
            usage: TokenUsage {
                input_tokens: 0,
                output_tokens: 0,
            },
        },
    }];

    let mut index = 0usize;
    for block in &response.content {
        match block {
            ContentBlock::Text { text } => {
                events.push(StreamEvent::ContentBlockStart {
                    index,
                    content_block: ContentBlock::Text {
                        text: String::new(),
                    },
                });
                if !text.is_empty() {
                    events.push(StreamEvent::ContentBlockDelta {
                        index,
                        delta: ContentDelta::TextDelta { text: text.clone() },
                    });
                }
                events.push(StreamEvent::ContentBlockStop { index });
                index += 1;
            }
            ContentBlock::Thinking { thinking } => {
                events.push(StreamEvent::ContentBlockStart {
                    index,
                    content_block: ContentBlock::Thinking {
                        thinking: String::new(),
                    },
                });
                if !thinking.is_empty() {
                    events.push(StreamEvent::ContentBlockDelta {
                        index,
                        delta: ContentDelta::ThinkingDelta {
                            thinking: thinking.clone(),
                        },
                    });
                }
                events.push(StreamEvent::ContentBlockStop { index });
                index += 1;
            }
            other => {
                // ToolUse / other blocks carry their full payload up front.
                events.push(StreamEvent::ContentBlockStart {
                    index,
                    content_block: other.clone(),
                });
                events.push(StreamEvent::ContentBlockStop { index });
                index += 1;
            }
        }
    }

    events.push(StreamEvent::MessageDelta {
        delta: MessageDelta {
            stop_reason: response.stop_reason,
            stop_sequence: None,
        },
        usage: response.usage,
        perf_metrics: None,
    });
    events.push(StreamEvent::MessageStop);

    events
}

// ============================================================================
// Qwen API Types (OpenAI-compatible)
// ============================================================================

#[derive(Debug, Clone, Serialize)]
struct QwenRequest {
    model: String,
    messages: Vec<QwenRequestMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_p: Option<f32>,
    /// vLLM/LM Studio extension (not part of the OpenAI schema); only sent
    /// to local deployments unless explicitly configured.
    #[serde(skip_serializing_if = "Option::is_none")]
    top_k: Option<u32>,
    /// vLLM/LM Studio extension (not part of the OpenAI schema); only sent
    /// to local deployments unless explicitly configured.
    #[serde(skip_serializing_if = "Option::is_none")]
    repetition_penalty: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<QwenTool>>,
}

#[derive(Debug, Clone, Serialize)]
struct QwenRequestMessage {
    role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<MessageContent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_calls: Option<Vec<QwenToolCall>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_call_id: Option<String>,
}

/// A message of a reply.
#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
struct QwenMessage {
    role: String,
    content: Option<String>,
    tool_calls: Option<Vec<QwenToolCall>>,
    tool_call_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct QwenToolCall {
    id: String,
    r#type: String,
    function: QwenFunctionCall,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct QwenFunctionCall {
    name: String,
    arguments: String,
}

#[derive(Debug, Clone, Serialize)]
struct QwenTool {
    r#type: String,
    function: QwenFunction,
}

#[derive(Debug, Clone, Serialize)]
struct QwenFunction {
    name: String,
    description: String,
    parameters: serde_json::Value,
}

#[derive(Debug, Clone, Deserialize)]
struct QwenResponse {
    id: String,
    model: String,
    choices: Vec<QwenChoice>,
    usage: QwenUsage,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
struct QwenChoice {
    index: u32,
    message: QwenMessage,
    finish_reason: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct QwenUsage {
    prompt_tokens: u32,
    completion_tokens: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
struct QwenStreamChunk {
    id: String,
    #[serde(default)]
    model: Option<String>,
    choices: Vec<QwenStreamChoice>,
    /// Present only on the final chunk when the server includes usage.
    #[serde(default)]
    usage: Option<QwenUsage>,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
struct QwenStreamChoice {
    index: u32,
    delta: Option<QwenMessageDelta>,
    finish_reason: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
struct QwenMessageDelta {
    role: Option<String>,
    content: Option<String>,
    /// OpenAI-style streamed tool-call fragments (DashScope with the OpenAI
    /// tool parser). Accumulated by index across chunks.
    #[serde(default)]
    tool_calls: Vec<QwenToolCallDelta>,
}

/// A single fragment of an OpenAI-style streamed tool call. Fields arrive
/// incrementally across SSE chunks and are assembled by `index`.
#[derive(Debug, Clone, Deserialize)]
struct QwenToolCallDelta {
    #[serde(default)]
    index: usize,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    function: Option<QwenFunctionCallDelta>,
}

#[derive(Debug, Clone, Deserialize)]
struct QwenFunctionCallDelta {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    arguments: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct QwenErrorResponse {
    error: QwenError,
}

#[derive(Debug, Clone, Deserialize)]
struct QwenError {
    message: String,
    #[serde(rename = "type")]
    error_type: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::stream::StreamExt;

    /// A local deployment counts as local, so a cloud `[fallback]` is
    /// announced (FR-14); DashScope does not.
    #[test]
    fn a_local_base_url_is_local() {
        assert!(QwenProvider::local("http://localhost:8000/v1/chat/completions".into()).is_local());
        assert!(
            QwenProvider::local("http://192.168.1.9:8000/v1/chat/completions".into()).is_local()
        );
        assert!(!QwenProvider::dashscope_intl(format!("{}-{}", "test", "key")).is_local());
    }

    #[test]
    fn find_after_ignores_a_match_before_start() {
        // A stray "b" before `start` must not be returned - this is the
        // exact bug shape that hit two of the four call sites this helper
        // replaces.
        let haystack = "b...a...b";
        let start = haystack.find('a').unwrap();
        assert_eq!(find_after(haystack, start, "b"), Some(8));
    }

    #[test]
    fn find_after_returns_none_when_nothing_matches_after_start() {
        let haystack = "b...a";
        let start = haystack.find('a').unwrap();
        assert_eq!(find_after(haystack, start, "b"), None);
    }

    #[test]
    fn find_after_returns_an_absolute_offset_not_a_relative_one() {
        let haystack = "xxxxSTARTyyyEND";
        let start = haystack.find("START").unwrap();
        let end = find_after(haystack, start, "END").unwrap();
        assert_eq!(&haystack[end..], "END");
    }

    /// Build the synthetic `QwenResponse` the buffered streaming path assembles
    /// from accumulated `delta.content`, then reuse the shared parser + event
    /// conversion — exactly the chain `stream()` runs after draining the SSE
    /// body. Returns the emitted stream events.
    fn stream_events_from_buffered_content(
        provider: &QwenProvider,
        content: &str,
        known_tools: &[String],
    ) -> Vec<StreamEvent> {
        let synthetic = QwenResponse {
            id: "qwen-stream-test".to_string(),
            model: "qwen3-8b".to_string(),
            choices: vec![QwenChoice {
                index: 0,
                message: QwenMessage {
                    role: "assistant".to_string(),
                    content: Some(content.to_string()),
                    tool_calls: None,
                    tool_call_id: None,
                },
                finish_reason: Some("stop".to_string()),
            }],
            usage: QwenUsage {
                prompt_tokens: 5,
                completion_tokens: 10,
            },
        };
        let llm_response = provider.from_qwen_response(synthetic, known_tools);
        llm_response_to_stream_events(llm_response)
    }

    /// Regression: a Hermes `<tool_call>` block that arrives over the streaming
    /// path must be surfaced as a real `ToolUse` block, not dropped as text.
    #[test]
    fn streaming_assembles_hermes_tool_call_from_buffered_text() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());
        let content = "Let me read that.\n\
             <tool_call>\n{\"name\": \"read_file\", \"arguments\": {\"path\": \"src/main.rs\"}}\n</tool_call>";

        let events = stream_events_from_buffered_content(&provider, content, &[]);

        let tool = events.iter().find_map(|e| match e {
            StreamEvent::ContentBlockStart {
                content_block: ContentBlock::ToolUse { name, input, .. },
                ..
            } => Some((name.clone(), input.clone())),
            _ => None,
        });
        let (name, input) = tool.expect("streamed Hermes tool call must become a ToolUse block");
        assert_eq!(name, "read_file");
        assert_eq!(input, serde_json::json!({"path": "src/main.rs"}));

        // The terminal stop reason must reflect the tool call.
        let stop = events.iter().find_map(|e| match e {
            StreamEvent::MessageDelta { delta, .. } => delta.stop_reason.clone(),
            _ => None,
        });
        assert_eq!(stop, Some(StopReason::ToolUse));
    }

    /// Plain streamed text (no tool call) must still round-trip as a text block.
    #[test]
    fn streaming_plain_text_roundtrips_without_tool_calls() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());
        let events = stream_events_from_buffered_content(&provider, "Hello there!", &[]);

        let text: String = events
            .iter()
            .filter_map(|e| match e {
                StreamEvent::ContentBlockDelta {
                    delta: ContentDelta::TextDelta { text },
                    ..
                } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(text, "Hello there!");
        assert!(!events.iter().any(|e| matches!(
            e,
            StreamEvent::ContentBlockStart {
                content_block: ContentBlock::ToolUse { .. },
                ..
            }
        )));
    }

    /// Spin up a one-shot local HTTP server that replies to the first request
    /// it receives with a fixed SSE body, then closes. Mirrors the raw-TCP
    /// mocking technique used in `ollama_models::tests::mock_server`, so no
    /// extra HTTP-mocking dependency is needed here.
    async fn mock_sse_server(body: String) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock server");
        let addr = listener.local_addr().expect("mock server addr");

        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.expect("accept request");

            let mut request = Vec::new();
            let mut buf = [0u8; 1024];
            loop {
                let n = socket.read(&mut buf).await.expect("read request");
                if n == 0 {
                    break;
                }
                request.extend_from_slice(&buf[..n]);
                if request.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }

            let response = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            socket
                .write_all(response.as_bytes())
                .await
                .expect("write response");
        });

        format!("http://{addr}")
    }

    /// Regression: `stream()` itself (not just the buffered-content helper)
    /// must assemble OpenAI-style `tool_calls` deltas — split across multiple
    /// SSE chunks and indexed out of order with the id/name in one fragment
    /// and the arguments in another — into a single `ToolUse` block, and
    /// carry through the model, finish reason, and usage from later chunks.
    #[tokio::test]
    async fn stream_assembles_openai_style_tool_call_across_sse_chunks() {
        let body = concat!(
            "data: {\"id\":\"chatcmpl-1\",\"model\":\"qwen3-8b\",\"choices\":[{\"index\":0,\"delta\":{\"role\":\"assistant\",\"content\":\"\"}}]}\n\n",
            "data: {\"id\":\"chatcmpl-1\",\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_1\",\"function\":{\"name\":\"read_file\",\"arguments\":\"{\\\"path\\\":\"}}]}}]}\n\n",
            "data: {\"id\":\"chatcmpl-1\",\"choices\":[{\"index\":0,\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"\\\"src/main.rs\\\"}\"}}]}}]}\n\n",
            "data: {\"id\":\"chatcmpl-1\",\"choices\":[{\"index\":0,\"finish_reason\":\"tool_calls\"}],\"usage\":{\"prompt_tokens\":7,\"completion_tokens\":12}}\n\n",
            "data: [DONE]\n\n",
        )
        .to_string();
        let host = mock_sse_server(body).await;

        let provider = QwenProvider::local(host);
        let request = LLMRequest::new("qwen3-8b", vec![Message::user("read src/main.rs")]);
        let events: Vec<StreamEvent> = provider
            .stream(request)
            .await
            .expect("stream() succeeds")
            .map(|e| e.expect("stream event is Ok"))
            .collect()
            .await;

        let tool = events
            .iter()
            .find_map(|e| match e {
                StreamEvent::ContentBlockStart {
                    content_block: ContentBlock::ToolUse { name, input, .. },
                    ..
                } => Some((name.clone(), input.clone())),
                _ => None,
            })
            .expect("assembled tool call must surface as a ToolUse block");
        assert_eq!(tool.0, "read_file");
        assert_eq!(tool.1, serde_json::json!({"path": "src/main.rs"}));

        let usage = events
            .iter()
            .find_map(|e| match e {
                StreamEvent::MessageDelta { usage, .. } => Some(*usage),
                _ => None,
            })
            .expect("usage must be present in the terminal MessageDelta");
        assert_eq!(usage.input_tokens, 7);
        assert_eq!(usage.output_tokens, 12);
    }

    /// A malformed SSE data line must be logged and skipped rather than
    /// aborting the stream — subsequent valid chunks still get processed.
    #[tokio::test]
    async fn stream_skips_malformed_sse_chunk_and_continues() {
        let body = concat!(
            "data: {this is not valid json}\n\n",
            "data: {\"id\":\"chatcmpl-2\",\"model\":\"qwen3-8b\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"Hello there!\"},\"finish_reason\":\"stop\"}]}\n\n",
            "data: [DONE]\n\n",
        )
        .to_string();
        let host = mock_sse_server(body).await;

        let provider = QwenProvider::local(host);
        let request = LLMRequest::new("qwen3-8b", vec![Message::user("hi")]);
        let events: Vec<StreamEvent> = provider
            .stream(request)
            .await
            .expect("stream() succeeds despite a malformed chunk")
            .map(|e| e.expect("stream event is Ok"))
            .collect()
            .await;

        let text: String = events
            .iter()
            .filter_map(|e| match e {
                StreamEvent::ContentBlockDelta {
                    delta: ContentDelta::TextDelta { text },
                    ..
                } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(text, "Hello there!");
    }

    #[test]
    fn test_qwen_provider_creation() {
        let provider = QwenProvider::dashscope_intl("test-key".to_string());
        assert_eq!(provider.name(), "qwen");
        assert_eq!(provider.base_url, DASHSCOPE_INTL_URL);
    }

    #[test]
    fn test_local_provider_creation() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());
        assert_eq!(provider.api_key, "not-needed");
        assert_eq!(provider.tool_parser, ToolCallParser::Hermes);
    }

    #[test]
    fn test_tool_parser_configuration() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string())
            .with_tool_parser(ToolCallParser::OpenAI);
        assert_eq!(provider.tool_parser, ToolCallParser::OpenAI);
    }

    #[test]
    fn test_thinking_mode_configuration() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string())
            .with_thinking(true)
            .with_thinking_budget(5000);
        assert!(provider.thinking_config.enabled);
        assert_eq!(provider.thinking_config.budget_tokens, Some(5000));
    }

    #[test]
    fn test_hermes_tool_call_parsing() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());

        let text = r#"I'll help you read that file.
<tool_call>
{"name": "read_file", "arguments": {"path": "/home/user/test.txt"}}
</tool_call>"#;

        let calls = provider.parse_hermes_tool_calls(text);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].1, "read_file");
        assert_eq!(calls[0].2["path"], "/home/user/test.txt");
    }

    #[test]
    fn test_multiple_hermes_tool_calls() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());

        let text = r#"Let me read and then write.
<tool_call>
{"name": "read_file", "arguments": {"path": "input.txt"}}
</tool_call>
<tool_call>
{"name": "write_file", "arguments": {"path": "output.txt", "content": "done"}}
</tool_call>"#;

        let calls = provider.parse_hermes_tool_calls(text);
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].1, "read_file");
        assert_eq!(calls[1].1, "write_file");
    }

    /// Malformed JSON inside an otherwise well-formed `<tool_call>` pair must
    /// not panic, and must not be mistaken for a valid call.
    #[test]
    fn test_hermes_malformed_json_is_skipped_without_panicking() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());

        let text = r#"I'll read that file.
<tool_call>
{"name": "read_file", "arguments": {path: unquoted}}
</tool_call>"#;

        let calls = provider.parse_hermes_tool_calls(text);
        assert!(calls.is_empty());
    }

    /// JSON that parses but is missing `name`/`arguments` must also be
    /// skipped rather than crashing or fabricating a call.
    #[test]
    fn test_hermes_json_missing_required_fields_is_skipped() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());

        let text = r#"<tool_call>
{"foo": "bar"}
</tool_call>"#;

        let calls = provider.parse_hermes_tool_calls(text);
        assert!(calls.is_empty());
    }

    /// Regression: a response cut off mid-argument by `max_tokens` (finish_reason
    /// "length") leaves a `<tool_call>` opening tag with no closing tag. Before
    /// this fix, `from_qwen_response` would leave that dangling, truncated JSON
    /// fragment in the displayed text verbatim. An earlier, complete tool call in
    /// the same response must still be parsed correctly, and the truncated
    /// fragment must never reach the displayed text.
    #[test]
    fn test_from_qwen_response_drops_truncated_trailing_hermes_tag_from_display() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());

        let content = "First I'll read the file.\n\
             <tool_call>\n{\"name\": \"read_file\", \"arguments\": {\"path\": \"src/main.rs\"}}\n</tool_call>\n\
             Now let me write the result.\n\
             <tool_call>\n{\"name\": \"write_file\", \"arguments\": {\"path\": \"out.txt\", \"content\": \"a very long argument that got cut off mid-stream because max_tokens was reached before the closing tag could be emitted";

        let response = QwenResponse {
            id: "qwen-truncated-test".to_string(),
            model: "qwen3-8b".to_string(),
            choices: vec![QwenChoice {
                index: 0,
                message: QwenMessage {
                    role: "assistant".to_string(),
                    content: Some(content.to_string()),
                    tool_calls: None,
                    tool_call_id: None,
                },
                finish_reason: Some("length".to_string()),
            }],
            usage: QwenUsage {
                prompt_tokens: 5,
                completion_tokens: 10,
            },
        };

        let known_tools = vec!["read_file".to_string(), "write_file".to_string()];
        let llm_response = provider.from_qwen_response(response, &known_tools);

        // The earlier, complete tool call must still be recognized.
        let names: Vec<String> = llm_response
            .content
            .iter()
            .filter_map(|b| match b {
                ContentBlock::ToolUse { name, .. } => Some(name.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(names, vec!["read_file"]);

        // No raw tag markup or truncated JSON fragment may leak into the
        // displayed text.
        for block in &llm_response.content {
            if let ContentBlock::Text { text } = block {
                assert!(
                    !text.contains("<tool_call>"),
                    "truncated tool_call tag leaked into displayed text: {text:?}"
                );
                assert!(
                    !text.contains("write_file"),
                    "truncated tool call's raw JSON leaked into displayed text: {text:?}"
                );
            }
        }
    }

    /// Regression: the display-text cleanup loop searched for `</tool_call>`
    /// across the *whole* remaining string instead of only after the
    /// matching `<tool_call>`. A stray `</tool_call>` preceding the real
    /// opening tag made `end < start`, so the removal re-included (and
    /// duplicated) the `<tool_call>` tag on every iteration instead of
    /// consuming it - the string grew without bound and the loop never
    /// terminated. This test would hang forever before the fix.
    #[test]
    fn test_from_qwen_response_stray_closing_tag_before_real_call_does_not_loop_forever() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());

        let content = "As discussed, a stray </tool_call> can show up in text. \
             Now the real one:\n\
             <tool_call>\n{\"name\": \"read_file\", \"arguments\": {\"path\": \"src/main.rs\"}}\n</tool_call>\n\
             All done.";

        let response = QwenResponse {
            id: "qwen-stray-close-tag-test".to_string(),
            model: "qwen3-8b".to_string(),
            choices: vec![QwenChoice {
                index: 0,
                message: QwenMessage {
                    role: "assistant".to_string(),
                    content: Some(content.to_string()),
                    tool_calls: None,
                    tool_call_id: None,
                },
                finish_reason: Some("stop".to_string()),
            }],
            usage: QwenUsage {
                prompt_tokens: 5,
                completion_tokens: 10,
            },
        };

        let known_tools = vec!["read_file".to_string()];
        let llm_response = provider.from_qwen_response(response, &known_tools);

        let names: Vec<String> = llm_response
            .content
            .iter()
            .filter_map(|b| match b {
                ContentBlock::ToolUse { name, .. } => Some(name.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(names, vec!["read_file"]);
    }

    #[test]
    fn test_thinking_extraction() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string())
            .with_thinking(true);

        let text = r#"<think>
The user wants me to analyze this code. Let me think about the best approach...
</think>
Here's my analysis of the code."#;

        let (thinking, remaining) = provider.extract_thinking(text);
        assert!(thinking.is_some());
        assert!(thinking.unwrap().contains("analyze this code"));
        assert!(remaining.contains("Here's my analysis"));
        assert!(!remaining.contains("<think>"));
    }

    /// Regression: a stray `</think>` preceding the real `<think>` (e.g. the
    /// model discusses the tag syntax before opening one) used to panic by
    /// slicing `text[start + 7..end]` with `end < start`, because the
    /// closing tag was searched for across the whole string instead of only
    /// after the opening tag.
    #[test]
    fn test_thinking_extraction_out_of_order_tags_does_not_panic() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string())
            .with_thinking(true);

        let text =
            "Explaining tags: first </think> comes up, then <think>real thought</think> follows.";

        let (thinking, remaining) = provider.extract_thinking(text);
        assert_eq!(thinking, Some("real thought".to_string()));
        assert!(!remaining.contains("<think>"));
    }

    #[test]
    fn test_supported_models() {
        let provider = QwenProvider::dashscope_intl("test-key".to_string());
        let models = provider.supported_models();
        assert!(models.contains(&"qwen3-8b".to_string()));
        assert!(models.contains(&"qwen2.5-coder-14b-instruct".to_string()));
        assert!(models.contains(&"qwen-max".to_string()));
        assert!(models.contains(&"qwen3-coder-next".to_string()));
        assert!(models.contains(&"qwen3.6-27b".to_string()));
    }

    #[test]
    fn test_context_window() {
        let provider = QwenProvider::dashscope_intl("test-key".to_string());
        assert_eq!(provider.context_window("qwen3-8b"), Some(131_072));
        assert_eq!(provider.context_window("qwen-max"), Some(32_768));
        assert_eq!(provider.context_window("qwen3-coder-next"), Some(262_144));
        assert_eq!(provider.context_window("qwen3.6-27b"), Some(262_144));
    }

    #[test]
    fn test_calculate_cost_local() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());
        let cost = provider.calculate_cost("qwen3-8b", 1000, 1000);
        assert_eq!(cost, 0.0); // Local models are free
    }

    #[test]
    fn test_calculate_cost_cloud() {
        let provider = QwenProvider::dashscope_intl("test-key".to_string());
        let cost = provider.calculate_cost("qwen-turbo", 1_000_000, 1_000_000);
        // (1M * 0.3) + (1M * 0.6) = 0.3 + 0.6 = 0.9
        assert!((cost - 0.9).abs() < 0.01);
    }

    #[test]
    fn test_calculate_cost_unknown_cloud_model_returns_zero() {
        let provider = QwenProvider::dashscope_intl("test-key".to_string());
        assert_eq!(provider.calculate_cost("qwen3-coder-next", 1000, 1000), 0.0);
    }

    #[test]
    fn test_tool_call_index_in_bounds() {
        assert!(tool_call_index_in_bounds(0));
        assert!(tool_call_index_in_bounds(MAX_TOOL_CALL_INDEX));
        assert!(!tool_call_index_in_bounds(MAX_TOOL_CALL_INDEX + 1));
        assert!(!tool_call_index_in_bounds(500_000_000));
    }

    #[test]
    fn test_custom_default_model() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string())
            .with_default_model("qwen2.5-coder-14b-instruct".to_string());
        assert_eq!(provider.default_model(), "qwen2.5-coder-14b-instruct");
    }

    /// Qwen2.5-Coder deployed locally must get the documented Qwen2.5
    /// defaults (top_p=0.8, repetition_penalty=1.05, no top_k) when the
    /// caller and config leave sampling unset.
    #[test]
    fn test_sampling_defaults_qwen25_coder_local() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());
        let request = LLMRequest::new("qwen2.5-coder-7b-instruct", vec![Message::user("hello")]);

        let qwen_request = provider.to_qwen_request(request).unwrap();
        assert_eq!(qwen_request.top_p, Some(0.8));
        assert_eq!(qwen_request.top_k, None);
        assert_eq!(qwen_request.repetition_penalty, Some(1.05));
    }

    /// Notes about the files a tool used ride in the tool-result message as a
    /// text block; they must reach the model after the tool results.
    #[test]
    fn test_text_sent_with_tool_results_follows_them() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());
        let request = LLMRequest::new(
            "qwen2.5-coder-7b-instruct",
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

        let qwen_request = provider.to_qwen_request(request).unwrap();
        let last = qwen_request.messages.last().expect("messages");
        assert_eq!(last.role, "user");
        assert!(last.content.as_ref().unwrap().text().contains("note"));
        let n = qwen_request.messages.len();
        assert!(n >= 2, "the tool result comes first");
    }

    /// Qwen3 non-thinking gets top_p=0.8/top_k=20 and no repetition penalty
    /// (Qwen explicitly does not recommend one for Qwen3).
    #[test]
    fn test_sampling_defaults_qwen3_non_thinking() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());
        let request = LLMRequest::new("qwen3-8b", vec![Message::user("hello")]);

        let qwen_request = provider.to_qwen_request(request).unwrap();
        assert_eq!(qwen_request.top_p, Some(0.8));
        assert_eq!(qwen_request.top_k, Some(20));
        assert_eq!(qwen_request.repetition_penalty, None);
    }

    /// Qwen3 thinking mode uses the higher top_p=0.95 Qwen recommends.
    #[test]
    fn test_sampling_defaults_qwen3_thinking() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string())
            .with_thinking(true);
        let request = LLMRequest::new("qwen3-32b", vec![Message::user("hello")]);

        let qwen_request = provider.to_qwen_request(request).unwrap();
        assert_eq!(qwen_request.top_p, Some(0.95));
        assert_eq!(qwen_request.top_k, Some(20));
    }

    /// DashScope (cloud) must still get the safe, standard top_p default,
    /// but never the vLLM-only top_k/repetition_penalty extensions unless
    /// the user explicitly configured them.
    #[test]
    fn test_sampling_defaults_dashscope_omits_vendor_extensions() {
        let provider = QwenProvider::dashscope_intl("test-key".to_string());
        let request = LLMRequest::new("qwen-plus", vec![Message::user("hello")]);

        let qwen_request = provider.to_qwen_request(request).unwrap();
        assert_eq!(qwen_request.top_p, Some(0.8));
        assert_eq!(qwen_request.top_k, None);
        assert_eq!(qwen_request.repetition_penalty, None);
    }

    /// Explicit per-request top_p (LLMRequest::with_top_p) always wins over
    /// both provider config and model-family defaults.
    #[test]
    fn test_sampling_explicit_request_top_p_wins() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());
        let request = LLMRequest::new("qwen2.5-coder-7b-instruct", vec![Message::user("hello")])
            .with_top_p(0.42);

        let qwen_request = provider.to_qwen_request(request).unwrap();
        assert_eq!(qwen_request.top_p, Some(0.42));
    }

    /// Explicit provider-level config overrides (e.g. from crustly.toml)
    /// win over the model-family defaults, and top_k/repetition_penalty
    /// overrides are honored even for DashScope if the user set them.
    #[test]
    fn test_sampling_config_override_wins_over_defaults() {
        let provider = QwenProvider::dashscope_intl("test-key".to_string()).with_sampling(
            Some(0.5),
            Some(40),
            Some(1.2),
        );
        let request = LLMRequest::new("qwen-plus", vec![Message::user("hello")]);

        let qwen_request = provider.to_qwen_request(request).unwrap();
        assert_eq!(qwen_request.top_p, Some(0.5));
        assert_eq!(qwen_request.top_k, Some(40));
        assert_eq!(qwen_request.repetition_penalty, Some(1.2));
    }

    #[test]
    fn test_hermes_tools_format() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());

        let tools = vec![Tool {
            name: "read_file".to_string(),
            description: "Read a file from disk".to_string(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "path": {"type": "string"}
                },
                "required": ["path"]
            }),
        }];

        let formatted = provider.format_hermes_tools(&tools);
        assert!(formatted.contains("<tools>"));
        assert!(formatted.contains("</tools>"));
        assert!(formatted.contains("read_file"));
        assert!(formatted.contains("<tool_call>"));
    }

    #[test]
    fn test_native_qwen_parser_configuration() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string())
            .with_tool_parser(ToolCallParser::NativeQwen);
        assert_eq!(provider.tool_parser, ToolCallParser::NativeQwen);
    }

    #[test]
    fn test_native_qwen_tool_call_parsing() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string())
            .with_tool_parser(ToolCallParser::NativeQwen);

        let text = format!(
            "I'll read that file for you.\n{}: read_file\n{}: {{\"path\": \"/home/user/test.txt\"}}",
            FN_NAME, FN_ARGS
        );

        let calls = provider.parse_native_qwen_tool_calls(&text);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].1, "read_file");
        assert_eq!(calls[0].2["path"], "/home/user/test.txt");
    }

    #[test]
    fn test_multiple_native_qwen_tool_calls() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string())
            .with_tool_parser(ToolCallParser::NativeQwen);

        let text = format!(
            "Let me read and write.\n{}: read_file\n{}: {{\"path\": \"input.txt\"}}\n{}: write_file\n{}: {{\"path\": \"output.txt\", \"content\": \"done\"}}",
            FN_NAME, FN_ARGS, FN_NAME, FN_ARGS
        );

        let calls = provider.parse_native_qwen_tool_calls(&text);
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].1, "read_file");
        assert_eq!(calls[1].1, "write_file");
    }

    #[test]
    fn test_native_qwen_tools_format() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string())
            .with_tool_parser(ToolCallParser::NativeQwen);

        let tools = vec![Tool {
            name: "bash".to_string(),
            description: "Execute shell commands".to_string(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "command": {"type": "string"}
                },
                "required": ["command"]
            }),
        }];

        let formatted = provider.format_native_qwen_tools(&tools);
        assert!(formatted.contains("<tool_info>"));
        assert!(formatted.contains("</tool_info>"));
        assert!(formatted.contains("bash"));
        assert!(formatted.contains(FN_NAME));
        assert!(formatted.contains(FN_ARGS));
    }

    #[test]
    fn test_native_qwen_result_format() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string())
            .with_tool_parser(ToolCallParser::NativeQwen);

        let result = provider.format_native_qwen_result("File content here");
        assert!(result.contains(FN_RESULT));
        assert!(result.contains(FN_EXIT));
        assert!(result.contains("File content here"));
    }

    #[test]
    fn test_clean_incomplete_markers() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string())
            .with_tool_parser(ToolCallParser::NativeQwen);

        // Test with incomplete marker at end
        let text = "Some text ✿FUN";
        let cleaned = provider.clean_incomplete_markers(text);
        assert_eq!(cleaned, "Some text ");

        // Test with complete text
        let text = "Complete text";
        let cleaned = provider.clean_incomplete_markers(text);
        assert_eq!(cleaned, "Complete text");
    }

    /// Qwen2.5-Coder frequently skips the Hermes `<tool_call>` wrapper and
    /// emits a bare JSON object shaped like a function call instead.
    #[test]
    fn test_fallback_parses_bare_json_tool_call() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());

        let text = r#"I'll read that file for you.
{"name": "read_file", "arguments": {"path": "/home/user/test.txt"}}"#;
        let known_tools = vec!["read_file".to_string()];

        let (calls, clean_text) = provider.parse_fallback_tool_calls(text, &known_tools);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].1, "read_file");
        assert_eq!(calls[0].2["path"], "/home/user/test.txt");
        assert!(!clean_text.contains("read_file"));
    }

    /// Regression: JSON shaped exactly like a tool call but whose "name"
    /// isn't among the tools offered in the request must NOT be treated as
    /// a tool call — e.g. an illustrative example the model prints while
    /// explaining something.
    #[test]
    fn test_fallback_rejects_unregistered_tool_name() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());

        let text = r#"A payload for this event looks like {"name": "page_view", "arguments": {"url": "/home"}}."#;
        let known_tools = vec!["read_file".to_string(), "list_files".to_string()];

        let (calls, clean_text) = provider.parse_fallback_tool_calls(text, &known_tools);
        assert!(calls.is_empty());
        assert_eq!(clean_text, text);
    }

    /// Qwen2.5-Coder sometimes wraps the JSON tool call in a ```json fence
    /// instead of `<tool_call>` tags.
    #[test]
    fn test_fallback_parses_fenced_json_tool_call() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());

        let text = "Let me check that.\n```json\n{\"name\": \"list_files\", \"arguments\": {\"dir\": \"src\"}}\n```";
        let known_tools = vec!["list_files".to_string()];

        let (calls, clean_text) = provider.parse_fallback_tool_calls(text, &known_tools);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].1, "list_files");
        assert_eq!(calls[0].2["dir"], "src");
        assert!(!clean_text.contains("```"));
    }

    /// A fenced tool call must only have ITS OWN fence markers removed —
    /// an unrelated fenced code block elsewhere in the same reply must be
    /// left intact.
    #[test]
    fn test_fallback_does_not_corrupt_unrelated_fenced_code_block() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());
        let known_tools = vec!["list_files".to_string()];

        let text = "Here's an example:\n```python\nprint(1)\n```\nAlso: {\"name\": \"list_files\", \"arguments\": {\"dir\": \"src\"}}";

        let (calls, clean_text) = provider.parse_fallback_tool_calls(text, &known_tools);
        assert_eq!(calls.len(), 1);
        assert!(
            clean_text.contains("```python\nprint(1)\n```"),
            "unrelated fenced block must survive intact, got: {clean_text:?}"
        );
    }

    /// Ordinary JSON the model prints while explaining code (no "name" +
    /// "arguments" shape) must not be misdetected as a tool call.
    #[test]
    fn test_fallback_ignores_unrelated_json() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());

        let text =
            "Here's an example config:\n```json\n{\"host\": \"localhost\", \"port\": 8000}\n```";

        let (calls, _) = provider.parse_fallback_tool_calls(text, &[]);
        assert!(calls.is_empty());
    }

    /// Regression: `find_json_objects` must not skip past a validly-formed
    /// JSON object nested inside an outer brace pair that itself fails to
    /// parse (e.g. an unquoted key), rather than silently dropping it.
    #[test]
    fn test_find_json_objects_recovers_nested_object_after_failed_outer_parse() {
        let text = r#"Note {oops: {"name": "read_file", "arguments": {"path": "x"}}} end"#;

        let objects = QwenProvider::find_json_objects(text);
        let found = objects
            .iter()
            .any(|(_, _, value)| value.get("name").and_then(|v| v.as_str()) == Some("read_file"));
        assert!(
            found,
            "the validly-formed nested tool-call object must still be found, got: {objects:?}"
        );
    }

    /// End-to-end: a response with no `<tool_call>` tags but a bare JSON
    /// function call must still surface as a `ToolUse` block via
    /// `from_qwen_response`.
    #[test]
    fn test_from_qwen_response_uses_fallback_when_no_hermes_tags() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());

        let response = QwenResponse {
            id: "qwen-fallback-test".to_string(),
            model: "qwen2.5-coder-7b-instruct".to_string(),
            choices: vec![QwenChoice {
                index: 0,
                message: QwenMessage {
                    role: "assistant".to_string(),
                    content: Some(
                        r#"{"name": "read_file", "arguments": {"path": "src/main.rs"}}"#
                            .to_string(),
                    ),
                    tool_calls: None,
                    tool_call_id: None,
                },
                finish_reason: Some("stop".to_string()),
            }],
            usage: QwenUsage {
                prompt_tokens: 5,
                completion_tokens: 10,
            },
        };

        let known_tools = vec!["read_file".to_string()];
        let llm_response = provider.from_qwen_response(response, &known_tools);
        let tool = llm_response.content.iter().find_map(|b| match b {
            ContentBlock::ToolUse { name, input, .. } => Some((name.clone(), input.clone())),
            _ => None,
        });
        let (name, input) = tool.expect("fallback JSON tool call must become a ToolUse block");
        assert_eq!(name, "read_file");
        assert_eq!(input, serde_json::json!({"path": "src/main.rs"}));
        assert_eq!(llm_response.stop_reason, Some(StopReason::ToolUse));
    }

    /// Regression: Qwen2.5-Coder's untrained tool-call format can surface as
    /// bare JSON even when `tool_parser = "openai"` is configured (a
    /// documented local-deployment option) — the OpenAI branch must also
    /// fall back to detecting it, not just the Hermes branch.
    #[test]
    fn test_from_qwen_response_openai_parser_still_detects_fallback_json() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string())
            .with_tool_parser(ToolCallParser::OpenAI);

        let response = QwenResponse {
            id: "qwen-openai-fallback-test".to_string(),
            model: "qwen2.5-coder-7b-instruct".to_string(),
            choices: vec![QwenChoice {
                index: 0,
                message: QwenMessage {
                    role: "assistant".to_string(),
                    content: Some(
                        r#"{"name": "read_file", "arguments": {"path": "src/main.rs"}}"#
                            .to_string(),
                    ),
                    tool_calls: None,
                    tool_call_id: None,
                },
                finish_reason: Some("stop".to_string()),
            }],
            usage: QwenUsage {
                prompt_tokens: 5,
                completion_tokens: 10,
            },
        };

        let known_tools = vec!["read_file".to_string()];
        let llm_response = provider.from_qwen_response(response, &known_tools);
        let tool = llm_response.content.iter().find_map(|b| match b {
            ContentBlock::ToolUse { name, input, .. } => Some((name.clone(), input.clone())),
            _ => None,
        });
        let (name, _) =
            tool.expect("fallback JSON tool call must be detected under the OpenAI parser too");
        assert_eq!(name, "read_file");
    }

    /// Regression: a reply mixing one correctly Hermes-tagged tool call with
    /// a second call emitted as bare JSON (no tags) must surface BOTH calls,
    /// not just the tagged one — Qwen2.5-Coder is inconsistent about using
    /// the tag format even within a single response.
    #[test]
    fn test_from_qwen_response_detects_bare_json_call_mixed_with_hermes_call() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());

        let content = "First I'll read the file.\n\
             <tool_call>\n{\"name\": \"read_file\", \"arguments\": {\"path\": \"src/main.rs\"}}\n</tool_call>\n\
             Then I'll list the directory: {\"name\": \"list_files\", \"arguments\": {\"dir\": \"src\"}}";

        let response = QwenResponse {
            id: "qwen-mixed-format-test".to_string(),
            model: "qwen2.5-coder-7b-instruct".to_string(),
            choices: vec![QwenChoice {
                index: 0,
                message: QwenMessage {
                    role: "assistant".to_string(),
                    content: Some(content.to_string()),
                    tool_calls: None,
                    tool_call_id: None,
                },
                finish_reason: Some("stop".to_string()),
            }],
            usage: QwenUsage {
                prompt_tokens: 5,
                completion_tokens: 10,
            },
        };

        let known_tools = vec!["read_file".to_string(), "list_files".to_string()];
        let llm_response = provider.from_qwen_response(response, &known_tools);
        let names: Vec<String> = llm_response
            .content
            .iter()
            .filter_map(|b| match b {
                ContentBlock::ToolUse { name, .. } => Some(name.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(names, vec!["read_file", "list_files"]);
    }

    /// A model name that doesn't identify a known Qwen family (e.g. a
    /// custom --served-model-name on a local deployment) must not guess
    /// repetition_penalty, since that's specifically discouraged for Qwen3
    /// and we can't tell which family actually applies.
    #[test]
    fn test_sampling_defaults_unrecognized_model_name_is_conservative() {
        let provider = QwenProvider::local("http://localhost:8000/v1/chat/completions".to_string());
        let request = LLMRequest::new("acme-ft-v2", vec![Message::user("hello")]);

        let qwen_request = provider.to_qwen_request(request).unwrap();
        assert_eq!(qwen_request.top_p, Some(0.8));
        assert_eq!(qwen_request.top_k, None);
        assert_eq!(qwen_request.repetition_penalty, None);
    }

    #[test]
    fn test_stop_words_defined() {
        // Verify stop words are correctly defined
        assert_eq!(QWEN_FN_STOP_WORDS.len(), 2);
        assert!(QWEN_FN_STOP_WORDS.contains(&"✿RESULT✿"));
        assert!(QWEN_FN_STOP_WORDS.contains(&"✿RETURN✿"));
    }
}
