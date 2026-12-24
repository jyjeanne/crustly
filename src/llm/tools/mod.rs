//! Tool Execution Framework
//!
//! Provides an abstraction for tools that can be called by LLM agents,
//! including file operations, shell commands, and more.

pub mod aliases;
pub mod cache;
pub mod error;
pub mod file_change;
pub mod file_read_cache;
pub mod git_adapter;
pub mod registry;
pub mod sandbox;
pub mod schema_check;
pub mod ssrf_guard;
mod r#trait;

// Tool implementations - Phase 1: Essential File Operations
pub mod apply_patch;
pub mod bash;
pub mod edit;
pub mod git_inspect;
pub mod glob;
pub mod grep;
pub mod ls;
pub mod read;
pub mod read_diagnostics;
pub mod write;

// Tool implementations - Phase 2: Advanced Features
pub mod code_exec;
pub mod doc_parser;
pub mod notebook;
pub mod web_search;

// Tool implementations - Phase 3: Workflow & Integration
pub mod context;
pub mod forget_memory;
pub mod http;
pub mod plan_tool;
pub mod repo_map;
pub mod save_memory;
pub mod search_memory;
pub mod submit_proposal;
pub mod task;

// Tool implementations - Phase 4: Claw Code parity
pub mod agent;
pub mod ask_user;
pub mod powershell;
pub mod skill;
pub mod todo_write;
pub mod web_fetch;

// Re-exports
pub use error::{Result, ToolError};
pub use file_change::FileChange;
pub use file_read_cache::{FileFingerprint, FileReadCache, ReadGate};
pub use r#trait::{
    LastChecks, PathPolicy, SubAgentLauncher, SubAgentReport, SubAgentStatus, SubAgentTask,
    SubAgentUsage, Tool, ToolCapability, ToolExecutionContext, ToolResult,
};
pub use registry::ToolRegistry;
