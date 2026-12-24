//! Model Context Protocol Support
//!
//! Connects to external MCP tool servers over stdio (see `client`), wraps
//! their tools as `Tool` trait objects, and registers them into the
//! `ToolRegistry` at startup (`ToolRegistry::register_mcp_server`, called
//! from `cli::cmd_chat` for each `[[mcp.servers]]` entry in config).
//!
//! ## Not yet implemented
//! - Resource providers, prompt templates (MCP protocol features beyond
//!   tool discovery/invocation)
//! - Alternate transports beyond stdio (`transport` module is a stub)

pub mod client;
pub mod transport;

/// The state of an MCP server, for the `/mcp` screen: as of the startup, or of
/// the last time the user connected it again.
#[derive(Debug, Clone, Default)]
pub struct McpServerStatus {
    /// Its arguments can hold a token: never show them.
    pub server: crate::config::McpServerConfig,
    pub connected: bool,
    /// Its tools, by the name the model calls them.
    pub tools: Vec<String>,
    pub error: Option<String>,
    /// Names listed in `read_only_tools` that the server does not have.
    pub unknown_read_only: Vec<String>,
}
