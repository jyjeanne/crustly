//! PowerShell Tool
//!
//! Executes PowerShell commands on any platform where PowerShell is installed.
//! Prefers `pwsh` (PowerShell Core 6+, cross-platform) and falls back to
//! `powershell` (Windows PowerShell 5.x). Mirrors the BashTool interface and
//! adds background-execution support.
//!
//! Detection is performed once at first use (via `once_cell::sync::Lazy`) so
//! the expensive PATH probe does not repeat on every call.

use super::error::{Result, ToolError};
use super::r#trait::{Tool, ToolCapability, ToolExecutionContext, ToolResult};
use async_trait::async_trait;
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use tokio::process::Command;
use tokio::time::{timeout, Duration};

// ── Shell detection ────────────────────────────────────────────────────────────

/// Detected PowerShell executable name, resolved once at first use.
static PS_EXECUTABLE: Lazy<Option<&'static str>> = Lazy::new(|| {
    ["pwsh", "powershell"]
        .into_iter()
        .find(|&candidate| probe_executable(candidate))
});

/// Check whether `cmd` exists on PATH using a fast, side-effect-free probe.
fn probe_executable(cmd: &str) -> bool {
    if cfg!(windows) {
        // `cmd /C where <name>` is ~5 ms; much cheaper than starting PowerShell.
        std::process::Command::new("cmd")
            .args(["/C", &format!("where {cmd} >NUL 2>&1")])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    } else {
        std::process::Command::new("sh")
            .args(["-c", &format!("command -v {cmd} >/dev/null 2>&1")])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}

// ── Tool struct & input ────────────────────────────────────────────────────────

pub struct PowerShellTool;

#[derive(Debug, Deserialize, Serialize)]
struct PowerShellInput {
    /// PowerShell command or script block to execute
    command: String,

    /// Optional working directory override (defaults to context working_directory)
    #[serde(skip_serializing_if = "Option::is_none")]
    working_dir: Option<String>,

    /// Timeout in seconds; overrides context.timeout_secs (max 600)
    #[serde(skip_serializing_if = "Option::is_none")]
    timeout_secs: Option<u64>,

    /// Fire-and-forget: spawn the process and return its PID immediately
    #[serde(default)]
    run_in_background: bool,

    /// Human-readable purpose shown in approval prompts (not sent to PowerShell)
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
}

// ── Tool impl ─────────────────────────────────────────────────────────────────

#[async_trait]
impl Tool for PowerShellTool {
    fn name(&self) -> &str {
        "powershell"
    }

    fn description(&self) -> &str {
        "Execute a PowerShell (pwsh / powershell.exe) command and return stdout, stderr, \
         and exit code. Supports background execution via run_in_background. \
         Requires pwsh (PowerShell Core) or powershell.exe to be on PATH."
    }

    fn input_schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "command": {
                    "type": "string",
                    "description": "PowerShell command or script block to execute"
                },
                "working_dir": {
                    "type": "string",
                    "description": "Optional working directory override"
                },
                "timeout_secs": {
                    "type": "integer",
                    "description": "Timeout in seconds (default: from context, max: 600)",
                    "minimum": 1,
                    "maximum": 600
                },
                "run_in_background": {
                    "type": "boolean",
                    "description": "Spawn the command in background and return its PID immediately",
                    "default": false
                },
                "description": {
                    "type": "string",
                    "description": "Human-readable purpose shown in approval prompts"
                }
            },
            "required": ["command"]
        })
    }

    fn capabilities(&self) -> Vec<ToolCapability> {
        vec![
            ToolCapability::ExecuteShell,
            ToolCapability::SystemModification,
            ToolCapability::Network,
        ]
    }

    fn requires_approval(&self) -> bool {
        true
    }

    fn validate_input(&self, input: &Value) -> Result<()> {
        let input: PowerShellInput = serde_json::from_value(input.clone())
            .map_err(|e| ToolError::InvalidInput(format!("Invalid input: {}", e)))?;

        if input.command.trim().is_empty() {
            return Err(ToolError::InvalidInput(
                "command cannot be empty".to_string(),
            ));
        }
        if let Some(t) = input.timeout_secs {
            if t == 0 || t > 600 {
                return Err(ToolError::InvalidInput(
                    "timeout_secs must be between 1 and 600".to_string(),
                ));
            }
        }
        Ok(())
    }

    async fn execute(&self, input: Value, context: &ToolExecutionContext) -> Result<ToolResult> {
        let input: PowerShellInput = serde_json::from_value(input)?;

        // No shell in a read-only request, whatever the command says it does.
        if context.read_only_mode {
            return Err(ToolError::PermissionDenied(
                "powershell does not run in a read-only request".to_string(),
            ));
        }

        // Resolve the PowerShell executable (cached after first use).
        // Force initialization in a blocking thread so the ~5ms PATH probe does not
        // block the Tokio worker thread on the very first call.
        if once_cell::sync::Lazy::get(&PS_EXECUTABLE).is_none() {
            tokio::task::spawn_blocking(|| {
                let _ = &*PS_EXECUTABLE;
            })
            .await
            .map_err(|e| ToolError::Execution(format!("PS detection task panicked: {e}")))?;
        }
        let shell = (*PS_EXECUTABLE).ok_or_else(|| {
            ToolError::Execution(
                "PowerShell not found. Install PowerShell Core (pwsh) or ensure \
                 powershell.exe is on PATH."
                    .to_string(),
            )
        })?;

        // Resolve working directory
        let working_dir = if let Some(ref dir) = input.working_dir {
            std::path::PathBuf::from(dir)
        } else {
            context.working_directory.clone()
        };
        if !working_dir.exists() {
            return Ok(ToolResult::error(format!(
                "Working directory does not exist: {}",
                working_dir.display()
            )));
        }

        let ps_args = ["-NoProfile", "-NonInteractive", "-Command"];

        // ── Background execution ──────────────────────────────────────────────
        if input.run_in_background {
            // Use std::process::Command so the child detaches cleanly on all platforms.
            // Dropping std::process::Child does NOT kill the process.
            let child = std::process::Command::new(shell)
                .args(ps_args)
                .arg(&input.command)
                .envs(&context.env_vars)
                .current_dir(&working_dir)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map_err(|e| {
                    ToolError::Execution(format!("Failed to spawn background process: {e}"))
                })?;

            // The process keeps running independently.
            let pid = crate::process::leave_running(child);

            return Ok(
                ToolResult::success(format!("Command started in background (PID: {pid})."))
                    .with_metadata("pid".to_string(), pid.to_string())
                    .with_metadata("background".to_string(), "true".to_string())
                    .with_metadata("shell".to_string(), shell.to_string()),
            );
        }

        // ── Foreground execution with timeout ─────────────────────────────────
        let timeout_secs = input.timeout_secs.unwrap_or(context.timeout_secs).min(600);

        let mut command = Command::new(shell);
        command
            .args(ps_args)
            .arg(&input.command)
            .envs(&context.env_vars)
            .current_dir(&working_dir);
        let command_future = crate::process::output(&mut command);

        let output = tokio::select! {
            output = timeout(Duration::from_secs(timeout_secs), command_future) => output,
            _ = context.cancel.cancelled() => {
                return Ok(ToolResult::error(crate::process::STOPPED.to_string()));
            }
        };
        let output = match output {
            Ok(Ok(out)) => out,
            Ok(Err(e)) => return Ok(ToolResult::error(format!("Execution failed: {e}"))),
            Err(_) => return Err(ToolError::Timeout(timeout_secs)),
        };

        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let exit_code = output.status.code().unwrap_or(-1);

        let mut text = String::new();
        if !stdout.is_empty() {
            text.push_str("STDOUT:\n");
            text.push_str(&stdout);
        }
        if !stderr.is_empty() {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str("STDERR:\n");
            text.push_str(&stderr);
        }
        if text.is_empty() {
            text = "(no output)".to_string();
        }

        let result = if output.status.success() {
            ToolResult::success(text)
        } else {
            ToolResult {
                success: false,
                output: text,
                error: Some(format!("Command exited with code {exit_code}")),
                metadata: HashMap::new(),
                changes: Vec::new(),
            }
        };

        Ok(result
            .with_metadata("exit_code".to_string(), exit_code.to_string())
            .with_metadata("shell".to_string(), shell.to_string())
            .with_metadata("working_dir".to_string(), working_dir.display().to_string()))
    }
}

// ── Tests ──────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn make_ctx() -> ToolExecutionContext {
        ToolExecutionContext::new(Uuid::new_v4()).with_auto_approve(true)
    }

    // ── validate_input ─────────────────────────────────────────────────────────

    #[test]
    fn validate_rejects_empty_command() {
        let tool = PowerShellTool;
        assert!(tool
            .validate_input(&serde_json::json!({ "command": "  " }))
            .is_err());
    }

    #[test]
    fn validate_rejects_zero_timeout() {
        let tool = PowerShellTool;
        assert!(tool
            .validate_input(&serde_json::json!({ "command": "echo hi", "timeout_secs": 0 }))
            .is_err());
    }

    #[test]
    fn validate_rejects_timeout_over_600() {
        let tool = PowerShellTool;
        assert!(tool
            .validate_input(&serde_json::json!({ "command": "echo hi", "timeout_secs": 601 }))
            .is_err());
    }

    #[test]
    fn validate_accepts_valid_input() {
        let tool = PowerShellTool;
        assert!(tool
            .validate_input(&serde_json::json!({ "command": "Write-Output hello" }))
            .is_ok());
    }

    // ── read-only requests ─────────────────────────────────────────────────────

    /// No command runs in a read-only request, not even a reading cmdlet:
    /// what follows it (`; git reset --hard`, `>b`) runs too.
    #[tokio::test]
    async fn read_only_mode_runs_no_command() {
        let ctx = make_ctx().with_read_only_mode(true);
        for command in ["Get-Content a", "Get-Content a; git reset --hard"] {
            let result = PowerShellTool
                .execute(serde_json::json!({ "command": command }), &ctx)
                .await;
            assert!(
                matches!(result, Err(ToolError::PermissionDenied(_))),
                "{command}"
            );
        }
    }

    // ── schema ─────────────────────────────────────────────────────────────────

    #[test]
    fn tool_metadata() {
        let tool = PowerShellTool;
        assert_eq!(tool.name(), "powershell");
        assert!(tool.requires_approval());
        let caps = tool.capabilities();
        assert!(caps.contains(&ToolCapability::ExecuteShell));
        assert!(caps.contains(&ToolCapability::SystemModification));
    }
}
