//! Error types for LLM providers

use thiserror::Error;

/// Provider error types
#[derive(Debug, Error)]
pub enum ProviderError {
    /// HTTP request failed
    #[error("HTTP request failed: {0}")]
    HttpError(#[from] reqwest::Error),

    /// API returned an error
    #[error("API error ({status}): {message}")]
    ApiError {
        status: u16,
        message: String,
        error_type: Option<String>,
    },

    /// Invalid API key
    #[error("Invalid API key")]
    InvalidApiKey,

    /// Rate limit exceeded
    #[error("Rate limit exceeded: {0}")]
    RateLimitExceeded(String),

    /// Invalid request
    #[error("Invalid request: {0}")]
    InvalidRequest(String),

    /// Model not found
    #[error("Model not found: {0}")]
    ModelNotFound(String),

    /// Context length exceeded
    #[error("Context length exceeded: {0} tokens")]
    ContextLengthExceeded(u32),

    /// Streaming not supported
    #[error("Streaming not supported by this provider")]
    StreamingNotSupported,

    /// Tools not supported
    #[error("Tools not supported by this provider")]
    ToolsNotSupported,

    /// JSON parsing error
    #[error("JSON error: {0}")]
    JsonError(#[from] serde_json::Error),

    /// Streaming error
    #[error("Streaming error: {0}")]
    StreamError(String),

    /// Timeout
    #[error("Request timed out after {0}s")]
    Timeout(u64),

    /// The provider's safety checks declined the request.
    #[error("The model declined this request (safety refusal); rephrase it or use another model")]
    Refused,

    /// Internal error
    #[error("Internal error: {0}")]
    Internal(String),

    /// The reply ended before the server signalled its completion (a
    /// dropped connection, a stream without `[DONE]` or finish reason, an
    /// idle timeout mid-reply). `partial_text` is the visible text received
    /// so far (filled in by the agent, which assembles it); no tool call of
    /// such a reply is ever executed, and the reply is never replayed as a
    /// clean turn.
    #[error("Incomplete response: {reason}")]
    IncompleteResponse {
        reason: String,
        partial_text: String,
    },
}

/// What kind of failure an error is, for messages and policy (spec §8.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCategory {
    Configuration,
    Connection,
    Authentication,
    HostNotAllowed,
    Request,
    Context,
    RateLimited,
    /// 503: the server is busy or loading the model (`Retry-After`).
    RuntimeBusy,
    RuntimeError,
    Protocol,
    IncompleteResponse,
    Timeout,
    Internal,
}

/// `error_type` given to a 403 from a server's Host-header check.
pub const HOST_NOT_ALLOWED: &str = "host_not_allowed";

impl ProviderError {
    /// Check if error is retryable
    pub fn is_retryable(&self) -> bool {
        match self {
            ProviderError::HttpError(_)
            | ProviderError::RateLimitExceeded(_)
            | ProviderError::Timeout(_) => true,
            ProviderError::ApiError { status, .. } if *status >= 500 => true,
            _ => false,
        }
    }

    /// Whether the provider rejected the request because the prompt did not
    /// fit the model's context window. Besides [`Self::ContextLengthExceeded`]
    /// (in-process llama.cpp), recognises the wording of OpenAI-compatible
    /// servers (OpenAI, vLLM, llama.cpp server, LM Studio), Anthropic and
    /// Gemini, which report an overflow as an ordinary API error.
    pub fn is_context_overflow(&self) -> bool {
        match self {
            ProviderError::ContextLengthExceeded(_) => true,
            ProviderError::ApiError { status: 413, .. } => true,
            ProviderError::ApiError {
                message,
                error_type,
                ..
            } => {
                mentions_context_overflow(message)
                    || error_type.as_deref().is_some_and(mentions_context_overflow)
            }
            ProviderError::InvalidRequest(message) => mentions_context_overflow(message),
            _ => false,
        }
    }

    /// The §8.1 category of this error.
    pub fn category(&self) -> ErrorCategory {
        match self {
            ProviderError::HttpError(e) if e.is_timeout() => ErrorCategory::Timeout,
            ProviderError::HttpError(e) if e.is_decode() || e.is_body() => ErrorCategory::Protocol,
            ProviderError::HttpError(e) if e.is_builder() => ErrorCategory::Configuration,
            ProviderError::HttpError(_) => ErrorCategory::Connection,
            ProviderError::ApiError {
                status, error_type, ..
            } => match status {
                401 => ErrorCategory::Authentication,
                403 if error_type.as_deref() == Some(HOST_NOT_ALLOWED) => {
                    ErrorCategory::HostNotAllowed
                }
                403 => ErrorCategory::Authentication,
                408 => ErrorCategory::Timeout,
                413 => ErrorCategory::Context,
                429 => ErrorCategory::RateLimited,
                503 => ErrorCategory::RuntimeBusy,
                500..=599 => ErrorCategory::RuntimeError,
                _ if self.is_context_overflow() => ErrorCategory::Context,
                _ => ErrorCategory::Request,
            },
            ProviderError::InvalidApiKey => ErrorCategory::Configuration,
            ProviderError::RateLimitExceeded(_) => ErrorCategory::RateLimited,
            ProviderError::InvalidRequest(_) if self.is_context_overflow() => {
                ErrorCategory::Context
            }
            ProviderError::InvalidRequest(_)
            | ProviderError::ModelNotFound(_)
            | ProviderError::Refused => ErrorCategory::Request,
            ProviderError::ContextLengthExceeded(_) => ErrorCategory::Context,
            ProviderError::StreamingNotSupported | ProviderError::ToolsNotSupported => {
                ErrorCategory::Configuration
            }
            ProviderError::JsonError(_) | ProviderError::StreamError(_) => ErrorCategory::Protocol,
            ProviderError::Timeout(_) => ErrorCategory::Timeout,
            ProviderError::Internal(_) => ErrorCategory::Internal,
            ProviderError::IncompleteResponse { .. } => ErrorCategory::IncompleteResponse,
        }
    }

    /// Get HTTP status code if available
    pub fn status_code(&self) -> Option<u16> {
        match self {
            ProviderError::ApiError { status, .. } => Some(*status),
            _ => None,
        }
    }
}

/// Whether an error text describes a prompt that did not fit the context window.
fn mentions_context_overflow(text: &str) -> bool {
    const PHRASES: &[&str] = &[
        "context length",
        "context_length",
        "maximum context",
        "context window",
        "prompt is too long",
        "too many tokens",
        "exceeds the available context",
        "exceeds the maximum number of tokens",
    ];
    let lower = text.to_lowercase();
    PHRASES.iter().any(|p| lower.contains(p))
}

/// Result type for provider operations
pub type Result<T> = std::result::Result<T, ProviderError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_context_overflow_from_each_provider() {
        let api = |message: &str| ProviderError::ApiError {
            status: 400,
            message: message.to_string(),
            error_type: None,
        };
        assert!(ProviderError::ContextLengthExceeded(9000).is_context_overflow());
        // OpenAI / vLLM
        assert!(api("This model's maximum context length is 8192 tokens").is_context_overflow());
        // Anthropic
        assert!(api("prompt is too long: 210000 tokens > 200000 maximum").is_context_overflow());
        // llama.cpp server / LM Studio
        assert!(api("the request exceeds the available context size").is_context_overflow());
        // Gemini
        assert!(
            api("The input token count (40000) exceeds the maximum number of tokens allowed")
                .is_context_overflow()
        );
        assert!(ProviderError::ApiError {
            status: 400,
            message: "bad request".to_string(),
            error_type: Some("context_length_exceeded".to_string()),
        }
        .is_context_overflow());

        assert!(!api("Bad Request").is_context_overflow());
        assert!(ProviderError::ApiError {
            status: 413,
            message: "Payload Too Large".to_string(),
            error_type: None,
        }
        .is_context_overflow());
        assert!(!ProviderError::InvalidApiKey.is_context_overflow());
        assert!(!ProviderError::Timeout(30).is_context_overflow());
    }

    #[test]
    fn test_error_retryable() {
        let rate_limit = ProviderError::RateLimitExceeded("Try again later".to_string());
        assert!(rate_limit.is_retryable());

        let invalid_key = ProviderError::InvalidApiKey;
        assert!(!invalid_key.is_retryable());

        let server_error = ProviderError::ApiError {
            status: 500,
            message: "Internal Server Error".to_string(),
            error_type: None,
        };
        assert!(server_error.is_retryable());

        let client_error = ProviderError::ApiError {
            status: 400,
            message: "Bad Request".to_string(),
            error_type: None,
        };
        assert!(!client_error.is_retryable());
    }

    /// UT-06: status mapping, including 503 and the Host-check 403.
    #[test]
    fn categories_follow_status_and_kind() {
        let api = |status: u16, error_type: Option<&str>| ProviderError::ApiError {
            status,
            message: "m".to_string(),
            error_type: error_type.map(str::to_string),
        };
        assert_eq!(api(401, None).category(), ErrorCategory::Authentication);
        assert_eq!(api(403, None).category(), ErrorCategory::Authentication);
        assert_eq!(
            api(403, Some(HOST_NOT_ALLOWED)).category(),
            ErrorCategory::HostNotAllowed
        );
        assert_eq!(api(400, None).category(), ErrorCategory::Request);
        assert_eq!(api(404, None).category(), ErrorCategory::Request);
        assert_eq!(api(408, None).category(), ErrorCategory::Timeout);
        assert_eq!(api(413, None).category(), ErrorCategory::Context);
        assert_eq!(api(429, None).category(), ErrorCategory::RateLimited);
        assert_eq!(api(503, None).category(), ErrorCategory::RuntimeBusy);
        assert_eq!(api(500, None).category(), ErrorCategory::RuntimeError);
        assert_eq!(
            api(502, Some("structured_output_failed")).category(),
            ErrorCategory::RuntimeError
        );
        let incomplete = ProviderError::IncompleteResponse {
            reason: "eof".to_string(),
            partial_text: String::new(),
        };
        assert_eq!(incomplete.category(), ErrorCategory::IncompleteResponse);
        assert!(!incomplete.is_retryable());
        assert_eq!(ProviderError::Timeout(5).category(), ErrorCategory::Timeout);
        assert_eq!(
            ProviderError::StreamError("x".into()).category(),
            ErrorCategory::Protocol
        );
    }

    #[test]
    fn test_status_code() {
        let error = ProviderError::ApiError {
            status: 429,
            message: "Too many requests".to_string(),
            error_type: Some("rate_limit_error".to_string()),
        };
        assert_eq!(error.status_code(), Some(429));

        let invalid_key = ProviderError::InvalidApiKey;
        assert_eq!(invalid_key.status_code(), None);
    }
}
