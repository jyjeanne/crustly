//! Terminal User Interface
//!
//! Provides an interactive terminal interface for the AI assistant using Ratatui.

pub mod app;
pub(crate) mod approvals;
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
pub mod transcript;
pub mod verify;

// Enhanced rendering modules
pub mod highlight;
pub mod keymap;
pub mod layout;
mod lists;
pub mod markdown;
mod mcp;
mod memories;
pub mod menu;
pub mod models;
mod queue;
mod review;
mod session_log;
pub mod settings;
pub mod text;
pub mod theme;

pub mod components;

// Re-exports
pub use app::{App, DisplayMessage};
pub use events::{AppMode, EventHandler, TuiEvent};
pub use prompt_analyzer::PromptAnalyzer;
pub use runner::run;
