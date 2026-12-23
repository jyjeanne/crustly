//! Read Diagnostics Tool
//!
//! The result of the last check that ran in this session. It never runs one:
//! in Ask mode the user runs it with `/code`.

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
        "The recorded result of the last build, test or lint of this session. Runs nothing."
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
        let Some(last) = context.diagnostics.last.clone() else {
            let how = match &context.diagnostics.command {
                Some(command) => format!("The user can run it with: /code Run {command}"),
                None => {
                    "No check command is configured or recognised for this project.".to_string()
                }
            };
            return Ok(ToolResult::success(format!(
                "No check has run in this session. {how}"
            )));
        };
        let max = context
            .context_window
            .map_or(MAX_OUTPUT, |tokens| (tokens as usize).min(MAX_OUTPUT));
        let root = context.working_directory.clone();
        // Reads the working tree.
        let text = tokio::task::spawn_blocking(move || last.describe(&root, max))
            .await
            .map_err(|e| super::error::ToolError::Execution(e.to_string()))?;
        Ok(ToolResult::success(text))
    }
}
