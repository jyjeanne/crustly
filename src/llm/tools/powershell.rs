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
        .find(|candidate| which::which(candidate).is_ok())
});

const DESCRIPTION: &str = "Execute a PowerShell 7 command. Returns stdout, stderr, and exit code. \
    Write PowerShell, not POSIX shell. Use carefully as this can modify system state.";

/// Models write `a && b` everywhere, which Windows' own PowerShell refuses.
const DESCRIPTION_5_1: &str = "Execute a Windows PowerShell 5.1 command. Returns stdout, stderr, \
    and exit code. Write PowerShell, not POSIX shell; `&&` and `||` do not exist: use \
    `a; if ($?) { b }`. Use carefully as this can modify system state.";

/// Before the command: plain UTF-8 output, whatever the console's code page.
const BEFORE: &str = "try { [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false) } \
    catch {}; $ProgressPreference = 'SilentlyContinue'; \
    if ($PSStyle) { $PSStyle.OutputRendering = 'PlainText' }\n";

/// After it: the exit code of a failed program, which `-Command` turns into 1.
/// Windows PowerShell also calls a program failed because it wrote to a
/// redirected stderr (`2>&1`), whatever its exit code.
const AFTER: &str = "\nif (-not $?) { if ($LASTEXITCODE) { exit $LASTEXITCODE } \
    elseif ($LASTEXITCODE -eq 0 -and \"$($Error[0].FullyQualifiedErrorId)\" -like \
    'NativeCommandError*') { exit 0 } else { exit 1 } }";

/// What PowerShell is given to run `command`. It is a script block of its own:
/// `using` and `param` must come first in a script.
fn script(command: &str) -> String {
    let mut quoted = String::with_capacity(command.len() + 256);
    for c in command.chars().chain(AFTER.chars()) {
        // All of these close a single-quoted string; doubled, they are text.
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}') {
            quoted.push(c);
        }
        quoted.push(c);
    }
    format!("{BEFORE}. ([scriptblock]::Create('{quoted}'))")
}

// ── Tool struct & input ────────────────────────────────────────────────────────

pub struct PowerShellTool;

#[derive(Debug, Deserialize, Serialize)]
struct PowerShellInput {
    /// PowerShell command or script block to execute
    command: String,

    /// Optional working directory override (defaults to context
    /// working_directory). `directory`, `timeout` and `is_background` are the
    /// names of the `bash` tool, whose calls may come here.
    #[serde(alias = "directory", skip_serializing_if = "Option::is_none")]
    working_dir: Option<String>,

    /// Timeout in seconds; overrides context.timeout_secs (max 600)
    #[serde(skip_serializing_if = "Option::is_none")]
    timeout_secs: Option<u64>,

    /// The same in milliseconds
    #[serde(skip_serializing_if = "Option::is_none")]
    timeout: Option<u64>,

    /// Fire-and-forget: spawn the process and return its PID immediately
    #[serde(default, alias = "is_background")]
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
        match *PS_EXECUTABLE {
            Some("powershell") => DESCRIPTION_5_1,
            _ => DESCRIPTION,
        }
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

        let shell = (*PS_EXECUTABLE).ok_or_else(|| {
            ToolError::Execution(
                "PowerShell not found. Install PowerShell Core (pwsh) or ensure \
                 powershell.exe is on PATH."
                    .to_string(),
            )
        })?;

        // Resolve working directory
        let working_dir = if let Some(ref dir) = input.working_dir {
            // Relative to the session's directory, like every other path.
            context.working_directory.join(dir)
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
        let timeout_secs = input
            .timeout_secs
            .or(input.timeout.map(|ms| (ms / 1000).max(1)))
            .unwrap_or(context.timeout_secs)
            .min(600);

        let mut command = Command::new(shell);
        command
            .args(ps_args)
            .arg(script(&input.command))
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

    // ── execution (where PowerShell is installed: Windows, and CI's Ubuntu) ────

    async fn run(input: Value) -> Option<ToolResult> {
        PS_EXECUTABLE.as_ref()?;
        let context = ToolExecutionContext {
            timeout_secs: 60,
            ..make_ctx()
        };
        Some(PowerShellTool.execute(input, &context).await.unwrap())
    }

    /// Regression: `powershell -Command` answers 1 for any failed program.
    #[tokio::test]
    async fn the_exit_code_of_a_program_is_kept() {
        let program = if cfg!(windows) {
            "cmd /c exit 7"
        } else {
            "sh -c 'exit 7'"
        };
        for (command, code) in [
            (program, "7"),
            ("exit 3", "3"),
            ("Get-Item does-not-exist", "1"),
            ("Write-Output ok # done", "0"),
        ] {
            let Some(result) = run(serde_json::json!({ "command": command })).await else {
                return;
            };
            assert_eq!(result.metadata["exit_code"], code, "{command}: {result:?}");
            assert_eq!(result.success, code == "0", "{command}");
        }
    }

    /// What each installed PowerShell answers: exit code and output.
    fn run_in_each(command: &str) -> Vec<(&'static str, i32, String)> {
        ["pwsh", "powershell"]
            .into_iter()
            .filter(|shell| which::which(shell).is_ok())
            .map(|shell| {
                let output = std::process::Command::new(shell)
                    .args(["-NoProfile", "-NonInteractive", "-Command"])
                    .arg(script(command))
                    .output()
                    .unwrap();
                let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
                (shell, output.status.code().unwrap(), text)
            })
            .collect()
    }

    /// Regression: with `2>&1`, Windows PowerShell 5.1 calls a program that
    /// wrote to stderr failed, and `cargo build 2>&1` was reported as such.
    #[test]
    fn writing_to_stderr_is_not_failing() {
        let program = |code: i32| {
            if cfg!(windows) {
                format!("cmd /c \"echo warn 1>&2 & exit {code}\" 2>&1")
            } else {
                format!("sh -c 'echo warn >&2; exit {code}' 2>&1")
            }
        };
        for (command, expected) in [
            (program(0), 0),
            (format!("{} | Select-Object -Last 5", program(0)), 0),
            (program(7), 7),
            // The program was fine, what came after was not.
            (format!("{}; Get-Item does-not-exist", program(0)), 1),
        ] {
            for (shell, code, output) in run_in_each(&command) {
                assert_eq!(code, expected, "{shell}: {command}: {output}");
            }
        }
    }

    /// Regression: what ran before the command made these fail.
    #[test]
    fn a_command_may_start_with_using_or_param() {
        for (command, expected) in [
            ("using namespace System.IO\n[Path]::GetFileName('a/b')", "b"),
            ("param($a = 'it''s') Write-Output $a", "it's"),
            (
                "Write-Output \"l\u{2019}\u{e9}t\u{e9}\"",
                "l\u{2019}\u{e9}t\u{e9}",
            ),
        ] {
            for (shell, code, output) in run_in_each(command) {
                assert_eq!((code, output.as_str()), (0, expected), "{shell}: {command}");
            }
        }
    }

    /// Regression: Windows PowerShell writes accents in the console's code
    /// page, and PowerShell 7 colours its errors.
    #[tokio::test]
    async fn output_is_plain_utf8() {
        let command = "Write-Output 'réussi'; Get-Item does-not-exist";
        let Some(result) = run(serde_json::json!({ "command": command })).await else {
            return;
        };
        assert!(result.output.contains("réussi"), "{}", result.output);
        assert!(result.output.contains("does-not-exist"));
        assert!(!result.output.contains('\u{1b}'), "{:?}", result.output);
    }

    /// A model that knows `bash` sends its arguments here.
    #[tokio::test]
    async fn the_arguments_of_bash_are_understood() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        if PS_EXECUTABLE.is_none() {
            return;
        }
        let context = make_ctx().with_working_directory(dir.path().to_path_buf());
        let input = serde_json::json!({
            "command": "Write-Output (Split-Path -Leaf (Get-Location))",
            "directory": "sub", "timeout": 60_000, "is_background": false,
        });
        let result = PowerShellTool.execute(input, &context).await.unwrap();
        assert!(result.output.contains("sub"), "{result:?}");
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
