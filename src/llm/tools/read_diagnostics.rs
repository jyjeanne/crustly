//! Read Diagnostics Tool
//!
//! What the project's checks last found (docs/verification-engine.md). It
//! never runs one: the user does, with `/verify`.

use super::error::Result;
use super::r#trait::{Tool, ToolCapability, ToolExecutionContext, ToolResult};
use async_trait::async_trait;
use serde_json::Value;

/// Most output shown whatever the window, in bytes.
const MAX_OUTPUT: usize = 16 * 1024;

pub struct ReadDiagnosticsTool;

#[async_trait]
impl Tool for ReadDiagnosticsTool {
    fn name(&self) -> &str {
        "read_diagnostics"
    }

    fn description(&self) -> &str {
        "The recorded result of the project's last checks (build, test, lint). Runs nothing."
    }

    fn input_schema(&self) -> Value {
        serde_json::json!({ "type": "object", "properties": {} })
    }

    fn capabilities(&self) -> Vec<ToolCapability> {
        Vec::new()
    }

    fn is_read_only(&self, _input: &Value) -> bool {
        true
    }

    fn requires_approval(&self) -> bool {
        false
    }

    async fn execute(&self, _input: Value, context: &ToolExecutionContext) -> Result<ToolResult> {
        let max = context
            .context_window
            .map_or(MAX_OUTPUT, |tokens| (tokens as usize).min(MAX_OUTPUT));
        Ok(ToolResult::success(match &context.diagnostics {
            Some(checks) => checks.describe(max).await,
            None => "No check result is available here.".to_string(),
        }))
    }
}
