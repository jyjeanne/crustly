//! Terminal User Interface
//!
//! Provides an interactive terminal interface for the AI assistant using Ratatui.

pub mod app;
pub mod architect;
pub mod attachments;
pub mod chat_mode;
pub mod clipboard;
pub mod error;
pub mod events;
pub mod git;
pub mod llama_cpp_download;
pub mod ollama_download;
pub mod project;
pub mod prompt_analyzer;
pub mod render;
pub mod runner;
mod terminal_images;
pub mod verify;

// Enhanced rendering modules
pub mod highlight;
pub mod markdown;

// Component modules (to be implemented)
pub mod components;
pub mod pages;
pub mod styles;
pub mod utils;

// Re-exports
pub use app::{App, DisplayMessage};
pub use events::{AppMode, EventHandler, TuiEvent};
pub use prompt_analyzer::PromptAnalyzer;
pub use runner::run;
