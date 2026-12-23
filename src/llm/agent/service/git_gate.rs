//! Asking the user about a tool call, and about what a git operation in it
//! would lose (docs/git-checkpoints.md §8.1).

use super::{AgentService, ToolApprovalInfo};
use crate::config::ForcedPush;
use crate::git::loss::Loss;
use crate::git::policy::{self, DestructiveApproval, Execution, GitClass};
use crate::llm::agent::authorization::Gate;
use crate::llm::tools::git_adapter::GitCall;
use crate::llm::tools::Tool;
use serde_json::Value;
use std::path::Path;
use tokio_util::sync::CancellationToken;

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
    pub outside_proposal: Option<String>,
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
        let info = ToolApprovalInfo {
            tool_name: name.to_string(),
            tool_description: tool.description().to_string(),
            tool_input: request.input.clone(),
            capabilities: tool
                .capabilities()
                .iter()
                .map(|c| format!("{:?}", c))
                .collect(),
            preview: tool.approval_preview(request.input).await,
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
    ) -> Answer {
        let execution = match decision {
            Gate::Run => Execution::Run,
            Gate::Ask => Execution::Ask,
        };
        let forced_push_allowed = self.git_config.safety.forced_push == ForcedPush::Ask;
        let user_present = self.approval_callback.is_some() && !background;
        let text = format!("{}\n{}", request.name, request.input);
        let mut approval: Option<DestructiveApproval> = None;
        for _ in 0..=MAX_QUESTIONS {
            let (loss, operation) = {
                let (operations, root) = (call.operations.clone(), root.to_path_buf());
                let text = text.clone();
                let assessed = tokio::task::spawn_blocking(move || {
                    let loss = Loss::assess(&operations, &root);
                    let operation = loss.fingerprint(&operations, &text);
                    (loss, operation)
                });
                match assessed.await {
                    Ok(assessed) => assessed,
                    Err(e) => return Answer::Failed(format!("Could not check the loss: {e}")),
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
                policy::Gate::Run => return Answer::Yes,
                policy::Gate::Refuse => return Answer::No(refusal(call, forced_push_allowed)),
                policy::Gate::Ask | policy::Gate::ConfirmLoss => {}
            }
            let again = match approval {
                Some(_) => "The repository changed while you were deciding.\n",
                None => "",
            };
            let warning = format!(
                "{again}{}\n{}\nThis cannot be undone.",
                call.display(),
                loss.describe()
            );
            match self.ask(request, Some(warning)).await {
                Answer::Yes => approval = Some(DestructiveApproval::answered(&operation)),
                other => return other,
            }
        }
        Answer::Failed("Not run: the repository keeps changing. Try again later.".to_string())
    }
}

fn refusal(call: &GitCall, forced_push_allowed: bool) -> String {
    let what = call.display();
    let why = if call.class == GitClass::ForcedPush && !forced_push_allowed {
        "it can overwrite the remote repository, and forced pushes are blocked"
    } else {
        "it can destroy work, and nobody can be asked to confirm it"
    };
    format!(
        "Refused: `{what}`: {why}. Do not look for another way to do the same. \
         Tell the user which command to run themselves, if it is needed."
    )
}
