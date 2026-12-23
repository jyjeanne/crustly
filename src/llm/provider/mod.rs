//! LLM Provider Abstraction Layer
//!
//! Provides a unified interface for interacting with different LLM providers.

pub mod error;
pub mod model_hints;
pub mod retry;
pub mod router;
pub mod tool_call_recovery;
#[allow(clippy::module_inception)]
mod r#trait;
pub mod types;

// Re-exports
pub use error::{ErrorCategory, ProviderError, Result};
pub use r#trait::{Provider, ProviderCapabilities, ProviderStream};
pub use types::*;

// Provider implementations
pub mod anthropic;
pub mod azure;
pub mod capability;
mod chat_content;
pub mod deadline;
pub mod factory;
pub mod gemini;
#[cfg(feature = "gguf-management")]
pub mod gguf_metadata;
#[cfg(feature = "gguf-management")]
pub mod hardware_detect;
#[cfg(feature = "llama-cpp")]
pub mod llama_cpp;
#[cfg(all(feature = "llama-cpp", feature = "llguidance-grammar"))]
pub mod llama_cpp_grammar;
#[cfg(feature = "gguf-management")]
pub mod llama_cpp_models;
#[cfg(feature = "ollama")]
pub mod ollama;
#[cfg(feature = "ollama")]
pub mod ollama_models;
pub mod openai;
pub mod openai_compatible;
pub mod prompt_cache;
pub mod qwen;
pub mod runtime_metrics;
pub mod sse;
#[cfg(test)]
mod test_support;
pub mod vision;
pub mod vision_probe;

pub use anthropic::AnthropicProvider;
pub use azure::AzureOpenAIProvider;
#[cfg(feature = "ollama")]
pub use factory::ollama_provider_from_config;
pub use factory::{create_named_provider, create_provider};
pub use gemini::GeminiProvider;
#[cfg(feature = "llama-cpp")]
pub use llama_cpp::LlamaCppProvider;
#[cfg(feature = "ollama")]
pub use ollama::OllamaProvider;
pub use openai::OpenAIProvider;
pub use qwen::{QwenProvider, ThinkingConfig, ToolCallParser};
