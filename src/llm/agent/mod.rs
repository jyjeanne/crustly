//! Agent Service Module
//!
//! Provides high-level agent functionality for managing conversations,
//! executing tools, and coordinating with LLM providers.

pub mod architect;
pub mod authorization;
pub mod budget;
pub mod chat_mode;
pub mod commit;
pub mod compaction;
pub mod context;
pub mod edit_set;
pub mod error;
pub mod handoff;
pub mod images;
pub mod middleware;
pub mod outcome;
pub mod prefix;
pub mod profiles;
pub mod project_annotator;
pub mod project_memory;
pub mod proposal;
pub mod service;
#[cfg(test)]
pub(crate) mod test_support;
pub mod tool_profile;
pub mod visual;

// Re-exports
pub use budget::{ContextBudget, ContextUsage};
pub use chat_mode::ChatMode;
pub use context::AgentContext;
pub use error::{AgentError, Result};
pub use service::{
    is_parallelizable, AgentEvent, AgentResponse, AgentService, AgentStreamResponse,
    ApprovalCallback, Fallback, RequestOptions, Requester, ToolApprovalInfo, ToolOutcome,
    ToolStatus,
};
