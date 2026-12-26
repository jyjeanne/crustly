//! Asking the user about a tool call, and about what a git operation in it
//! would lose (docs/git-checkpoints.md §8.1).

use super::{AgentService, RequestOptions, Requester, ToolApprovalInfo};
use crate::config::ForcedPush;
use crate::git::loss::Loss;
use crate::git::policy::{self, DestructiveApproval, Execution, GitClass, GitOperation};
use crate::git::repo::Repo;
use crate::git::snapshot;
use crate::llm::agent::authorization::{Gate, RunAuthority};
use crate::llm::agent::edit_set::recorder::{Recording, Writes};
use crate::llm::tools::apply_patch::touched_paths;
use crate::llm::tools::bash::is_read_only_command;
use crate::llm::tools::git_adapter::GitCall;
use crate::llm::tools::sandbox::{is_plain_powershell, resolve_in};
use crate::llm::tools::Tool;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

/// How often the user is asked again because the repository changed while
/// they were deciding.
const MAX_QUESTIONS: usize = 5;

pub(super) enum Answer {
    NotAsked,
    Yes,
    /// Not permitted, with what to tell the model.
    No(String),
    /// Asking did not work.
    Failed(String),
    Cancelled,
}

/// The call to ask about.
pub(super) struct ApprovalRequest<'a> {
    pub tool: &'a dyn Tool,
    pub name: &'a str,
    pub input: &'a Value,
    pub session: Uuid,
    pub outside_proposal: Option<String>,
    /// In a read-only request the prompt shows all that is sent.
    pub read_only: bool,
    pub cancel: &'a CancellationToken,
}

impl AgentService {
    /// Ask the user about one call. `warning` says what it would destroy.
    pub(super) async fn ask(
        &self,
        request: &ApprovalRequest<'_>,
        warning: Option<String>,
    ) -> Answer {
        let ApprovalRequest { tool, name, .. } = request;
        let Some(approval_callback) = &self.approval_callback else {
            tracing::warn!("Tool '{name}' requires approval but nobody can be asked");
            return Answer::No(match &request.outside_proposal {
                Some(why) => format!("Refused: {why}, and nobody can be asked."),
                None => "Tool requires approval but no approval mechanism configured".to_string(),
            });
        };
        let preview = if request.read_only {
            tool.read_only_preview(request.input)
        } else {
            tool.approval_preview(request.input).await
        };
        let info = ToolApprovalInfo {
            requester: Requester {
                session_id: request.session,
                agent: None,
            },
            tool_name: name.to_string(),
            tool_description: tool.description().to_string(),
            tool_input: request.input.clone(),
            capabilities: tool
                .capabilities()
                .iter()
                .map(|c| format!("{:?}", c))
                .collect(),
            preview,
            outside_proposal: request.outside_proposal.clone(),
            warning,
        };
        // Log the inputs: for `bash` the command decides whether the
        // allowlist trusts it, and without it a prompt here is impossible to
        // explain.
        tracing::info!(
            "Requesting user approval for tool '{}' with input {}",
            name,
            crate::llm::tools::registry::preview_input(request.input)
        );
        let answer = tokio::select! {
            answer = approval_callback(info) => answer,
            _ = request.cancel.cancelled() => return Answer::Cancelled,
        };
        match answer {
            Ok(true) => Answer::Yes,
            Ok(false) => {
                tracing::warn!("User denied approval for tool '{}'", name);
                Answer::No("User denied permission to execute this tool".to_string())
            }
            Err(e) => {
                tracing::error!("Approval callback error: {}", e);
                Answer::Failed(format!("Approval request failed: {e}"))
            }
        }
    }

    /// Have the user accept exactly what `call` would lose. `decision` is
    /// whether the command may run at all; the question answers that too.
    pub(super) async fn confirm_git(
        &self,
        call: &GitCall,
        decision: Gate,
        request: &ApprovalRequest<'_>,
        root: &Path,
        background: bool,
    ) -> (Answer, BTreeSet<String>) {
        let none = |answer| (answer, BTreeSet::new());
        let checkpointed = self.git.is_some() && self.git_config.checkpoints_enabled();
        let execution = match decision {
            Gate::Run => Execution::Run,
            Gate::Ask => Execution::Ask,
        };
        let forced_push_allowed = self.git_config.safety.forced_push == ForcedPush::Ask;
        let user_present = self.approval_callback.is_some() && !background;
        let text = format!("{}\n{}", request.name, request.input);
        let mut approval: Option<DestructiveApproval> = None;
        for _ in 0..=MAX_QUESTIONS {
            let (loss, operation, way_back) = {
                let (operations, root) = (call.operations.clone(), root.to_path_buf());
                let text = text.clone();
                let assessed = tokio::task::spawn_blocking(move || {
                    let loss = Loss::assess(&operations, &root);
                    let operation = loss.fingerprint(&operations, &text);
                    (loss, operation, way_back(&operations, &root, checkpointed))
                });
                match assessed.await {
                    Ok(assessed) => assessed,
                    Err(e) => {
                        return none(Answer::Failed(format!("Could not check the loss: {e}")))
                    }
                }
            };
            let gate = policy::git_gate(
                call.class,
                execution,
                &operation,
                approval.as_ref(),
                forced_push_allowed,
                user_present,
            );
            tracing::info!("Git: {} is {:?}: {:?}", call.display(), call.class, gate);
            match gate {
                policy::Gate::Run => return (Answer::Yes, loss.tips),
                policy::Gate::Refuse => {
                    return none(Answer::No(refusal(call, forced_push_allowed)))
                }
                policy::Gate::Ask | policy::Gate::ConfirmLoss => {}
            }
            let again = match approval {
                Some(_) => "The repository changed while you were deciding.\n",
                None => "",
            };
            let warning = format!("{again}{}\n{}\n{way_back}", call.display(), loss.describe());
            match self.ask(request, Some(warning)).await {
                Answer::Yes => approval = Some(DestructiveApproval::answered(&operation)),
                other => return none(other),
            }
        }
        none(Answer::Failed(
            "Not run: the repository keeps changing. Try again later.".to_string(),
        ))
    }

    /// Keep what the approved call may overwrite. When that fails the user
    /// decides whether to go on (docs/git-checkpoints.md §5.3).
    pub(super) async fn keep_state(
        &self,
        writes: Option<Writes>,
        request: &ApprovalRequest<'_>,
        options: &RequestOptions,
    ) -> Result<Option<Recording>, Answer> {
        let (Some(recorder), Some(writes)) = (&options.recorder, writes) else {
            return Ok(None);
        };
        let scope = match &options.authority {
            RunAuthority::Proposal(scope) => Some(scope.clone()),
            _ => None,
        };
        let why = match recorder.begin(writes, scope).await {
            Ok(recording) => return Ok(recording),
            Err(e) => format!("{e:#}"),
        };
        tracing::error!("No checkpoint: {why}");
        if self.approval_callback.is_none() || options.background {
            return Err(Answer::No(format!(
                "Refused: the state before this change could not be kept ({why}), and nobody \
                 can be asked whether to go on without."
            )));
        }
        let warning = format!(
            "No checkpoint could be taken: {why}.\nIf you go on, there will be no way back from \
             what this task changes."
        );
        match self.ask(request, Some(warning)).await {
            Answer::Yes => {
                recorder.go_on_without().await;
                Ok(None)
            }
            other => Err(other),
        }
    }

    /// Said in the prompt when an edit cannot be undone (GIT-13).
    pub(super) async fn not_kept_warning(&self, writes: Option<&Writes>) -> Option<String> {
        let (Some(git), Some(Writes::Files(paths))) = (&self.git, writes) else {
            return None;
        };
        if !git.config().checkpoints_enabled() {
            return None;
        }
        let paths = paths.clone();
        let secret = git.with_repo(move |repo| {
            Ok(paths
                .iter()
                .filter(|path| path.exists())
                .filter_map(|path| repo.relative(path))
                .find(|path| snapshot::is_secret_name(path) && !repo.is_tracked(path)))
        });
        let path = secret.await.ok()??;
        Some(format!(
            "{path} is named like a secret, so its content is not kept: this cannot be undone."
        ))
    }
}

/// What can be brought back after `operations`.
fn way_back(operations: &[GitOperation], root: &Path, checkpointed: bool) -> &'static str {
    let ours = Repo::open(root).ok().map(|r| r.common_dir());
    if !checkpointed || ours.is_none() {
        return "This cannot be undone.";
    }
    let here = |op: &GitOperation| {
        let repo = op.dir.as_deref().and_then(|dir| Repo::open(dir).ok());
        repo.map(|r| r.common_dir()) == ours
    };
    let losing = |op: &&GitOperation| op.class >= GitClass::Destructive;
    if operations.iter().filter(losing).all(here) {
        "A checkpoint is taken first: `/git undo` can bring files back, and the commits stay \
         reachable."
    } else {
        "A checkpoint of this project is taken first. What is lost elsewhere cannot be brought \
         back."
    }
}

/// PowerShell's commands that only read, on top of [`is_read_only_command`].
const READING_CMDLETS: &[&str] = &[
    "get-childitem",
    "gci",
    "dir",
    "get-content",
    "gc",
    "get-item",
    "get-location",
    "select-string",
    "sls",
    "test-path",
];

/// What a call may write, `None` when it changes no file of the user.
pub(super) fn writes(
    name: &str,
    input: &Value,
    root: &Path,
    git: Option<&GitCall>,
    tips: BTreeSet<String>,
) -> Option<Writes> {
    let text = |key: &str| input.get(key).and_then(Value::as_str);
    let path = |raw: &str| resolve_in(raw, root);
    let anything = || {
        Some(Writes::Anything {
            git: git.map(|call| call.class),
            tips: tips.clone(),
        })
    };
    match name {
        "write_file" | "edit_file" | "notebook_edit" => {
            let file = path(text("path").or_else(|| text("file_path"))?);
            let mut files = vec![file.clone()];
            if input.get("create_backup") == Some(&Value::Bool(true)) {
                let mut backup = file.into_os_string();
                backup.push(".backup");
                files.push(backup.into());
            }
            Some(Writes::Files(files))
        }
        "apply_patch" => {
            let paths = touched_paths(text("input")?);
            Some(Writes::Files(paths.iter().map(|p| path(p)).collect()))
        }
        // Building runs programs of the project.
        "bash" => {
            let command = text("command")?;
            let builds = command.trim_start().starts_with("cargo");
            if is_read_only_command(command, root) && !builds {
                return None;
            }
            anything()
        }
        "powershell" => {
            let command = text("command")?;
            let program = command.split_whitespace().next().unwrap_or("");
            let reads = READING_CMDLETS.contains(&program.to_lowercase().as_str())
                || (program != "cargo" && is_read_only_command(command, root));
            if git.is_some_and(|call| call.only_reads) || (reads && is_plain_powershell(command)) {
                return None;
            }
            anything()
        }
        "execute_code" => anything(),
        _ if name.starts_with("mcp__") => match git {
            Some(call) if call.class == GitClass::Read => None,
            _ => anything(),
        },
        _ => None,
    }
}

fn refusal(call: &GitCall, forced_push_allowed: bool) -> String {
    let what = call.display();
    let why = if call.class == GitClass::ForcedPush && !forced_push_allowed {
        "it can overwrite the remote repository, and forced pushes are blocked"
    } else {
        "it can destroy work, and nobody can be asked to confirm it"
    };
    let filled_in = call.class == GitClass::ForcedPush && call.operations.iter().any(|o| o.dynamic);
    let hint = if filled_in {
        " What the shell fills in may force the push: write the branch out."
    } else {
        ""
    };
    format!(
        "Refused: `{what}`: {why}.{hint} Do not look for another way to do the same. \
         Tell the user which command to run themselves, if it is needed."
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::tools::git_adapter;

    /// Regression: with PowerShell, `git status` was recorded as a command
    /// that can change anything.
    #[test]
    fn commands_that_read_write_nothing_in_either_shell() {
        let root = tempfile::tempdir().unwrap();
        let writes = |tool: &str, command: &str| {
            let input = serde_json::json!({ "command": command });
            let git = git_adapter::inspect(tool, &input, root.path());
            writes(tool, &input, root.path(), git.as_ref(), BTreeSet::new()).is_some()
        };
        for command in ["git status", "git log --oneline -5", "ls src", "cat a.txt"] {
            assert!(!writes("bash", command), "bash: {command}");
            assert!(!writes("powershell", command), "powershell: {command}");
        }
        for command in ["Get-ChildItem -Recurse src", "Get-Content a.txt", "gci"] {
            assert!(!writes("powershell", command), "{command}");
        }
        for command in [
            "git commit -m x",
            "git status; Remove-Item a",
            "$x = git status",
            "Get-Content a.txt > b.txt",
            "Get-Content (Remove-Item a)",
            "Get-ChildItem | Remove-Item",
            "cat a | Set-Content b",
            "cargo build",
            "npm test",
        ] {
            assert!(writes("powershell", command), "{command}");
        }
    }
}
