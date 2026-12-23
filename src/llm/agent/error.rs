//! Agent error types

use super::images::ImageRefusal;
use crate::llm::provider::ProviderError;
use thiserror::Error;

/// Agent error types
#[derive(Debug, Error)]
pub enum AgentError {
    /// Provider error
    #[error("Provider error: {0}")]
    Provider(#[from] ProviderError),

    /// A failure, and what the images of the request have to do with it
    #[error("{error}\n{note}")]
    WithImages {
        error: Box<AgentError>,
        note: String,
    },

    /// The message has images that may not be sent to this model. Nothing was
    /// sent or stored.
    #[error("{0}")]
    Images(ImageRefusal),

    /// The images of the message do not fit the context window
    #[error(
        "The images of this message need about {tokens} tokens and do not fit the model's \
         {window}-token context window with the rest of the request. Crop them, send fewer, or \
         use a model with a larger window."
    )]
    ImagesTooLarge { tokens: u32, window: u32 },

    /// Database error
    #[error("Database error: {0}")]
    Database(String),

    /// Session not found
    #[error("Session not found: {0}")]
    SessionNotFound(uuid::Uuid),

    /// Invalid request
    #[error("Invalid request: {0}")]
    InvalidRequest(String),

    /// Context too large
    #[error("Context too large: estimated {current} tokens for a limit of {limit}")]
    ContextTooLarge { current: usize, limit: usize },

    /// Tool execution error
    #[error("Tool execution error: {0}")]
    ToolError(String),

    /// Tool not found
    #[error("Tool not found: {0}")]
    ToolNotFound(String),

    /// Maximum tool iterations exceeded
    #[error("Maximum tool iterations exceeded: {0}")]
    MaxIterationsExceeded(usize),

    /// The user cancelled the request
    #[error("Request cancelled")]
    Cancelled,

    /// Internal error
    #[error("Internal error: {0}")]
    Internal(String),
}

/// Result type for agent operations
pub type Result<T> = std::result::Result<T, AgentError>;
