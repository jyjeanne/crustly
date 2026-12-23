//! One round of tool execution: the tool calls of a single model reply, run
//! through the same stages every time.
//!
//! Each call goes: exposed by the tool profile? -> arguments plausible for
//! the schema? -> (read-only calls: cached result, else run concurrently) or
//! (others, one at a time: plan-evidence gate -> `[security]` policy ->
//! authorization, see `authorization` -> the user, if it asks -> run). Every
//! call produces exactly one `ToolResult` block, so the reply's tool uses
//! stay paired with results whatever happens, and one [`ToolCallRecord`] for
//! the middleware and the tool log.

use super::{
    has_mutating_capability, is_parallelizable, plan_completion_rejection, AgentService,
    RequestOptions, RequestTools, ToolApprovalInfo,
};
use crate::llm::agent::authorization::{
    classify, edited_path, gate, ExecutionAuthorization, Gate, Operation, RunAuthority,
};
use crate::llm::agent::middleware::ToolCallRecord;
use crate::llm::agent::tool_profile::ToolSelection;
use crate::llm::provider::ContentBlock;
use crate::llm::tools::cache::CacheKey;
use crate::llm::tools::schema_check::{check_arguments, describe_arguments};
use crate::llm::tools::{ToolCapability, ToolError, ToolExecutionContext, ToolResult};
use futures::future::join_all;
use serde_json::Value;
use std::sync::Arc;

/// A tool call from the model: id, registered (canonical) name, arguments.
pub(super) type ToolUse = (String, String, Value);

/// What one round of tool execution produced.
pub(super) struct ToolRound {
    /// One `ToolResult` block per call, to send back to the model.
    pub results: Vec<ContentBlock>,
    /// One record per call, in execution order.
    pub records: Vec<ToolCallRecord>,
}

impl ToolRound {
    fn push(&mut self, (block, record): (ContentBlock, ToolCallRecord)) {
        self.results.push(block);
        self.records.push(record);
    }

    /// A call answered without running the tool.
    fn refuse(&mut self, tool_id: String, name: String, input: Value, message: String) {
        self.push(refused(tool_id, name, input, message));
    }

    /// A call that lacked permission.
    fn deny(&mut self, tool_id: String, name: String, input: Value, message: String) {
        let (block, mut record) = refused(tool_id, name, input, message);
        record.denied = true;
        self.push((block, record));
    }
}

fn refused(
    tool_id: String,
    name: String,
    input: Value,
    message: String,
) -> (ContentBlock, ToolCallRecord) {
    (
        ContentBlock::ToolResult {
            tool_use_id: tool_id,
            content: message,
            is_error: Some(true),
        },
        ToolCallRecord {
            name,
            input,
            success: false,
            denied: false,
        },
    )
}

/// Turn a tool's outcome into its result block and record. When the tool
/// rejected its arguments, the expected arguments are appended so the model
/// can correct the call.
fn completed(
    tool_id: String,
    name: String,
    input: Value,
    outcome: std::result::Result<ToolResult, ToolError>,
    schema: Option<&Value>,
) -> (ContentBlock, ToolCallRecord) {
    let denied = matches!(
        &outcome,
        Err(ToolError::PermissionDenied(_) | ToolError::ApprovalRequired(_))
    );
    let (content, success) = match outcome {
        Ok(result) if result.success => (result.output, true),
        Ok(result) => {
            let error = result
                .error
                .unwrap_or_else(|| "Tool execution failed".to_string());
            // A failed command puts what it printed in `output`: without it
            // the model was told "exited with code 101" and nothing more.
            let message = match result.output.trim() {
                "" => error,
                output => format!("{error}\n{output}"),
            };
            (message, false)
        }
        Err(e @ (ToolError::InvalidInput(_) | ToolError::Json(_))) => {
            let mut message = format!("Tool execution error: {e}");
            if let Some(schema) = schema {
                message.push_str(&format!(
                    "\nExpected arguments for {name}: {}",
                    describe_arguments(schema)
                ));
            }
            (message, false)
        }
        Err(e) => (format!("Tool execution error: {e}"), false),
    };
    (
        ContentBlock::ToolResult {
            tool_use_id: tool_id,
            content,
            is_error: Some(!success),
        },
        ToolCallRecord {
            name,
            input,
            success,
            denied,
        },
    )
}

/// Why an approved proposal does not cover a call.
fn outside_proposal(operation: Operation) -> &'static str {
    match operation {
        Operation::UnplannedEdit => "the approved proposal does not list this file",
        Operation::Destructive => "deleting, renaming, replacing or emptying a file always asks",
        Operation::PlannedEdit | Operation::Other => "the approved proposal covers file edits only",
    }
}

impl AgentService {
    /// Run the tool calls of one model reply.
    ///
    /// `mutating_evidence` counts successful mutating calls since the last
    /// accepted plan-task completion (see `plan_completion_rejection`).
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn execute_tool_round(
        &self,
        tool_uses: Vec<ToolUse>,
        selection: &ToolSelection,
        tools: &RequestTools,
        tool_context: &ToolExecutionContext,
        mutating_evidence: &mut usize,
        round: usize,
        options: &RequestOptions,
    ) -> ToolRound {
        let mut out = ToolRound {
            results: Vec::new(),
            records: Vec::new(),
        };

        // A read-only request refuses every call its tool does not declare
        // read-only: before anything else, so that no policy, approval, mode
        // or cached result is even consulted and the user is not asked.
        let ask = tool_context.ask_mode;
        let mut allowed = Vec::with_capacity(tool_uses.len());
        for (tool_id, name, input) in tool_uses {
            let refusal = if tool_context.read_only_mode {
                self.tool_registry.read_only_refusal(&name, &input, ask)
            } else {
                None
            };
            let Some(message) = refusal else {
                allowed.push((tool_id, name, input));
                continue;
            };
            tracing::warn!(
                "Refused '{}' in session {} ({}): {}",
                name,
                tool_context.session_id,
                if ask { "Ask mode" } else { "read-only" },
                crate::llm::tools::registry::preview_input(&input)
            );
            out.deny(tool_id, name, input, message);
        }
        let tool_uses = allowed;

        // A tool the profile does not expose gets an error result instead
        // of running: the model only learned its name some other way (an
        // earlier turn, a hallucination), and the core profile exists to
        // keep it out of the conversation.
        let (tool_uses, hidden): (Vec<_>, Vec<_>) = tool_uses
            .into_iter()
            .partition(|(_, name, _)| selection.exposes(name));
        for (tool_id, name, input) in hidden {
            tracing::warn!(
                "Model called '{}', which the {} tool profile does not expose",
                name,
                selection.label()
            );
            let available: Vec<&str> = tools.defs.iter().map(|t| t.name.as_str()).collect();
            let message = format!(
                "Tool '{}' is not available in this session. Use one of: {}.",
                name,
                available.join(", ")
            );
            out.refuse(tool_id, name, input, message);
        }

        // Arguments that cannot match the tool's schema are refused with the
        // expected arguments, instead of failing inside the tool with a
        // deserialization error a small model cannot act on.
        let mut runnable = Vec::with_capacity(tool_uses.len());
        for (tool_id, name, input) in tool_uses {
            let schema = self.tool_registry.get(&name).map(|t| t.input_schema());
            if let Some(schema) = &schema {
                if let Err(problem) = check_arguments(&input, schema) {
                    tracing::warn!("Refused '{}' call with bad arguments: {}", name, problem);
                    let message = format!(
                        "Invalid arguments for {name}: {problem}.\nExpected arguments: {}",
                        describe_arguments(schema)
                    );
                    out.refuse(tool_id, name, input, message);
                    continue;
                }
            }
            runnable.push((tool_id, name, input));
        }

        // Read-only, idempotent tools run concurrently; the rest one at a time.
        let (parallel, sequential): (Vec<_>, Vec<_>) = runnable
            .into_iter()
            .partition(|(_, name, _)| is_parallelizable(name));

        let parallel_futures: Vec<_> = parallel
            .into_iter()
            .map(|(tool_id, name, input)| {
                let registry = Arc::clone(&self.tool_registry);
                let cache = Arc::clone(&self.tool_cache);
                let ctx = tool_context.clone();
                async move {
                    // Results are cached per session to avoid redundant calls
                    // (T037 / T049). A cached result answers the call without
                    // running the tool, so check the permission policy here as
                    // well: every call faces the policy, not only the ones
                    // that reach `ToolRegistry::execute`.
                    let cache_key = CacheKey::from_tool(&name, &input);
                    if registry
                        .denial(&name, &input, &ctx.working_directory)
                        .is_none()
                    {
                        if let Some(cached) = cache.get(&cache_key) {
                            tracing::debug!("Cache hit for tool '{}'", name);
                            return completed(
                                tool_id,
                                name,
                                input,
                                Ok(ToolResult::success(cached)),
                                None,
                            );
                        }
                    }
                    let schema = registry.get(&name).map(|t| t.input_schema());
                    let outcome = registry.execute(&name, input.clone(), &ctx).await;
                    if let Ok(result) = &outcome {
                        if result.success {
                            cache.insert_for_tool(cache_key, result.output.clone());
                        }
                    }
                    completed(tool_id, name, input, outcome, schema.as_ref())
                }
            })
            .collect();
        for pair in join_all(parallel_futures).await {
            out.push(pair);
        }

        // Set when a tool with a mutating capability actually executes
        // (approved or auto), so read caches can be invalidated below.
        let mut mutating_tool_ran = false;
        let mut sequential = sequential.into_iter();
        while let Some((tool_id, name, input)) = sequential.next() {
            tracing::info!(
                "Executing tool '{}' (iteration {}/{})",
                name,
                round,
                self.max_tool_iterations
            );

            // A plan task may only be marked success=true with evidence
            // that its work happened (see plan_completion_rejection).
            if name == "plan" {
                if let Some(reason) = plan_completion_rejection(
                    &input,
                    *mutating_evidence,
                    &tool_context.working_directory,
                    tool_context.session_id,
                ) {
                    tracing::warn!(
                        "⚠️ Blocked a plan complete_task without evidence of work \
                         (mutating calls since last completion: {})",
                        mutating_evidence
                    );
                    out.refuse(tool_id, name, input, reason);
                    continue;
                }
            }

            let Some(tool) = self.tool_registry.get(&name) else {
                let outcome = Err(ToolError::NotFound(name.clone()));
                out.push(completed(tool_id, name, input, outcome, None));
                continue;
            };

            // The policy comes first: nothing below can permit what it
            // denies, and the user is not asked about it.
            let root = &tool_context.working_directory;
            if let Some(reason) = self.tool_registry.denial(&name, &input, root) {
                let outcome = Err(ToolError::PermissionDenied(reason));
                out.push(completed(tool_id, name, input, outcome, None));
                continue;
            }

            // `requires_approval` is a static property of the tool (bash
            // always returns true); what the request was started for, the
            // Auto Mode and the policy's allowlist decide whether this call
            // of it asks.
            let mut input = input;
            let mut run_context = tool_context.clone();
            let mut decision = Gate::Run;
            let mut operation = Operation::Other;
            let new_file = (name == "write_file")
                .then(|| edited_path(&input, root))
                .flatten()
                .filter(|path| !path.exists());
            if tool.requires_approval_for(&input) {
                // What still asks in a read-only request (an MCP tool the
                // user listed) asks every time: no mode and no allowlist
                // answers for the user.
                let authorization = if tool_context.read_only_mode {
                    ExecutionAuthorization::Interactive
                } else {
                    ExecutionAuthorization::resolve(&options.authority, &self.auto_mode())
                };
                operation = {
                    let created = self.created_files.lock().unwrap_or_else(|e| e.into_inner());
                    classify(&name, &input, &options.authority, root, &created)
                };
                let trusted =
                    !tool_context.read_only_mode && self.tool_registry.is_trusted(&name, &input);
                decision = gate(&authorization, operation, trusted);
                tracing::info!(
                    "Authorization: {} - {} is {:?}: {:?}",
                    authorization.name(),
                    name,
                    operation,
                    decision
                );
                if decision == Gate::Run {
                    // This one call is approved.
                    run_context.auto_approve = true;
                    // The user approved a change of this file, not a second
                    // file next to it.
                    let by_scope = !matches!(
                        authorization,
                        ExecutionAuthorization::Interactive | ExecutionAuthorization::Unattended
                    );
                    if by_scope && name == "edit_file" {
                        input["create_backup"] = Value::Bool(false);
                    }
                }
            }
            if decision == Gate::Ask {
                let outside_proposal = matches!(options.authority, RunAuthority::Proposal(_))
                    .then(|| outside_proposal(operation).to_string());
                let Some(approval_callback) = &self.approval_callback else {
                    tracing::warn!(
                        "Tool '{}' requires approval but no approval callback configured",
                        name
                    );
                    let message = match outside_proposal {
                        Some(why) => format!("Refused: {why}, and nobody can be asked."),
                        None => "Tool requires approval but no approval mechanism configured"
                            .to_string(),
                    };
                    out.deny(tool_id, name, input, message);
                    continue;
                };

                let preview = if tool_context.read_only_mode {
                    tool.read_only_preview(&input)
                } else {
                    tool.approval_preview(&input).await
                };
                let info = ToolApprovalInfo {
                    tool_name: name.clone(),
                    tool_description: tool.description().to_string(),
                    tool_input: input.clone(),
                    capabilities: tool
                        .capabilities()
                        .iter()
                        .map(|c| format!("{:?}", c))
                        .collect(),
                    preview,
                    outside_proposal,
                };
                // Log the inputs: for `bash` the command decides whether the
                // allowlist trusts it, and without it a prompt here is
                // impossible to explain.
                tracing::info!(
                    "Requesting user approval for tool '{}' with input {}",
                    name,
                    crate::llm::tools::registry::preview_input(&input)
                );
                let answer = tokio::select! {
                    answer = approval_callback(info) => answer,
                    _ = options.cancel.cancelled() => {
                        // Answer this call and every remaining one so each
                        // tool use still has its result.
                        let message = "Not run: the user cancelled the request".to_string();
                        out.refuse(tool_id, name, input, message.clone());
                        for (tool_id, name, input) in sequential.by_ref() {
                            out.refuse(tool_id, name, input, message.clone());
                        }
                        break;
                    }
                };
                match answer {
                    Ok(true) => {
                        tracing::info!("User approved tool '{}'", name);
                        // The user approved this execution.
                        run_context.auto_approve = true;
                    }
                    Ok(false) => {
                        tracing::warn!("User denied approval for tool '{}'", name);
                        out.deny(
                            tool_id,
                            name,
                            input,
                            "User denied permission to execute this tool".to_string(),
                        );
                        continue;
                    }
                    Err(e) => {
                        tracing::error!("Approval callback error: {}", e);
                        out.refuse(
                            tool_id,
                            name,
                            input,
                            format!("Approval request failed: {}", e),
                        );
                        continue;
                    }
                }
            }

            let is_mutating = has_mutating_capability(&tool.capabilities());
            mutating_tool_ran |= is_mutating;
            let completes_plan_task = name == "plan"
                && input.get("operation").and_then(|v| v.as_str()) == Some("complete_task");
            let schema = tool.input_schema();
            let outcome = self
                .tool_registry
                .execute(&name, input.clone(), &run_context)
                .await;
            if let (Ok(result), "bash" | "powershell") = (&outcome, name.as_str()) {
                if let Some(command) = input.get("command").and_then(Value::as_str) {
                    self.record_check(tool_context.session_id, command, result)
                        .await;
                }
            }
            if matches!(&outcome, Ok(result) if result.success) {
                if is_mutating {
                    *mutating_evidence += 1;
                }
                if let Some(path) = new_file {
                    self.created_files
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .insert(path);
                }
                // Checkpoint: an accepted completion consumes the evidence,
                // so the NEXT task needs its own.
                if completes_plan_task {
                    *mutating_evidence = 0;
                }
            }
            out.push(completed(tool_id, name, input, outcome, Some(&schema)));
        }

        // A mutating tool (write_file, edit_file, bash, …) may have changed
        // the filesystem — drop cached results of every tool that reads it,
        // so the next read sees the current state instead of a stale entry
        // within its TTL. Which tools count as reads comes from their
        // declared capabilities, not a hardcoded name list; unknown tools are
        // invalidated too.
        if mutating_tool_ran {
            self.tool_cache.invalidate_matching(|tool_name| {
                self.tool_registry
                    .get(tool_name)
                    .is_none_or(|t| t.capabilities().contains(&ToolCapability::ReadFiles))
            });
        }

        out
    }
}
