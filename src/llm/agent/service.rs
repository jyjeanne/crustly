//! Agent Service Implementation
//!
//! Core service for managing AI agent conversations, coordinating between
//! LLM providers, context management, and data persistence.

use super::authorization::RunAuthority;
use super::budget::{
    calibration_from, tool_schema_tokens, ContextBudget, ContextUsage, DEFAULT_CONTEXT_WINDOW,
};
use super::chat_mode::ChatMode;
use super::compaction;
use super::context::{token_count, with_images, AgentContext};
use super::error::{AgentError, Result};
use super::images::{
    image_destination, plan_images, references, resolve_images, write_notes, Candidate, ImageCost,
    ImageRefusal, ImageTarget, Refused, VisionAnswers, VisionKey,
};
#[cfg(test)]
use super::middleware::tool_call_signature;
use super::middleware::{
    has_mutating_capability, EditClaimGuard, Limits, LoopGuard, Pipeline, ToolCallRecord,
};
use super::tool_profile::ToolSelection;
use crate::attachments::{AttachmentRef, PendingAttachment};
use crate::config::{PlanExecMode, ToolProfile, VerificationConfig};
use crate::db::repository::VerificationRepository;
use crate::git::GitService;
use crate::llm::agent::edit_set::recorder::TaskRecorder;
use crate::llm::provider::router::ModelRouter;
use crate::llm::provider::{
    ContentBlock, ContentDelta, LLMRequest, LLMResponse, Message, PerfMetrics, Provider,
    ProviderStream, Role, StopReason, StreamEvent, TokenUsage, Tool,
};
use crate::llm::tools::cache::{ToolResultCache, ToolTtlConfig};
use crate::llm::tools::{FileReadCache, ToolExecutionContext, ToolRegistry};
use crate::memory::{MemoryStore, RecallRequest};
use crate::services::{MessageService, ServiceContext, SessionService};
use crate::verification::engine::{Scope, Watcher};
use futures::StreamExt as _;
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

mod base_map;
mod events;
pub mod gate;
mod git_gate;
mod run;
pub(crate) mod subagents;
mod tool_round;

pub use events::{AgentEvent, ToolOutcome, ToolStatus};

pub use base_map::{BaseMapOptions, DEFAULT_WAIT};

/// Prefixed to the answer when a response carried no visible text and its
/// reasoning was surfaced as a fallback (see `final_text_and_thinking`). Makes
/// it obvious the body is the model's raw reasoning, not a finished answer.
const REASONING_ONLY_NOTICE: &str =
    "_⚠️ This model returned only its reasoning, not a final answer. Showing the reasoning below._";

/// Outcome of resolving a final response's text (see `final_text_and_thinking`).
///
/// `stored` and `display` differ only in the reasoning-only fallback: `display`
/// carries the `REASONING_ONLY_NOTICE` banner for the UI, while `stored` holds
/// the raw text that is persisted and replayed into model context - the banner
/// must never leak into the conversation history the model sees.
struct FinalText {
    /// What to persist and feed back to the model as prior assistant text.
    stored: String,
    /// What to show the user for this turn (may carry a UI-only notice).
    display: String,
    /// Separate collapsed thinking panel, if any.
    thinking: Option<String>,
}

/// How many times one round is retried after the provider reports that the
/// prompt overflowed its context window, each time after freeing more context.
const MAX_OVERFLOW_RETRIES: usize = 2;

/// The tool schemas of one request, counted once: they do not change while
/// the request runs.
struct RequestTools {
    defs: Vec<Tool>,
    tokens: u32,
}

impl RequestTools {
    fn new(defs: Vec<Tool>) -> Self {
        let tokens = tool_schema_tokens(&defs);
        Self { defs, tokens }
    }
}

/// Gate for `plan complete_task` calls: marking a task `success=true` must be
/// backed by evidence that work actually happened. gemma4 was observed
/// rubber-stamping half a plan - real code for tasks 1-2, then bare
/// `complete_task` calls for tasks 3-4 with zero tool activity in between,
/// leaving a "Completed" plan whose work was never done.
///
/// Returns `Some(rejection message)` when the call must be refused, `None`
/// when it may proceed. A completion is allowed when any of these hold:
/// - any mutating tool (file write, shell, ...) succeeded since the previous
///   task completion in this agent loop (`mutating_evidence > 0`);
/// - the call lists `artifacts` and every listed path exists on disk
///   (verifiable work done earlier or outside this loop);
/// - the task's type is `Research`, which legitimately changes nothing;
/// - the completion is `success=false` (or `skip_task`) - honest failure is
///   always allowed, only unearned success is not.
fn plan_completion_rejection(
    input: &Value,
    mutating_evidence: usize,
    working_directory: &std::path::Path,
    session_id: Uuid,
) -> Option<String> {
    if input.get("operation").and_then(|v| v.as_str()) != Some("complete_task") {
        return None;
    }
    if input.get("success").and_then(|v| v.as_bool()) != Some(true) {
        return None;
    }
    if mutating_evidence > 0 {
        return None;
    }

    // Claimed artifacts count as evidence - but only if they verifiably exist.
    if let Some(artifacts) = input.get("artifacts").and_then(|v| v.as_array()) {
        if !artifacts.is_empty() {
            let missing: Vec<&str> = artifacts
                .iter()
                .filter_map(|a| a.as_str())
                .filter(|p| {
                    let path = std::path::Path::new(p);
                    let abs = if path.is_absolute() {
                        path.to_path_buf()
                    } else {
                        working_directory.join(path)
                    };
                    !abs.exists()
                })
                .collect();
            if missing.is_empty() {
                return None;
            }
            return Some(format!(
                "Refusing to mark this task complete: the claimed artifacts do not exist \
                 on disk: {}. Create them first, correct the paths, or complete with \
                 success=false and explain what went wrong.",
                missing.join(", ")
            ));
        }
    }

    // Research tasks legitimately complete without modifying anything.
    if let Some(order) = input.get("task_order").and_then(|v| v.as_u64()) {
        let plan_file = working_directory.join(format!(".crustly_plan_{}.json", session_id));
        if let Ok(content) = std::fs::read_to_string(&plan_file) {
            if let Ok(plan) = serde_json::from_str::<crate::plan::PlanDocument>(&content) {
                if let Some(task) = plan.tasks.iter().find(|t| t.order == order as usize) {
                    if matches!(task.task_type, crate::plan::TaskType::Research) {
                        return None;
                    }
                }
            }
        }
    }

    Some(
        "Refusing to mark this task complete: no file or shell changes have been observed \
         since the previous task completed, so there is no evidence the task's work was \
         actually done. Either: (1) perform the task's work first, (2) list the files the \
         task produced in `artifacts` so they can be verified on disk, (3) complete with \
         success=false and explain what went wrong, or (4) use skip_task if the task is \
         not applicable."
            .to_string(),
    )
}

/// Returns true for read-only, idempotent tools that can run concurrently.
pub fn is_parallelizable(tool_name: &str) -> bool {
    matches!(
        tool_name,
        "read_file"
            | "glob"
            | "grep"
            | "repo_map"
            | "ls"
            | "web_search"
            | "lsp_hover"
            | "lsp_diagnostics"
            | "lsp_references"
            | "http_get"
    )
}

/// Who asks for an approval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requester {
    /// The user's session the call belongs to. A sub-agent works in a session
    /// of its own; this is the one it works for.
    pub session_id: Uuid,
    /// The sub-agent or role that wants to make the call, if it is not the
    /// main agent.
    pub agent: Option<String>,
}

/// Tool approval request information
#[derive(Debug, Clone)]
pub struct ToolApprovalInfo {
    pub requester: Requester,
    /// Tool name
    pub tool_name: String,
    /// Tool description
    pub tool_description: String,
    /// Tool input parameters
    pub tool_input: Value,
    /// Tool capabilities
    pub capabilities: Vec<String>,
    /// What the call will do, when the tool can say (see `Tool::approval_preview`).
    pub preview: Option<String>,
    /// Why an approved proposal does not cover this call. Only set while one
    /// is applied; the user can then also stop and revise it.
    pub outside_proposal: Option<String>,
    /// What the call would destroy. Its prompt is the only thing that can
    /// permit it.
    pub warning: Option<String>,
}

/// `[agent.ask] max_tool_rounds` when it is not configured.
const DEFAULT_ASK_ROUNDS: usize = 12;

/// How one request runs, besides its message and model.
#[derive(Default)]
pub struct RequestOptions {
    /// Limited to read-only calls. An Ask request is, whatever this says:
    /// see [`Self::is_read_only`].
    pub read_only: bool,
    /// The chat mode the message was sent in, fixed for the request.
    pub mode: ChatMode,
    /// Images that go with the message, already stored.
    pub attachments: Vec<PendingAttachment>,
    /// The only tools this request may use, among those it would have. Any
    /// other call is refused.
    pub allowed_tools: Option<Vec<String>>,
    /// Receives the events of the request. Set, the replies are streamed.
    pub events: Option<mpsc::UnboundedSender<AgentEvent>>,
    /// Without `events`: receives [`AgentEvent::FilesChanged`] and nothing
    /// else, for a run whose text nobody follows.
    pub(crate) changes: Option<mpsc::UnboundedSender<AgentEvent>>,
    /// Ends the request with [`AgentError::Cancelled`] at the next model
    /// call, approval prompt or round boundary.
    pub cancel: CancellationToken,
    /// What the request was started for (see `authorization`).
    pub authority: RunAuthority,
    /// Nobody follows this request (a background sub-agent): it cannot
    /// confirm the loss of work.
    pub(crate) background: bool,
    /// The plan this request carries out, for its checkpoint.
    pub step: crate::git::PlanStep,
    /// Records what the request changes; made for it when there is none.
    pub(crate) recorder: Option<Arc<TaskRecorder>>,
    /// Ends the run after the round in which a tool sets it.
    pub(crate) ended: Option<Arc<std::sync::atomic::AtomicBool>>,
    /// At a limit, offer this tool alone for one last call, instead of
    /// asking for an answer without tools.
    pub(crate) last_call: Option<String>,
    /// Wall time and tokens this request may use, instead of the service's
    /// own limits.
    pub(crate) limits: Option<(Option<Duration>, Option<u32>)>,
    /// Which checks end the request, when verification is on.
    pub verify: gate::GateMode,
    /// The request corrects failed checks: the gate that found them.
    pub(crate) correcting: Option<gate::RunGate>,
}

impl RequestOptions {
    /// Whether only read-only calls may run.
    pub fn is_read_only(&self) -> bool {
        self.read_only || self.mode == ChatMode::Ask
    }
}

/// Asks the user about one call: true if approved, false if denied. It only
/// asks: whether to ask is decided before (`authorization::gate`).
pub type ApprovalCallback = Arc<
    dyn Fn(ToolApprovalInfo) -> Pin<Box<dyn Future<Output = Result<bool>> + Send>> + Send + Sync,
>;

/// Agent Service for managing AI conversations
pub struct AgentService {
    /// LLM provider
    provider: Arc<dyn Provider>,

    /// Service context for database operations
    context: ServiceContext,

    /// Tool registry for executing tools
    tool_registry: Arc<ToolRegistry>,

    /// Maximum tool execution iterations
    max_tool_iterations: usize,

    /// Maximum tool rounds of an Ask request, below the one above
    ask_rounds: usize,

    /// Consecutive tool rounds without text before the model must answer;
    /// `None` = no limit
    max_silent_rounds: Option<usize>,

    /// The most tokens of one reply, by model
    reply_limits: super::budget::ReplyLimits,

    /// System prompt template
    default_system_prompt: Option<String>,

    /// Whether to auto-approve tool execution: the same as FullAuto
    auto_approve_tools: bool,

    /// The Auto Mode, shared with the TUI and read for every tool call.
    auto_mode: Option<Arc<std::sync::Mutex<PlanExecMode>>>,

    /// Files `write_file` brought into existence in this session.
    created_files: std::sync::Mutex<std::collections::HashSet<std::path::PathBuf>>,

    /// Callback for requesting tool approval from user
    approval_callback: Option<ApprovalCallback>,

    /// Working directory for tool execution
    working_directory: std::path::PathBuf,

    /// Optional model router for tier-based model selection (T046)
    model_router: Option<ModelRouter>,

    /// Session-scoped tool result cache (T037)
    tool_cache: Arc<ToolResultCache>,

    /// Session-scoped file-read cache backing "prior read" enforcement in
    /// edit_file/write_file/apply_patch (see `file_read_cache` module
    /// docs). One `AgentService` instance is one session (matches
    /// `tool_cache`'s treatment above), so a plain shared field - rather
    /// than a map keyed by session_id - is enough for reads to persist
    /// across every `send_message*` call on this instance.
    file_read_cache: Arc<FileReadCache>,

    /// Long-term memory for recall before each request (docs/improve-memory.md
    /// §9.1). `None` for sub-agents and when `[memory] long_term` is off.
    memory: Option<Arc<MemoryStore>>,

    /// Whether this service may wire a SubAgentLauncher into tool contexts.
    /// Always false for services created by AgentServiceLauncher to prevent
    /// recursive sub-agent spawning.
    allow_sub_agents: bool,

    /// Which tool schemas requests carry (see `tool_profile`).
    tool_profile: ToolProfile,

    /// Tools exposed on top of the core set when the core profile applies.
    extra_tools: Vec<String>,

    /// Each MCP server's `expose` setting, for servers not offered with
    /// every profile.
    mcp_exposure: Vec<(String, crate::config::McpExpose)>,

    /// Shorter system prompt used while only the core tools are exposed, so
    /// the prompt does not describe tools the model cannot call.
    core_system_prompt: Option<String>,

    /// Provider prompt tokens per estimated token, learned from responses
    /// (see `budget::calibration_from`). Reset when the provider changes.
    token_calibration: std::sync::Mutex<f64>,

    /// Wall-clock cap for one request (`[agent] max_wall_time_secs`).
    max_wall_time: Option<Duration>,

    /// Input + output token cap for one request (`[agent] max_request_tokens`).
    max_request_tokens: Option<u32>,

    /// Whether and how Crustly checks what a request changed (see `gate`).
    verification: VerificationSetup,

    /// Made from `verification` when first needed, or the parent's.
    verifier: std::sync::OnceLock<Arc<gate::Verifier>>,

    /// Whether project notes (AGENTS.md, CLAUDE.md, `.crustly/memory.md`...)
    /// are added to the system prompt (see `project_memory`).
    project_notes: bool,

    /// The ranked outline of the repository in the system prompt, when it is
    /// enabled (see `base_map`).
    base_map: Option<base_map::BaseMap>,

    /// Whether requests that edited files or ran several tool rounds are
    /// logged to `.crustly/progress.md` (see `project_memory`).
    progress_file: bool,

    /// Where each request stops extending the previous one (spec §5.2).
    prefix: Arc<super::prefix::PrefixTracker>,

    /// When set, the only tools the model may use (a sub-agent profile),
    /// overriding `tool_profile`.
    tool_allowlist: Option<Vec<String>>,

    /// Provider a round falls back to when the main one fails or overflows.
    fallback: Option<Fallback>,

    /// The sub-agents started through the `agent` tool, and how many may
    /// run at once.
    subagents: Arc<subagents::SubAgentManager>,

    /// Sub-agent profiles by name (see `profiles`).
    profiles: Arc<std::collections::BTreeMap<String, super::profiles::AgentProfile>>,

    /// Creates the provider a profile names (`provider`).
    provider_factory: Option<ProviderFactory>,

    /// `[privacy] allow_images`: images may go to remote providers.
    allow_images: bool,

    /// What the user said about models nobody knows to read images.
    vision_answers: VisionAnswers,

    /// `[git]`.
    git_config: crate::config::GitConfig,

    /// Checkpoints and what surrounds them; without it only the policy on
    /// git operations applies.
    git: Option<Arc<GitService>>,
}

/// What the [`gate::Verifier`] of a service is made from.
struct VerificationSetup {
    config: VerificationConfig,
    key_variables: Vec<String>,
    callback: Option<gate::TrustCallback>,
    trust_all: bool,
    watcher: Option<Arc<dyn Watcher>>,
}

/// Creates a provider from its configuration name (`anthropic`, `ollama`,
/// the name of an OpenAI-compatible instance...).
pub type ProviderFactory = Arc<dyn Fn(&str) -> anyhow::Result<Arc<dyn Provider>> + Send + Sync>;

/// A provider to fall back to (`[fallback]` config).
#[derive(Clone)]
pub struct Fallback {
    pub provider: Arc<dyn Provider>,
    /// Fall back when the main provider is unreachable, rate-limited, times
    /// out or returns a server error.
    pub on_error: bool,
    /// Fall back when the prompt overflows the main model's window and
    /// compaction cannot free enough of it.
    pub on_overflow: bool,
}

/// Route a streaming `TextDelta` through `<think>` tag detection.
///
/// Text outside `<think>` blocks is appended to `text_buf` and forwarded via
/// `events` for live TUI rendering. Text inside `<think>` blocks is
/// accumulated in `thinking_buf` and suppressed from `events`, so the user
/// never sees raw reasoning tags during streaming.
///
/// `in_think` carries state between calls (tag may span multiple deltas).
fn route_text_delta(
    input: &str,
    in_think: &mut bool,
    text_buf: &mut String,
    thinking_buf: &mut String,
    events: Option<&mpsc::UnboundedSender<AgentEvent>>,
) {
    const OPEN: &str = "<think>";
    const CLOSE: &str = "</think>";

    let mut remaining = input;
    loop {
        if *in_think {
            if let Some(pos) = remaining.find(CLOSE) {
                thinking_buf.push_str(&remaining[..pos]);
                remaining = &remaining[pos + CLOSE.len()..];
                *in_think = false;
            } else {
                // Rest of delta is thinking content.
                thinking_buf.push_str(remaining);
                break;
            }
        } else {
            if let Some(pos) = remaining.find(OPEN) {
                let before = &remaining[..pos];
                if !before.is_empty() {
                    text_buf.push_str(before);
                    if let Some(tx) = events {
                        let _ = tx.send(AgentEvent::Text(before.to_string()));
                    }
                }
                remaining = &remaining[pos + OPEN.len()..];
                *in_think = true;
            } else {
                // No more tags — forward remaining text.
                if !remaining.is_empty() {
                    text_buf.push_str(remaining);
                    if let Some(tx) = events {
                        let _ = tx.send(AgentEvent::Text(remaining.to_string()));
                    }
                }
                break;
            }
        }
    }
}

/// Apply accumulated `input_json_delta` fragments to a streamed tool-use block.
///
/// Anthropic streams tool-call arguments as `InputJsonDelta` fragments *after*
/// the `ContentBlockStart`, which itself carries an empty `input: {}`. Without
/// merging the assembled JSON back in, the tool would be executed with `{}`
/// instead of its real arguments. A no-op for providers (OpenAI, Ollama) that
/// deliver a fully-formed `input` in the `ContentBlockStart` and never emit
/// `InputJsonDelta`.
fn apply_streamed_tool_input(block: ContentBlock, json_buf: &str) -> ContentBlock {
    if let ContentBlock::ToolUse { id, name, input } = block {
        if json_buf.trim().is_empty() {
            return ContentBlock::ToolUse { id, name, input };
        }
        let merged = match serde_json::from_str(json_buf) {
            Ok(value) => value,
            Err(e) => {
                tracing::warn!(
                    "Failed to parse streamed tool arguments for '{}': {} ({} bytes)",
                    name,
                    e,
                    json_buf.len()
                );
                // Kept as text, so the call is refused as not being an
                // object instead of running with the empty start input.
                serde_json::Value::String(json_buf.to_string())
            }
        };
        ContentBlock::ToolUse {
            id,
            name,
            input: merged,
        }
    } else {
        block
    }
}

/// The error of a stream that failed after `partial` text had arrived: an
/// [`ProviderError::IncompleteResponse`] carrying that text, so the caller
/// can store it marked incomplete. A failure before any text keeps its own
/// kind (a timeout before the first token can still go to `[fallback]`).
/// The tool calls of an interrupted reply are dropped: none is executed.
fn interrupted(
    error: crate::llm::provider::ProviderError,
    partial: &str,
) -> crate::llm::provider::ProviderError {
    use crate::llm::provider::ProviderError;
    match error {
        ProviderError::IncompleteResponse { reason, .. } => ProviderError::IncompleteResponse {
            reason,
            partial_text: partial.to_string(),
        },
        other if !partial.is_empty() => ProviderError::IncompleteResponse {
            reason: other.to_string(),
            partial_text: partial.to_string(),
        },
        other => other,
    }
}

/// The visible text of the reply being streamed, readable after the call
/// was dropped: cancelling a request (`Esc`) drops the provider future, and
/// with it the text assembled so far (review item M-17). The run clears it
/// around each call, so it holds text only while a reply is in flight.
#[derive(Clone, Default)]
pub(crate) struct PartialReply(Arc<std::sync::Mutex<String>>);

impl PartialReply {
    fn push(&self, text: &str) {
        if let Ok(mut buf) = self.0.lock() {
            buf.push_str(text);
        }
    }

    pub(crate) fn clear(&self) {
        if let Ok(mut buf) = self.0.lock() {
            buf.clear();
        }
    }

    pub(crate) fn take(&self) -> String {
        self.0
            .lock()
            .map(|mut buf| std::mem::take(&mut *buf))
            .unwrap_or_default()
    }
}

/// Consume a [`ProviderStream`] and assemble a complete [`LLMResponse`].
///
/// While consuming the stream, text deltas are optionally forwarded to
/// `events` so the TUI can render partial output in real time. Text inside
/// `<think>…</think>` blocks is routed to the thinking buffer and suppressed
/// from `events`.
async fn drain_stream_to_response(
    stream: ProviderStream,
    events: Option<&mpsc::UnboundedSender<AgentEvent>>,
    model_name: &str,
    partial: Option<&PartialReply>,
) -> crate::llm::provider::Result<LLMResponse> {
    use crate::llm::provider::ProviderError;

    let mut response_id = format!("stream-{}", Uuid::new_v4());
    let mut text_buf = String::new();
    let mut thinking_buf = String::new();
    let mut tool_uses: Vec<ContentBlock> = Vec::new();
    let mut stop_reason: Option<StopReason> = None;
    let mut usage = TokenUsage {
        input_tokens: 0,
        output_tokens: 0,
    };
    let mut perf_metrics: Option<PerfMetrics> = None;

    // A ToolUse block assembled from ContentBlockStart + ContentBlockStop.
    let mut pending_tool: Option<ContentBlock> = None;
    // Accumulates `input_json_delta` fragments for the currently-open tool-use
    // block (Anthropic streams tool arguments this way). Applied on stop.
    let mut pending_tool_json = String::new();

    // Tracks whether we are currently inside a `<think>…</think>` block while
    // routing TextDelta events from tag-based reasoning models (e.g. Ollama
    // DeepSeek-R1, QwQ-32B).
    let mut in_think_block = false;

    futures::pin_mut!(stream);
    while let Some(event_result) = stream.next().await {
        let event = match event_result {
            Ok(event) => event,
            Err(error) => return Err(interrupted(error, &text_buf)),
        };
        match event {
            StreamEvent::MessageStart { message } => {
                response_id = message.id.clone();
            }
            StreamEvent::ContentBlockStart { content_block, .. } => {
                if matches!(content_block, ContentBlock::ToolUse { .. }) {
                    pending_tool = Some(content_block);
                    pending_tool_json.clear();
                }
            }
            StreamEvent::ContentBlockStop { .. } => {
                if let Some(tool) = pending_tool.take() {
                    tool_uses.push(apply_streamed_tool_input(tool, &pending_tool_json));
                    pending_tool_json.clear();
                }
            }
            StreamEvent::ContentBlockDelta { delta, .. } => match delta {
                ContentDelta::TextDelta { ref text } if !text.is_empty() => {
                    // Route through <think> tag detector: thinking content is
                    // suppressed from chunk_tx, visible text is forwarded.
                    let before = text_buf.len();
                    route_text_delta(
                        text,
                        &mut in_think_block,
                        &mut text_buf,
                        &mut thinking_buf,
                        events,
                    );
                    if let (Some(partial), Some(added)) = (partial, text_buf.get(before..)) {
                        partial.push(added);
                    }
                }
                ContentDelta::ThinkingDelta { ref thinking } if !thinking.is_empty() => {
                    thinking_buf.push_str(thinking);
                }
                // Tool-argument fragments for the open tool-use block
                // (Anthropic). Accumulated and parsed at ContentBlockStop.
                ContentDelta::InputJsonDelta { ref partial_json } if pending_tool.is_some() => {
                    pending_tool_json.push_str(partial_json);
                }
                _ => {}
            },
            StreamEvent::MessageDelta {
                delta,
                usage: u,
                perf_metrics: pm,
            } => {
                stop_reason = delta.stop_reason;
                usage = u;
                perf_metrics = pm;
            }
            StreamEvent::MessageStop => break,
            // Propagate provider-emitted error events as hard errors.
            StreamEvent::Error { error } => {
                return Err(interrupted(ProviderError::StreamError(error), &text_buf));
            }
            StreamEvent::Ping => {}
        }
    }

    // Flush any tool use block that arrived without a matching ContentBlockStop
    // (e.g. stream truncated or provider omitted the stop event).
    if let Some(tool) = pending_tool.take() {
        tool_uses.push(apply_streamed_tool_input(tool, &pending_tool_json));
    }

    // Fallback: if `route_text_delta` did not extract any thinking (no <think>
    // tags seen during streaming but text contains them — e.g. non-streaming
    // path or partial-tag boundary edge case), extract from the assembled
    // text buffer. This is a no-op when in-stream routing already populated
    // `thinking_buf`.
    if thinking_buf.is_empty() && !text_buf.is_empty() {
        let (tag_thinking, cleaned) = crate::llm::provider::extract_think_tags(&text_buf);
        if !tag_thinking.is_empty() {
            thinking_buf = tag_thinking;
            text_buf = cleaned;
        }
    }

    let mut content: Vec<ContentBlock> = Vec::new();
    if !thinking_buf.is_empty() {
        content.push(ContentBlock::Thinking {
            thinking: thinking_buf,
        });
    }
    if !text_buf.is_empty() {
        content.push(ContentBlock::Text { text: text_buf });
    }
    content.extend(tool_uses);

    Ok(LLMResponse {
        id: response_id,
        model: model_name.to_string(),
        content,
        stop_reason,
        usage,
        cache_metrics: None,
        perf_metrics,
    })
}

/// The user message as it goes into the context: the recall block, when there
/// is one, as its own text block in front of the user's text. The block is for
/// this request only and is never stored (docs/improve-memory.md D5). Images
/// come first, as in the turns rebuilt from the database.
fn user_turn(block: Option<String>, images: Vec<AttachmentRef>, text: &str) -> Message {
    let mut content = with_images(images, text.to_string());
    if let Some(text) = block {
        let at = content
            .iter()
            .position(|b| matches!(b, ContentBlock::Text { .. }))
            .unwrap_or(content.len());
        content.insert(at, ContentBlock::Text { text });
    }
    Message {
        role: Role::User,
        content,
    }
}

/// Whether the images of a new message may be sent.
fn check_attachments(
    attachments: &[PendingAttachment],
    target: &ImageTarget,
) -> std::result::Result<(), ImageRefusal> {
    let candidates: Vec<Candidate> = attachments
        .iter()
        .map(|a| Candidate {
            image: &a.reference,
            bytes: Some(a.size_bytes),
            current: true,
            dropped: false,
        })
        .collect();
    plan_images(&candidates, target)
        .map(|_| ())
        .map_err(|reason| ImageRefusal {
            reason,
            key: Box::new(target.key.clone()),
        })
}

impl AgentService {
    /// Create a new agent service
    pub fn new(provider: Arc<dyn Provider>, context: ServiceContext) -> Self {
        Self {
            provider,
            context,
            tool_registry: Arc::new(ToolRegistry::new()),
            max_tool_iterations: 10,
            max_silent_rounds: Some(super::middleware::DEFAULT_MAX_SILENT_ROUNDS),
            reply_limits: super::budget::ReplyLimits::default(),
            default_system_prompt: None,
            auto_approve_tools: false,
            ask_rounds: DEFAULT_ASK_ROUNDS,
            auto_mode: None,
            created_files: Default::default(),
            approval_callback: None,
            working_directory: std::env::current_dir().unwrap_or_default(),
            model_router: None,
            tool_cache: Arc::new(ToolResultCache::new(ToolTtlConfig::default())),
            file_read_cache: Arc::new(FileReadCache::new()),
            allow_sub_agents: true,
            tool_profile: ToolProfile::Full,
            extra_tools: Vec::new(),
            mcp_exposure: Vec::new(),
            core_system_prompt: None,
            token_calibration: std::sync::Mutex::new(1.0),
            max_wall_time: None,
            max_request_tokens: None,
            verification: VerificationSetup {
                config: VerificationConfig {
                    enabled: false,
                    ..Default::default()
                },
                key_variables: Vec::new(),
                callback: None,
                trust_all: false,
                watcher: None,
            },
            verifier: std::sync::OnceLock::new(),
            project_notes: false,
            base_map: None,
            memory: None,
            progress_file: false,
            prefix: Arc::default(),
            tool_allowlist: None,
            fallback: None,
            subagents: Arc::new(subagents::SubAgentManager::new(1)),
            profiles: Arc::new(super::profiles::builtin_profiles()),
            provider_factory: None,
            allow_images: false,
            vision_answers: VisionAnswers::default(),
            git_config: crate::config::GitConfig::default(),
            git: None,
        }
    }

    /// Rounds of tool calls per Ask request (`[agent.ask] max_tool_rounds`).
    pub fn with_ask_rounds(mut self, max: usize) -> Self {
        self.ask_rounds = max.max(1);
        self
    }

    /// Set `[privacy] allow_images`: whether images may be sent to remote
    /// providers (default: no).
    pub fn with_images_allowed(mut self, allow: bool) -> Self {
        self.allow_images = allow;
        self
    }

    /// Let profiles run on another provider than the active one
    /// (`[subagents.profiles.<name>] provider`).
    pub fn with_provider_factory(mut self, factory: ProviderFactory) -> Self {
        self.provider_factory = Some(factory);
        self
    }

    /// Limit the model to exactly these tools (a sub-agent profile).
    pub fn with_tool_allowlist(mut self, tools: Vec<String>) -> Self {
        self.tool_allowlist = Some(tools);
        self
    }

    /// Fall back to another provider when the main one fails or overflows.
    pub fn with_fallback(mut self, fallback: Fallback) -> Self {
        self.fallback = Some(fallback);
        self
    }

    /// Run at most `max_concurrent` sub-agents at a time, with `profiles`.
    pub fn with_subagents(
        mut self,
        max_concurrent: usize,
        profiles: std::collections::BTreeMap<String, super::profiles::AgentProfile>,
    ) -> Self {
        self.subagents = Arc::new(subagents::SubAgentManager::new(max_concurrent));
        self.profiles = Arc::new(profiles);
        self
    }

    /// Cap one request's wall-clock time and tokens. When a cap is reached
    /// the model is asked to answer from the work done so far.
    pub fn with_request_limits(
        mut self,
        max_wall_time: Option<Duration>,
        max_tokens: Option<u32>,
    ) -> Self {
        self.max_wall_time = max_wall_time;
        self.max_request_tokens = max_tokens;
        self
    }

    /// Check what requests change, by the user's `config`. The checks do
    /// not get the environment variables `key_variables`.
    pub fn with_verification(
        mut self,
        config: VerificationConfig,
        key_variables: Vec<String>,
    ) -> Self {
        self.verification.config = config;
        self.verification.key_variables = key_variables;
        self
    }

    /// Who is asked about checks that are not trusted yet, if anyone. With
    /// `all`, every check is trusted (`--trust-verification`).
    pub fn with_check_trust(mut self, callback: Option<gate::TrustCallback>, all: bool) -> Self {
        self.verification.callback = callback;
        self.verification.trust_all = all;
        self
    }

    /// Who is told of the progress of checks.
    pub fn with_verification_watcher(mut self, watcher: Arc<dyn Watcher>) -> Self {
        self.verification.watcher = Some(watcher);
        self
    }

    /// Share the parent's verification.
    fn with_verifier(mut self, verifier: Option<Arc<gate::Verifier>>) -> Self {
        if let Some(verifier) = verifier {
            self.verification.config = verifier.config().clone();
            self.verifier = verifier.into();
        }
        self
    }

    /// The checks of the project in the working directory.
    pub fn verifier(&self) -> Arc<gate::Verifier> {
        let make = || {
            let setup = &self.verification;
            Arc::new(gate::Verifier::new(gate::VerifierParts {
                config: setup.config.clone(),
                working_directory: self.working_directory.clone(),
                store: VerificationRepository::new(self.context.pool()),
                registry: self.tool_registry.clone(),
                callback: setup.callback.clone(),
                trust_all: setup.trust_all,
                watcher: setup.watcher.clone(),
                key_variables: setup.key_variables.clone(),
                env: self.check_env(),
            }))
        };
        self.verifier.get_or_init(make).clone()
    }

    fn check_env(&self) -> std::collections::HashMap<String, String> {
        self.git().map(|git| git.process_env()).unwrap_or_default()
    }

    /// Run checks because the user asked: `scope`, or the automatic checks
    /// for `edits`. With `correct`, the model gets the failures in that
    /// session; its answer comes with the report.
    pub async fn verify(
        &self,
        scope: Scope,
        edits: Option<std::collections::BTreeSet<String>>,
        correct: Option<Uuid>,
        options: RequestOptions,
    ) -> Result<(crate::verification::Report, Option<AgentResponse>)> {
        let verifier = self.verifier();
        let recorder = options.recorder.clone();
        let gate = gate::RunGate::on_demand(verifier, scope, edits, correct.is_some())
            .with_recorder(recorder.clone());
        let result = self.run_checks(gate, correct, options).await;
        if let Some(recorder) = recorder {
            recorder.close().await;
        }
        result
    }

    async fn run_checks(
        &self,
        mut gate: gate::RunGate,
        correct: Option<Uuid>,
        mut options: RequestOptions,
    ) -> Result<(crate::verification::Report, Option<AgentResponse>)> {
        let view = gate::ModelView {
            window: self.default_context_window() as usize,
            lost_request: None,
        };
        let step = gate
            .check(None, &view, Some(&self.file_read_cache), &options.cancel)
            .await
            .map_err(|_| AgentError::Cancelled)?;
        let (message, session) = match (step, correct) {
            (gate::Step::Correct(message), Some(session)) => (message, session),
            (gate::Step::Accept(report), _) => return Ok((*report.unwrap_or_default(), None)),
            // Without a session, nothing is corrected.
            (gate::Step::Correct(_), None) => return Ok(Default::default()),
        };
        options.correcting = Some(gate);
        let response = self
            .send_with_options(session, message, None, options)
            .await?;
        let report = response.verification.clone().unwrap_or_default();
        Ok((*report, Some(response)))
    }

    /// Recall long-term memory into each request (docs/improve-memory.md §9.1).
    pub fn with_memory(mut self, store: Option<Arc<MemoryStore>>) -> Self {
        self.memory = store;
        self
    }

    /// The recall block for a new user message, or `None`. Failures are
    /// logged by the store and never reach the request.
    async fn memory_block(
        &self,
        context: &AgentContext,
        message: &str,
        window: u32,
    ) -> Option<String> {
        let store = self.memory.as_ref()?;
        let project = crate::memory::project::identify(&self.working_directory);
        if let Err(err) = store.register_project(&project).await {
            tracing::warn!("memory project not recorded: {err:#}");
        }
        // Extraction runs in the background (§12.1). Before compaction would
        // drop messages (context at 80% of the window), it runs even below the
        // every-N count, so nothing is lost when the old turns are removed.
        let used = context.token_count + context.image_tokens() as usize;
        let near_compaction = used * 10 >= window as usize * 8;
        store.trigger(context.session_id, project.clone(), false, near_compaction);
        let user_texts = |m: &Message| -> Option<String> {
            m.content.iter().find_map(|b| match b {
                ContentBlock::Text { text } => Some(text.clone()),
                _ => None,
            })
        };
        let previous = context
            .messages
            .iter()
            .rev()
            .find(|m| m.role == Role::User)
            .and_then(user_texts);
        let first_request = !context.messages.iter().any(|m| m.role == Role::User);
        store
            .recall(&RecallRequest {
                project: &project,
                message,
                previous: previous.as_deref(),
                window,
                first_request,
                root: &self.working_directory,
            })
            .await
    }

    /// Add the project's notes files to the system prompt.
    pub fn with_project_notes(mut self, enabled: bool) -> Self {
        self.project_notes = enabled;
        self
    }

    /// Log finished tool work to `.crustly/progress.md`.
    pub fn with_progress_file(mut self, enabled: bool) -> Self {
        self.progress_file = enabled;
        self
    }

    /// Choose which tool schemas requests carry (the `[tools]` config).
    /// Defaults to every registered tool.
    pub fn with_tool_profile(mut self, profile: ToolProfile, extra: Vec<String>) -> Self {
        self.tool_profile = profile;
        self.extra_tools = extra;
        self
    }

    /// Set how long tool results are cached (the `[tool_cache]` config).
    /// Replaces the cache, so call it before the service runs.
    pub fn with_tool_cache_ttl(mut self, ttl: ToolTtlConfig) -> Self {
        self.tool_cache = Arc::new(ToolResultCache::new(ttl));
        self
    }

    /// Set when each MCP server's tools are offered (`[[mcp.servers]]
    /// expose`), as (server name, setting).
    pub fn with_mcp_exposure(mut self, exposure: Vec<(String, crate::config::McpExpose)>) -> Self {
        self.mcp_exposure = exposure;
        self
    }

    /// Set the system prompt used while only the core tools are exposed.
    /// Without one, the default system prompt is used for every profile.
    pub fn with_core_system_prompt(mut self, prompt: String) -> Self {
        self.core_system_prompt = Some(prompt);
        self
    }

    /// Enable tier-based model routing (T046)
    pub fn with_model_router(mut self, router: ModelRouter) -> Self {
        self.model_router = Some(router);
        self
    }

    /// Set the default system prompt
    pub fn with_system_prompt(mut self, prompt: String) -> Self {
        self.default_system_prompt = Some(prompt);
        self
    }

    /// Set maximum tool iterations
    pub fn with_max_tool_iterations(mut self, max: usize) -> Self {
        self.max_tool_iterations = max;
        self
    }

    /// Set how many consecutive tool rounds may pass without text before the
    /// model must answer (`None` = no limit).
    pub fn with_max_silent_rounds(mut self, max: Option<usize>) -> Self {
        self.max_silent_rounds = max;
        self
    }

    /// Set how long a reply of each model may be (`[agent] max_reply_tokens`,
    /// `[agent.model_reply_tokens]`). Sub-agents follow it too.
    pub fn with_reply_limits(mut self, limits: super::budget::ReplyLimits) -> Self {
        self.reply_limits = limits;
        self
    }

    /// Set the tool registry
    pub fn with_tool_registry(mut self, registry: Arc<ToolRegistry>) -> Self {
        self.tool_registry = registry;
        self
    }

    /// Set whether to auto-approve tool execution
    pub fn with_auto_approve_tools(mut self, auto_approve: bool) -> Self {
        self.auto_approve_tools = auto_approve;
        self
    }

    /// Follow the Auto Mode in `mode`. Without one, the mode is
    /// `Interactive`, or `FullAuto` with [`Self::with_auto_approve_tools`].
    pub fn with_auto_mode(mut self, mode: Option<Arc<std::sync::Mutex<PlanExecMode>>>) -> Self {
        self.auto_mode = mode;
        self
    }

    /// The Auto Mode at this moment.
    fn auto_mode(&self) -> PlanExecMode {
        if self.auto_approve_tools {
            return PlanExecMode::FullAuto;
        }
        self.auto_mode
            .as_ref()
            .map(|mode| mode.lock().unwrap_or_else(|e| e.into_inner()).clone())
            .unwrap_or_default()
    }

    /// Set the approval callback for interactive tool approval
    pub fn with_approval_callback(mut self, callback: Option<ApprovalCallback>) -> Self {
        self.approval_callback = callback;
        self
    }

    /// Set `[git]`.
    pub fn with_git_config(mut self, config: crate::config::GitConfig) -> Self {
        self.git_config = config;
        self
    }

    /// Take checkpoints, and watch what git does in the agent's processes.
    pub fn with_git(mut self, git: Option<Arc<GitService>>) -> Self {
        if let Some(git) = &git {
            self.git_config = git.config().clone();
        }
        self.git = git;
        self
    }

    pub fn git(&self) -> Option<&Arc<GitService>> {
        self.git.as_ref()
    }

    /// Database access, for services built next to this one.
    pub(crate) fn service_context(&self) -> &ServiceContext {
        &self.context
    }

    /// The recorder of a task, when checkpoints are on.
    pub(crate) fn recorder(
        &self,
        session: Uuid,
        step: crate::git::PlanStep,
        label: &str,
    ) -> Option<Arc<TaskRecorder>> {
        let git = self.git.as_ref()?;
        git.config()
            .checkpoints_enabled()
            .then(|| git.recorder(session, step, label))
    }

    /// Something else than the agent wrote `paths`: read them again.
    pub fn files_changed(&self, paths: &[std::path::PathBuf]) {
        self.file_read_cache.forget(paths);
        self.tool_cache.invalidate_matching(|tool| {
            self.tool_registry.get(tool).is_none_or(|t| {
                t.capabilities()
                    .contains(&crate::llm::tools::ToolCapability::ReadFiles)
            })
        });
    }

    /// Set the working directory for tool execution
    pub fn with_working_directory(mut self, working_directory: std::path::PathBuf) -> Self {
        self.working_directory = working_directory;
        self
    }

    /// The system prompt with the current environment appended.
    ///
    /// The working directory is passed to *tools* via `ToolExecutionContext`, but
    /// was never told to the *model*: the prompt instructs it to "operate on the
    /// current working directory" while never saying what that directory is. A
    /// model asked to "list files in the current folder" therefore has to guess at
    /// its own location - which is exactly when they invent paths (`~/`, `/tmp`) or
    /// fabricate contents outright.
    ///
    /// Appended at send time rather than baked into the `SYSTEM_PROMPT` constant
    /// because the directory is only known at runtime, and a sub-agent may be
    /// running in a different one.
    fn system_prompt_with_env(&self) -> Option<String> {
        self.with_env(self.default_system_prompt.as_deref())
    }

    /// The system prompt for `selection` on a model with `window` tokens: the
    /// core prompt while only the core tools are exposed (when one is set),
    /// the default prompt otherwise, with the environment and - when enabled -
    /// the project notes appended.
    fn system_prompt_for(&self, selection: &ToolSelection, window: u32) -> Option<String> {
        let base = match &self.core_system_prompt {
            _ if selection.is_ask() => Some(super::chat_mode::ASK_SYSTEM_PROMPT),
            Some(core) if selection.is_core_only() => Some(core.as_str()),
            _ => self.default_system_prompt.as_deref(),
        };
        let mut prompt = self.with_env(base)?;
        // Before the notes: they can change during a session, the map does
        // not, and what comes first stays in the provider's cache.
        if let Some(map) = self.base_map.as_ref().and_then(|m| m.text()) {
            prompt.push_str("\n\n## Repository map\n\n");
            prompt.push_str(&map);
        }
        if !self.project_notes {
            return Some(prompt);
        }
        let notes = super::project_memory::load_project_notes(
            &self.working_directory,
            super::project_memory::notes_budget(window),
        );
        Some(match notes {
            Some(notes) => format!("{prompt}\n\n{notes}"),
            None => prompt,
        })
    }

    fn with_env(&self, base: Option<&str>) -> Option<String> {
        let base = base?;
        Some(format!(
            "{base}\n\n## Environment\n\nCurrent working directory: {}\n\n\
             This is what \"the current directory/folder\" refers to. Paths you pass to \
             tools are resolved relative to it, so prefer relative paths. Do not assume \
             anything about its contents - list it.",
            self.working_directory.display()
        ))
    }

    /// Control whether this service wires a SubAgentLauncher into tool contexts.
    /// Set to false for sub-agents to prevent recursive spawning.
    pub fn with_allow_sub_agents(mut self, allow: bool) -> Self {
        self.allow_sub_agents = allow;
        self
    }

    /// Put a ranked outline of the repository in the system prompt.
    pub fn with_base_map(mut self, options: Option<BaseMapOptions>) -> Self {
        self.base_map = options.map(base_map::BaseMap::new);
        self
    }

    /// Swap the active provider in place, keeping every other setting
    /// (tool registry, approval callback, working directory, cache, etc.)
    /// untouched. Used by the TUI's runtime provider-switch dialog, which
    /// must not silently drop the approval callback or tool registry the
    /// way constructing a fresh `AgentService` from scratch would.
    pub fn set_provider(&mut self, provider: Arc<dyn Provider>) {
        self.provider = provider;
        // A different model has a different tokenizer: start over.
        *self
            .token_calibration
            .get_mut()
            .unwrap_or_else(|e| e.into_inner()) = 1.0;
    }

    /// Replace the tools of an MCP server, `old`, by those of `new`.
    pub fn replace_mcp_tools(&mut self, old: &[String], new: ToolRegistry) {
        let mut tools = (*self.tool_registry).clone();
        tools.replace_tools(old, new);
        self.tool_registry = Arc::new(tools);
    }

    /// The main provider.
    pub fn provider(&self) -> &dyn Provider {
        self.provider.as_ref()
    }

    /// The main provider, to use beside this service.
    pub fn shared_provider(&self) -> Arc<dyn Provider> {
        self.provider.clone()
    }

    /// Get the provider name
    pub fn provider_name(&self) -> &str {
        self.provider.name()
    }

    /// Get the default model for this provider
    pub fn provider_model(&self) -> &str {
        self.provider.default_model()
    }

    /// Get the context window (in tokens) for the active provider/model,
    /// if known.
    pub fn provider_context_window(&self) -> Option<u32> {
        self.provider.context_window(self.provider.default_model())
    }

    /// Resolve the tool profile for a model with `context_window` tokens.
    fn tool_selection(&self, context_window: u32) -> ToolSelection {
        match &self.tool_allowlist {
            Some(tools) => ToolSelection::only(tools),
            None => ToolSelection::resolve(self.tool_profile, &self.extra_tools, context_window)
                .with_mcp_exposure(&self.mcp_exposure),
        }
        .with_powershell(self.tool_registry.powershell_is_the_shell())
    }

    /// The tools a request with these options is offered.
    fn selection_for(&self, context_window: u32, mode: ChatMode, read_only: bool) -> ToolSelection {
        let selection = self.tool_selection(context_window);
        let ask = mode == ChatMode::Ask;
        if ask || read_only {
            selection.for_read_only(self.tool_registry.read_only_tools(), ask)
        } else {
            selection
        }
    }

    /// Definitions of the registered tools that `selection` exposes.
    fn exposed_tool_definitions(&self, selection: &ToolSelection) -> Vec<Tool> {
        self.tool_registry
            .get_tool_definitions()
            .into_iter()
            .filter(|t| selection.exposes(&t.name))
            .collect()
    }

    fn default_context_window(&self) -> u32 {
        self.provider_context_window()
            .unwrap_or(DEFAULT_CONTEXT_WINDOW)
    }

    /// Names of the tools the model currently sees, sorted. The TUI uses this
    /// to avoid hinting at tools the core profile does not send.
    pub fn exposed_tool_names(&self, mode: ChatMode) -> Vec<String> {
        let selection = self.selection_for(self.default_context_window(), mode, false);
        let mut names: Vec<String> = self
            .exposed_tool_definitions(&selection)
            .into_iter()
            .map(|t| t.name)
            .collect();
        names.sort();
        names
    }

    /// Context usage of an empty conversation with the current provider,
    /// model and tool profile: what every request costs before the user says
    /// anything.
    pub fn context_usage_preview(&self, mode: ChatMode) -> ContextUsage {
        let window = self.default_context_window();
        let selection = self.selection_for(window, mode, false);
        let tools = self.exposed_tool_definitions(&selection);
        let system = self.system_prompt_for(&selection, window);
        ContextBudget::measure(window, system.as_deref(), &tools, 0, self.calibration())
            .usage(selection.is_core_only())
    }

    fn calibration(&self) -> f64 {
        *self
            .token_calibration
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    /// Learn from the provider's own prompt token count for `budget`'s
    /// request. Skipped when the provider served part of the prompt from its
    /// cache: its input count then leaves the cached tokens out.
    fn record_calibration(&self, response: &LLMResponse, budget: &ContextBudget) {
        // Images are estimated from their size, not counted as text: a wrong
        // guess about one would inflate every later text estimate.
        if response.cache_metrics.is_some() || budget.image_tokens > 0 {
            return;
        }
        if let Some(factor) =
            calibration_from(response.usage.input_tokens, budget.raw_prompt_tokens())
        {
            *self
                .token_calibration
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = factor;
        }
    }

    /// Budget of the request `context` would produce with `tools`.
    fn measure_budget(&self, context: &AgentContext, tools: &RequestTools) -> ContextBudget {
        let system_tokens = context
            .effective_system_prompt()
            .as_deref()
            .map(token_count)
            .unwrap_or(0);
        ContextBudget::from_counts(
            context.max_tokens as u32,
            system_tokens,
            tools.tokens,
            tools.defs.len() as u32,
            context.token_count,
            self.calibration(),
        )
        .with_images(context.image_tokens())
    }

    /// Free context until the answer has room, cheapest step first, and
    /// return whether anything was freed.
    ///
    /// `level` 0 is the check before every round: it acts only when the
    /// budget is tight. Levels 1 and 2 follow an overflow - a provider error,
    /// or an estimate that already fills the window - and cut deeper each
    /// time.
    async fn make_room(
        &self,
        context: &mut AgentContext,
        tools: &RequestTools,
        selection: &ToolSelection,
        level: usize,
        events: Option<&mpsc::UnboundedSender<AgentEvent>>,
    ) -> bool {
        if level == 0 && !self.measure_budget(context, tools).is_tight() {
            return false;
        }

        // Step 1: drop the output of older tool calls.
        let keep_results = 2usize.saturating_sub(level);
        let freed = compaction::elide_tool_results(context, keep_results);
        let mut freed_any = freed > 0;
        if freed_any {
            tracing::info!(
                "Elided old tool output, freeing ~{} tokens of context",
                freed
            );
            if level == 0 && !self.measure_budget(context, tools).is_tight() {
                return true;
            }
        }

        // Step 2: replace images of earlier messages by notes, oldest first.
        // After an overflow the estimate was wrong: replace them all.
        while (level > 0 || self.measure_budget(context, tools).is_tight())
            && compaction::drop_oldest_image(context)
        {
            tracing::info!("Left an earlier image out to free context");
            freed_any = true;
        }
        if level == 0 && !self.measure_budget(context, tools).is_tight() {
            return true;
        }

        // Step 3: summarize and drop older messages. The compaction record
        // goes to the session database, which every service already holds.
        let pool: &sqlx::SqlitePool = &self.context.pool;
        let keeps: &[usize] = match level {
            0 => &[compaction::DEFAULT_KEEP_MESSAGES, 4],
            1 => &[4],
            _ => &[2],
        };
        for &keep in keeps {
            match compaction::compact_keeping(context, pool, keep).await {
                Ok(record) => {
                    tracing::info!(
                        "Compacted context: {} -> {} tokens (kept ~{} messages)",
                        record.tokens_before,
                        record.tokens_after,
                        keep
                    );
                    freed_any = true;
                    if let Some(events) = events {
                        let _ = events.send(AgentEvent::ContextCompacted {
                            before: record.tokens_before as u32,
                            after: record.tokens_after as u32,
                        });
                    }
                    self.renew_base_map(context, selection).await;
                    if !self.measure_budget(context, tools).is_tight() {
                        break;
                    }
                }
                Err(e) => tracing::debug!("Compaction skipped: {}", e),
            }
        }

        let budget = self.measure_budget(context, tools);
        if budget.is_tight() {
            tracing::warn!(
                "Only {} of {} context tokens are left for the answer; the system prompt \
                 and {} tool schemas take {}. Raise the model's context window or set \
                 [tools] profile = \"core\".",
                budget.available(),
                budget.window,
                budget.tool_count,
                budget.fixed_overhead()
            );
        }
        freed_any
    }

    /// After a compaction the provider's cache is lost anyway: the one time
    /// the map in the prompt is brought up to date.
    async fn renew_base_map(&self, context: &mut AgentContext, selection: &ToolSelection) {
        let Some(map) = &self.base_map else {
            return;
        };
        if context.system_prompt.is_none() {
            return;
        }
        let window = context.max_tokens as u32;
        map.renew(context.session_id, window, &self.working_directory)
            .await;
        context.system_prompt = self.system_prompt_for(selection, window);
    }

    /// The middleware for one request (see `middleware`): limits, loop
    /// guards, a check that an answer claiming a change made one (when the
    /// request may edit files).
    fn round_pipeline(&self, selection: &ToolSelection, options: &RequestOptions) -> Pipeline {
        let read_only = options.is_read_only();
        let ask = options.mode == ChatMode::Ask;
        let (max_wall_time, max_tokens) = options.limits.unwrap_or(self.request_limits());
        // A task of an approved plan fails when a guard stops it (see
        // `outcome`), and working without comment is no reason to: there,
        // `max_tool_rounds` is the limit.
        let max_silent_rounds = match options.authority {
            // Reading without comment is what an investigation looks like.
            _ if ask => None,
            RunAuthority::Chat => self.max_silent_rounds,
            RunAuthority::Plan(_) | RunAuthority::Proposal(_) => None,
        };
        let mut pipeline = Pipeline::new()
            .with(Limits {
                max_rounds: if ask {
                    self.max_tool_iterations.min(self.ask_rounds)
                } else {
                    self.max_tool_iterations
                },
                max_wall_time,
                max_tokens,
                ask,
            })
            .with(LoopGuard::new().with_max_silent_rounds(max_silent_rounds));
        let can_edit = ["edit_file", "write_file"]
            .iter()
            .any(|tool| selection.exposes(tool) && self.tool_registry.has_tool(tool));
        if !read_only && can_edit {
            pipeline = pipeline.with(EditClaimGuard::new());
        }
        pipeline
    }

    /// Log a request that edited files or ran several tool rounds to
    /// `.crustly/progress.md`. Failures are logged, not returned: the answer
    /// matters more than the log.
    fn log_progress(
        &self,
        request: &str,
        tools: Option<&str>,
        answer: &str,
        outcome: &run::RunOutcome,
        read_only: bool,
    ) {
        let Some(tools) = tools else {
            return;
        };
        let edited = outcome
            .tool_log
            .iter()
            .any(|r: &ToolCallRecord| r.success && super::middleware::is_file_edit(&r.name));
        if !self.progress_file || read_only || !(edited || outcome.tool_rounds >= 3) {
            return;
        }
        let entry = super::project_memory::ProgressEntry {
            request,
            tools,
            result: answer,
        };
        if let Err(e) = super::project_memory::append_progress(&self.working_directory, &entry) {
            tracing::warn!("Could not update the progress log: {}", e);
        }
    }

    /// Build the provider request for the current context. Its images are
    /// references: [`Self::load_images`] comes before it is sent.
    fn build_request(
        &self,
        model_name: &str,
        context: &AgentContext,
        tools: &RequestTools,
        max_tokens: u32,
    ) -> LLMRequest {
        let mut messages = context.messages.clone();
        write_notes(&mut messages, &context.images);
        let mut request =
            LLMRequest::new(model_name.to_string(), messages).with_max_tokens(max_tokens);
        if let Some(system) = context.effective_system_prompt() {
            request = request.with_system(system);
        }
        if !tools.defs.is_empty() {
            request = request.with_tools(tools.defs.clone());
        }
        self.prefix.observe(&request);
        request
    }

    /// Put the bytes of its images into a request about to be sent.
    async fn load_images(&self, request: &mut LLMRequest, session: Uuid) {
        resolve_images(request, self.context.attachments.as_ref(), session).await;
    }

    /// What is known about sending images to `model`, after asking its server
    /// when the images could go there.
    async fn image_target(
        &self,
        session: Uuid,
        provider: &dyn Provider,
        model: &str,
        fallback: bool,
    ) -> ImageTarget {
        // No request to a provider that may not have the images anyway.
        let excluded = !self.allow_images && (fallback || !provider.is_local());
        if !excluded {
            provider.describe_model(model).await;
        }
        let key = VisionKey::new(session, provider, model);
        ImageTarget {
            destination: image_destination(provider, model),
            allow_images: self.allow_images,
            vision: provider.vision(model),
            answer: self.vision_answers.get(&key),
            fallback,
            key,
        }
    }

    /// Decide which images of `context` its next request carries (see
    /// [`plan_images`]) and count them.
    fn plan_context_images(
        &self,
        context: &mut AgentContext,
        target: &ImageTarget,
    ) -> std::result::Result<(), ImageRefusal> {
        let session = context.session_id;
        let store = self.context.attachments.as_ref();
        let candidates: Vec<Candidate> = references(&context.messages)
            .map(|image| Candidate {
                image,
                bytes: store.and_then(|store| store.size_of(session, image)),
                current: context.images.current.contains(&image.id),
                dropped: context.images.dropped.contains(&image.id),
            })
            .collect();
        if candidates.is_empty() {
            return Ok(());
        }
        let unsent = plan_images(&candidates, target).map_err(|reason| ImageRefusal {
            reason,
            key: Box::new(target.key.clone()),
        })?;
        if unsent != context.images.unsent {
            context.images.unsent = unsent;
            context.recount_tokens();
        }
        Ok(())
    }

    /// The user's answer about a model nobody knows to read images. It holds
    /// for the session, provider, address and model of `key`.
    pub fn answer_vision(&self, key: VisionKey, reads_images: bool) {
        self.vision_answers.record(key, reads_images);
    }

    #[cfg(test)]
    pub(crate) fn vision_key_for_test(
        &self,
        provider: &dyn Provider,
        session: Uuid,
    ) -> (VisionKey, Option<bool>) {
        let key = VisionKey::new(session, provider, provider.default_model());
        let answer = self.vision_answers.get(&key);
        (key, answer)
    }

    #[cfg(test)]
    pub(crate) fn calibration_for_test(&self) -> f64 {
        self.calibration()
    }

    /// How many images already in a session the active model will be sent
    /// with the next message, and how many it will not. Asks a local server
    /// about its model.
    pub async fn earlier_images(&self, session_id: Uuid) -> Result<(usize, usize)> {
        let stored = MessageService::new(self.context.clone())
            .images_for_session(session_id)
            .await
            .map_err(|e| AgentError::Database(e.to_string()))?;
        let count = stored.values().flatten().filter(|i| !i.missing).count();
        if count == 0 {
            return Ok((0, 0));
        }
        let provider = self.provider.as_ref();
        let target = self
            .image_target(session_id, provider, provider.default_model(), false)
            .await;
        let sent = match target.accepts_images() {
            true => count.min(super::images::MAX_IMAGES_PER_REQUEST),
            false => 0,
        };
        Ok((sent, count - sent))
    }

    /// How the requests sent so far kept or broke the prompt prefix a local
    /// server caches (spec v1.6 §5.2). Observation only.
    pub fn prefix_stats(&self) -> super::prefix::PrefixStats {
        self.prefix.stats()
    }

    /// Send a message and get a response
    ///
    /// This will:
    /// 1. Load conversation context from the database
    /// 2. Add the new user message
    /// 3. Send to the LLM provider
    /// 4. Save the response to the database
    /// 5. Update token usage
    pub async fn send_message(
        &self,
        session_id: Uuid,
        user_message: String,
        model: Option<String>,
    ) -> Result<AgentResponse> {
        // Prepare message context (common setup logic)
        let (_model_name, request, message_service, session_service, budget) = self
            .prepare_message_context(session_id, user_message, model)
            .await?;

        // Send to provider
        let response = self
            .provider
            .complete(request)
            .await
            .map_err(AgentError::Provider)?;
        self.record_calibration(&response, &budget);

        // Resolve text: `stored` is persisted/replayed to the model, `display`
        // is shown to the user (they differ only for the reasoning-only notice).
        let final_text = Self::final_text_and_thinking(&response);
        let thinking_text = final_text.thinking;

        // Save assistant response to database (raw text, no UI notice).
        let assistant_db_msg = message_service
            .create_message(session_id, "assistant".to_string(), final_text.stored)
            .await
            .map_err(|e| AgentError::Database(e.to_string()))?;

        // Calculate total tokens and cost for this message
        let total_tokens = response.usage.input_tokens + response.usage.output_tokens;
        let cost = self.provider.calculate_cost(
            &response.model,
            response.usage.input_tokens,
            response.usage.output_tokens,
        );

        // Update message with usage info
        message_service
            .update_message_usage(assistant_db_msg.id, total_tokens as i32, cost)
            .await
            .map_err(|e| AgentError::Database(e.to_string()))?;

        // Record which provider answered and, if available, its perf metrics
        // (load/prefill/generation durations) - currently only Ollama.
        message_service
            .update_message_metrics(
                assistant_db_msg.id,
                self.provider.name(),
                response.perf_metrics.as_ref(),
            )
            .await
            .map_err(|e| AgentError::Database(e.to_string()))?;

        // Update session token usage
        session_service
            .update_session_usage(session_id, total_tokens as i32, cost)
            .await
            .map_err(|e| AgentError::Database(e.to_string()))?;

        Ok(AgentResponse {
            message_id: assistant_db_msg.id,
            content: final_text.display,
            thinking_text,
            stop_reason: response.stop_reason,
            usage: response.usage,
            cost,
            model: response.model,
            provider_name: self.provider.name().to_string(),
            perf_metrics: response.perf_metrics,
            context: Some(budget.usage(false)),
            tool_summary: None,
            refusals: None,
            chat_mode: ChatMode::Code,
            tool_log: Vec::new(),
            task: None,
            stopped: None,
            verification: None,
        })
    }

    /// Send a message with automatic tool execution
    ///
    /// This method implements a tool execution loop:
    /// 1. Send message to LLM
    /// 2. If LLM requests tool use, execute the tool
    /// 3. Send tool results back to LLM
    /// 4. Repeat until LLM finishes or max iterations reached
    pub async fn send_message_with_tools(
        &self,
        session_id: Uuid,
        user_message: String,
        model: Option<String>,
    ) -> Result<AgentResponse> {
        self.send_message_with_tools_and_mode(session_id, user_message, model, false)
            .await
    }

    /// Send a message with automatic tool execution and explicit read-only mode control.
    pub async fn send_message_with_tools_and_mode(
        &self,
        session_id: Uuid,
        user_message: String,
        model: Option<String>,
        read_only_mode: bool,
    ) -> Result<AgentResponse> {
        let options = RequestOptions {
            read_only: read_only_mode,
            ..Default::default()
        };
        self.send_with_options(session_id, user_message, model, options)
            .await
    }

    /// The `[agent]` limits of one request: wall time and tokens.
    pub(crate) fn request_limits(&self) -> (Option<Duration>, Option<u32>) {
        (self.max_wall_time, self.max_request_tokens)
    }

    pub(crate) fn working_directory(&self) -> &std::path::Path {
        &self.working_directory
    }

    pub(crate) fn context(&self) -> &ServiceContext {
        &self.context
    }

    pub(crate) fn model_router(&self) -> Option<&ModelRouter> {
        self.model_router.as_ref()
    }

    /// Files known to have been created by an earlier run of the same work.
    pub(crate) fn seed_created_files(&self, files: impl IntoIterator<Item = std::path::PathBuf>) {
        self.created_files
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend(files);
    }

    /// The budget of a first request with `message`, before it is sent.
    pub(crate) fn budget_for(&self, model: Option<&str>, message: &str) -> ContextBudget {
        let window = self
            .provider
            .context_window(model.unwrap_or(self.provider.default_model()))
            .unwrap_or(DEFAULT_CONTEXT_WINDOW);
        let selection = self.tool_selection(window);
        let tools = self.exposed_tool_definitions(&selection);
        let system = self.system_prompt_for(&selection, window);
        ContextBudget::measure(
            window,
            system.as_deref(),
            &tools,
            token_count(message) as usize,
            self.calibration(),
        )
    }

    /// Whether edits are to be checked (`[verification] enabled`).
    pub(crate) fn verification_enabled(&self) -> bool {
        self.verification.config.enabled
    }

    /// One line on what an Ask request refused, when it did.
    fn refusal_notice(&self, log: &[ToolCallRecord]) -> Option<String> {
        let refused: Vec<String> = log
            .iter()
            .filter(|r| r.denied)
            // Not an MCP call the user said no to.
            .filter(|r| {
                self.tool_registry
                    .read_only_refusal(&r.name, &r.input, true)
                    .is_some()
            })
            .map(|r| r.name.clone())
            .collect();
        super::chat_mode::refusal_notice(&refused)
    }

    /// What a sub-agent of this service inherits from it, for a request of the
    /// user's `session` that runs on `authority`.
    pub(crate) fn child_template(
        &self,
        session: Uuid,
        authority: RunAuthority,
        recorder: Option<Arc<TaskRecorder>>,
    ) -> subagents::ChildTemplate {
        subagents::ChildTemplate {
            session,
            provider: self.provider.clone(),
            fallback: self.fallback.clone(),
            context: self.context.clone(),
            tool_registry: self.tool_registry.clone(),
            working_directory: self.working_directory.clone(),
            system_prompt: self.default_system_prompt.clone(),
            core_system_prompt: self.core_system_prompt.clone(),
            tool_profile: self.tool_profile,
            extra_tools: self.extra_tools.clone(),
            mcp_exposure: self.mcp_exposure.clone(),
            tool_cache_ttl: self.tool_cache.ttl().clone(),
            reply_limits: self.reply_limits.clone(),
            approval_callback: self.approval_callback.clone(),
            auto_approve_tools: self.auto_approve_tools,
            auto_mode: self.auto_mode.clone(),
            authority,
            verifier: self.verification.config.enabled.then(|| self.verifier()),
            project_notes: self.project_notes,
            profiles: self.profiles.clone(),
            provider_factory: self.provider_factory.clone(),
            events: None,
            changes: None,
            git_config: self.git_config.clone(),
            git: self.git.clone(),
            recorder,
        }
    }

    /// Streaming variant — identical to [`send_message_with_tools_and_mode`] but forwards
    /// each LLM text delta to `events` so the TUI can render incremental output.
    /// Cancelling `cancel` ends the request with [`AgentError::Cancelled`] at
    /// the next model call, approval prompt or round boundary.
    pub async fn send_message_with_tools_and_mode_streaming(
        &self,
        session_id: Uuid,
        user_message: String,
        model: Option<String>,
        read_only_mode: bool,
        events: mpsc::UnboundedSender<AgentEvent>,
        cancel: CancellationToken,
    ) -> Result<AgentResponse> {
        let options = RequestOptions {
            read_only: read_only_mode,
            events: Some(events),
            cancel,
            ..Default::default()
        };
        self.send_with_options(session_id, user_message, model, options)
            .await
    }

    /// Send a message and run tools until the model answers. Every other
    /// `send_message_with_tools*` method is this one with fewer options.
    pub async fn send_with_options(
        &self,
        session_id: Uuid,
        user_message: String,
        model: Option<String>,
        mut options: RequestOptions,
    ) -> Result<AgentResponse> {
        let read_only_mode = options.is_read_only();
        let mode = options.mode;
        let cancel = options.cancel.clone();
        // Get or create session
        let session_service = SessionService::new(self.context.clone());
        let _session = session_service
            .get_session(session_id)
            .await
            .map_err(|e| AgentError::Database(e.to_string()))?
            .ok_or(AgentError::SessionNotFound(session_id))?;

        // Load conversation context
        let message_service = MessageService::new(self.context.clone());
        let db_messages = message_service
            .list_messages_for_session(session_id)
            .await
            .map_err(|e| AgentError::Database(e.to_string()))?;

        let stored_images = message_service
            .images_for_session(session_id)
            .await
            .map_err(|e| AgentError::Database(e.to_string()))?;
        let has_images = !options.attachments.is_empty() || !stored_images.is_empty();

        // Resolve the model first, so the context window and tool profile
        // below are those of the model that will answer. An explicit model
        // (a sub-agent profile) wins; otherwise the router, when enabled,
        // picks the tier's model from the request's wording (T046).
        let routed = model.is_none() && self.model_router.is_some();
        let mut model_name = match (model, &self.model_router) {
            (Some(model), _) => model,
            (None, Some(router)) => {
                let tier =
                    crate::tui::prompt_analyzer::PromptAnalyzer::new().classify_tier(&user_message);
                let (_, model_id) = router.resolve(tier);
                tracing::info!("Model router: {:?} request -> {}", tier, model_id);
                model_id.to_string()
            }
            (None, None) => self.provider.default_model().to_string(),
        };

        // Whether the images may go to that model is settled before anything
        // is stored or sent, so that the user can change their mind.
        let mut image_target = None;
        if has_images {
            let provider = self.provider.as_ref();
            let mut target = self
                .image_target(session_id, provider, &model_name, false)
                .await;
            if routed && !target.accepts_images() && target.key.model != provider.default_model() {
                // The router chose by wording. A model that reads images wins.
                let default = provider.default_model();
                let other = self
                    .image_target(session_id, provider, default, false)
                    .await;
                if other.accepts_images() {
                    tracing::info!("{model_name} does not read images: {default} answers");
                    model_name = default.to_string();
                    target = other;
                }
            }
            check_attachments(&options.attachments, &target).map_err(AgentError::Images)?;
            image_target = Some(target);
        }
        let context_window = self
            .provider
            .context_window(&model_name)
            .unwrap_or(DEFAULT_CONTEXT_WINDOW);

        // The first Code request after an Ask answer implements what was
        // agreed there (docs/ask-code-modes.md §7.2).
        let follows_ask = mode == ChatMode::Code && !read_only_mode && {
            let last = db_messages
                .iter()
                .rev()
                .find(|m| m.role == "assistant" && !m.incomplete);
            last.is_some_and(|m| {
                ChatMode::from_stored(m.chat_mode.as_deref()) == Some(ChatMode::Ask)
            })
        };
        if follows_ask {
            // The user may have edited files since: read them from disk.
            self.tool_cache.invalidate_matching(|_| true);
        }

        let mut context = AgentContext::from_db_messages(
            session_id,
            db_messages,
            stored_images,
            context_window as usize,
        );
        context.images.cost = ImageCost::of(self.provider.as_ref(), &model_name);
        if follows_ask {
            context.pin_last_exchange();
        }

        // Which tools the model sees on this window, counted once: the
        // schemas ride along with every round of the loop.
        let mut selection = self.selection_for(context_window, mode, read_only_mode);
        if let Some(allowed) = &options.allowed_tools {
            selection = selection.limited_to(allowed);
        }
        let tools = RequestTools::new(self.exposed_tool_definitions(&selection));
        if tools.defs.is_empty() && options.allowed_tools.is_none() {
            tracing::warn!("No tools registered in tool registry!");
        }

        if let Some(map) = &self.base_map {
            map.prepare(session_id, context_window, &self.working_directory)
                .await;
            // The first thing to go when the fixed cost fills the window.
            let system = self.system_prompt_for(&selection, context_window);
            let budget = ContextBudget::measure(
                context_window,
                system.as_deref(),
                &tools.defs,
                0,
                self.calibration(),
            );
            if budget.usage(selection.is_core_only()).overhead_is_tight() {
                map.drop_text();
            }
        }

        // Add system prompt if available, with the working directory appended so
        // the model knows where "the current directory" actually is.
        if let Some(system_prompt) = self.system_prompt_for(&selection, context_window) {
            context.system_prompt = Some(system_prompt);
        }

        // Images are never dropped from the message being answered: refuse
        // it now when they cannot fit, unless a fallback may have the room.
        let cost = context.images.cost;
        let image_tokens = options
            .attachments
            .iter()
            .map(|a| cost.tokens(&a.reference))
            .fold(0, u32::saturating_add);
        if image_tokens > 0 && !self.fallback.as_ref().is_some_and(|f| f.on_overflow) {
            let budget = ContextBudget::from_counts(
                context_window,
                context.system_prompt.as_deref().map_or(0, token_count),
                tools.tokens,
                tools.defs.len() as u32,
                token_count(&user_message) as usize,
                self.calibration(),
            )
            .with_images(image_tokens);
            match (budget.is_full(), budget.overflow_error(), &image_target) {
                (true, AgentError::ImagesTooLarge { tokens, window }, Some(target)) => {
                    return Err(AgentError::Images(ImageRefusal {
                        reason: Refused::WindowTooSmall { tokens, window },
                        key: Box::new(target.key.clone()),
                    }));
                }
                (true, error, _) => return Err(error),
                (false, ..) => {}
            }
        }

        // What the user asked, for the progress log.
        let request_line = user_message
            .trim()
            .lines()
            .next()
            .unwrap_or_default()
            .to_string();
        // One checkpoint for the whole request, sub-agents included. It is
        // taken when the first call that changes something runs.
        let own_recorder = options.recorder.is_none() && !read_only_mode;
        if own_recorder {
            options.recorder = self.recorder(session_id, options.step, &request_line);
        }

        // Auto-inject PDF content when the user message references a .pdf file
        let user_message = crate::llm::pdf_context::augment_message_with_pdf(
            &user_message,
            &self.working_directory,
        )
        .await;

        let request = user_message.clone();

        // Add user message. The recall block goes in front of this turn's text
        // in the context only; the database keeps the plain message (D5).
        let block = self
            .memory_block(&context, &user_message, context_window)
            .await;
        // Files the user restored: the model would go on as if its edits were
        // still there (GIT-37).
        let restored = match &self.git {
            Some(git) if self.allow_sub_agents => git.take_for_model(),
            _ => Vec::new(),
        };
        // A correction of failed checks implements nothing that was agreed.
        let agreed = follows_ask
            && options.correcting.is_none()
            && matches!(options.authority, RunAuthority::Chat);
        let parts: Vec<String> = block
            .into_iter()
            .chain((!restored.is_empty()).then(|| restored.join("\n")))
            .chain(agreed.then(|| super::chat_mode::CODE_NOTE.to_string()))
            .collect();
        let block = (!parts.is_empty()).then(|| parts.join("\n\n"));
        let images: Vec<AttachmentRef> = options
            .attachments
            .iter()
            .map(|a| a.reference.clone())
            .collect();
        context.images.current = images.iter().map(|image| image.id).collect();
        context.add_message(user_turn(block, images, &user_message));
        if let Some(target) = &image_target {
            if let Err(refusal) = self.plan_context_images(&mut context, target) {
                // Nothing is sent: the next message tells it.
                if let Some(git) = &self.git {
                    restored.into_iter().for_each(|text| git.tell_model(text));
                }
                return Err(AgentError::Images(refusal));
            }
        }

        // Save user message to database
        let _user_db_msg = message_service
            .create_message_with_attachments(
                session_id,
                "user".to_string(),
                user_message,
                &options.attachments,
                Some(mode.as_str()),
            )
            .await
            .map_err(|e| AgentError::Database(e.to_string()))?;

        // Create tool execution context.
        // Only wire a SubAgentLauncher for top-level services; sub-agents are
        // built with allow_sub_agents=false to prevent recursive spawning.
        let mut tool_context = ToolExecutionContext::new(session_id)
            // Within a proposal each call is approved on its own.
            .with_auto_approve(
                self.auto_approve_tools
                    && !read_only_mode
                    && !matches!(options.authority, RunAuthority::Proposal(_)),
            )
            .with_working_directory(self.working_directory.clone())
            .with_read_only_mode(read_only_mode)
            .with_ask_mode(mode == ChatMode::Ask)
            .with_file_read_cache(self.file_read_cache.clone())
            .with_context_window(context_window)
            .with_cancel(cancel.clone());
        if selection.exposes("read_diagnostics") {
            tool_context.diagnostics = Some(self.verifier());
        }
        if self.allow_sub_agents {
            let launcher = Arc::new(subagents::AgentServiceLauncher::new(
                self.subagents.clone(),
                subagents::ChildTemplate {
                    events: options.events.clone(),
                    changes: options.events.clone().or(options.changes.clone()),
                    ..self.child_template(
                        session_id,
                        options.authority.clone(),
                        options.recorder.clone(),
                    )
                },
            ));
            tool_context = tool_context.with_sub_agent_launcher(launcher);
        }

        // Run rounds of model and tool calls until the model answers (see
        // `run`); the middleware decides when to stop early.
        let pipeline = self.round_pipeline(&selection, &options);
        let partial = PartialReply::default();
        let gate = match options.correcting.take() {
            Some(gate) => Some(gate),
            None if read_only_mode || !self.verification.config.enabled => None,
            None => {
                let directory = self.working_directory.clone();
                let gate = gate::RunGate::new(self.verifier(), options.verify.clone(), directory);
                Some(gate.with_recorder(options.recorder.clone()))
            }
        };
        let outcome = run::AgentRun {
            service: self,
            provider: self.provider.clone(),
            model_name,
            context,
            image_target,
            blocked_fallback: None,
            selection: &selection,
            tools: &tools,
            tool_context,
            options: &options,
            pipeline,
            partial: &partial,
            gate,
            request,
        }
        .run()
        .await;
        let mut task = None;
        if let Some(recorder) = options.recorder.as_ref().filter(|_| own_recorder) {
            recorder.close().await;
            if let Some(checkpoint) = recorder.checkpoint().await {
                task = Some(super::commit::TaskChanges {
                    checkpoint: checkpoint.id,
                    files: recorder.changes().await.len(),
                });
            }
        }
        let outcome = match outcome {
            Ok(outcome) => outcome,
            Err(AgentError::Cancelled) => {
                // Cancelled mid-reply: keep what was shown, marked incomplete.
                let text = partial.take();
                Self::store_partial_text(&message_service, session_id, &text, "cancelled", mode)
                    .await;
                return Err(AgentError::Cancelled);
            }
            Err(error) => {
                Self::store_incomplete_reply(&message_service, session_id, &error, mode).await;
                return Err(error);
            }
        };
        let response = outcome.response.clone();
        let response = &response;

        // Resolve text: `stored` is persisted/replayed to the model, `display`
        // is shown to the user (they differ only by UI notices).
        let final_text = Self::final_text_and_thinking(response);
        let thinking_text = final_text.thinking;
        let mut display = match &outcome.notice {
            Some(notice) => format!("{}\n\n{}", final_text.display, notice),
            None => final_text.display,
        };
        if let Some(git) = self.git.as_ref().filter(|_| own_recorder) {
            for notice in git.take_notices() {
                display.push_str(&format!("\n\n_{notice}_"));
            }
        }

        // Save final assistant response to database (raw text, no UI notice).
        let assistant_db_msg = message_service
            .create_message_with_attachments(
                session_id,
                "assistant".to_string(),
                final_text.stored.clone(),
                &[],
                Some(mode.as_str()),
            )
            .await
            .map_err(|e| AgentError::Database(e.to_string()))?;

        // Tool calls and their results are not stored, so record which tools
        // produced this answer: a later request then knows what this one
        // read, changed or ran (see `AgentContext::from_db_messages`).
        let tool_summary = super::project_memory::summarize_tool_calls(&outcome.tool_log);
        if let Some(summary) = &tool_summary {
            message_service
                .update_message_tool_log(assistant_db_msg.id, summary)
                .await
                .map_err(|e| AgentError::Database(e.to_string()))?;
        }
        self.log_progress(
            &request_line,
            tool_summary.as_deref(),
            &final_text.stored,
            &outcome,
            read_only_mode,
        );

        // Each model call was priced by the provider that made it (the run
        // may have fallen back part-way).
        let total_input_tokens = outcome.input_tokens;
        let total_output_tokens = outcome.output_tokens;
        let total_tokens = total_input_tokens + total_output_tokens;
        let cost = outcome.cost;

        // Update message with usage info
        message_service
            .update_message_usage(assistant_db_msg.id, total_tokens as i32, cost)
            .await
            .map_err(|e| AgentError::Database(e.to_string()))?;

        // Record which provider answered and, if available, its perf metrics.
        message_service
            .update_message_metrics(
                assistant_db_msg.id,
                &outcome.provider_name,
                response.perf_metrics.as_ref(),
            )
            .await
            .map_err(|e| AgentError::Database(e.to_string()))?;

        // Update session token usage
        session_service
            .update_session_usage(session_id, total_tokens as i32, cost)
            .await
            .map_err(|e| AgentError::Database(e.to_string()))?;

        Ok(AgentResponse {
            message_id: assistant_db_msg.id,
            content: display,
            thinking_text,
            stop_reason: response.stop_reason.clone(),
            usage: crate::llm::provider::TokenUsage {
                input_tokens: total_input_tokens,
                output_tokens: total_output_tokens,
            },
            cost,
            model: response.model.clone(),
            provider_name: outcome.provider_name.clone(),
            perf_metrics: response.perf_metrics.clone(),
            context: outcome
                .last_budget
                .map(|b| b.usage(selection.is_core_only())),
            tool_summary,
            refusals: (mode == ChatMode::Ask)
                .then(|| self.refusal_notice(&outcome.tool_log))
                .flatten(),
            chat_mode: mode,
            tool_log: outcome.tool_log,
            task,
            stopped: outcome.stopped,
            verification: outcome.verification,
        })
    }

    /// Keep the visible part of an interrupted reply, marked incomplete, so
    /// the user still has it in the history; it is left out of the context
    /// rebuilt from the database. A failure to store is only logged.
    async fn store_incomplete_reply(
        message_service: &MessageService,
        session_id: Uuid,
        error: &AgentError,
        mode: ChatMode,
    ) {
        let error = match error {
            AgentError::WithImages { error, .. } => error,
            error => error,
        };
        let AgentError::Provider(crate::llm::provider::ProviderError::IncompleteResponse {
            partial_text,
            reason,
        }) = error
        else {
            return;
        };
        Self::store_partial_text(message_service, session_id, partial_text, reason, mode).await;
    }

    /// Store the partial text of an interrupted reply, marked incomplete:
    /// shown in the history, never sent back to the model.
    async fn store_partial_text(
        message_service: &MessageService,
        session_id: Uuid,
        partial_text: &str,
        reason: &str,
        mode: ChatMode,
    ) {
        let (_, visible) = crate::llm::provider::extract_think_tags(partial_text);
        if visible.trim().is_empty() {
            return;
        }
        tracing::warn!("Reply interrupted ({reason}); storing its partial text as incomplete");
        if let Err(e) = message_service
            .create_incomplete_message(session_id, visible, Some(mode.as_str()))
            .await
        {
            tracing::warn!("Could not store the incomplete reply: {e:#}");
        }
    }

    /// Call the provider for one tool-loop iteration.
    ///
    /// Streams when `events` is `Some`, forwarding text deltas to the sender.
    /// Falls back to a blocking `complete()` call when `None` (CLI / tests).
    async fn call_provider_streaming(
        provider: &Arc<dyn Provider>,
        request: LLMRequest,
        events: Option<&mpsc::UnboundedSender<AgentEvent>>,
        model_name: &str,
        partial: Option<&PartialReply>,
    ) -> crate::llm::provider::Result<LLMResponse> {
        if let Some(tx) = events {
            let stream = provider.stream(request.with_streaming()).await?;
            drain_stream_to_response(stream, Some(tx), model_name, partial).await
        } else {
            provider.complete(request).await
        }
    }

    /// Helper to prepare message context for LLM requests
    ///
    /// This extracts the common setup logic shared between send_message() and
    /// the streaming entry points to reduce code duplication.
    async fn prepare_message_context(
        &self,
        session_id: Uuid,
        user_message: String,
        model: Option<String>,
    ) -> Result<(
        String,
        LLMRequest,
        MessageService,
        SessionService,
        ContextBudget,
    )> {
        // Get or create session
        let session_service = SessionService::new(self.context.clone());
        let _session = session_service
            .get_session(session_id)
            .await
            .map_err(|e| AgentError::Database(e.to_string()))?
            .ok_or(AgentError::SessionNotFound(session_id))?;

        // Load conversation context
        let message_service = MessageService::new(self.context.clone());
        let db_messages = message_service
            .list_messages_for_session(session_id)
            .await
            .map_err(|e| AgentError::Database(e.to_string()))?;

        let images = message_service
            .images_for_session(session_id)
            .await
            .map_err(|e| AgentError::Database(e.to_string()))?;

        let model_name = model.unwrap_or_else(|| self.provider.default_model().to_string());
        let context_window = self
            .provider
            .context_window(&model_name)
            .unwrap_or(DEFAULT_CONTEXT_WINDOW);

        let has_images = !images.is_empty();
        let mut context = AgentContext::from_db_messages(
            session_id,
            db_messages,
            images,
            context_window as usize,
        );
        if has_images {
            let provider = self.provider.as_ref();
            context.images.cost = ImageCost::of(provider, &model_name);
            let target = self
                .image_target(session_id, provider, &model_name, false)
                .await;
            self.plan_context_images(&mut context, &target)
                .map_err(AgentError::Images)?;
        }

        // Add system prompt if available, with the working directory appended so
        // the model knows where "the current directory" actually is.
        if let Some(system_prompt) = self.system_prompt_with_env() {
            context.system_prompt = Some(system_prompt);
        }

        // Auto-inject PDF content when the user message references a .pdf file
        let user_message = crate::llm::pdf_context::augment_message_with_pdf(
            &user_message,
            &self.working_directory,
        )
        .await;

        // Add user message, with the recall block in front (see send_message_with_tools_inner).
        let block = self
            .memory_block(&context, &user_message, context_window)
            .await;
        context.add_message(user_turn(block, Vec::new(), &user_message));

        // Size the answer from what the configured provider context window
        // leaves after the system prompt. A prompt that already fills it
        // would go out with a one-token answer budget: refuse it before
        // saving the message, as the tool loop does before dispatch.
        let no_tools = RequestTools::new(Vec::new());
        let budget = self.measure_budget(&context, &no_tools);
        if budget.is_full() {
            return Err(budget.overflow_error());
        }

        // Save user message to database
        message_service
            .create_message(session_id, "user".to_string(), user_message)
            .await
            .map_err(|e| AgentError::Database(e.to_string()))?;

        let max_tokens = budget.completion_budget(
            self.reply_limits
                .for_model(&model_name, self.provider.is_local()),
        );
        let mut request = self.build_request(&model_name, &context, &no_tools, max_tokens);
        self.load_images(&mut request, session_id).await;

        Ok((
            model_name,
            request,
            message_service,
            session_service,
            budget,
        ))
    }

    /// Extract text content from an LLM response.
    fn extract_text_from_response(response: &LLMResponse) -> String {
        let mut text = String::new();

        for content in &response.content {
            match content {
                ContentBlock::Text { text: t } => {
                    text.push_str(t);
                }
                ContentBlock::ToolUse { name, input, .. } => {
                    // Format tool use for display
                    text.push_str(&format!("\n[Tool: {}]\n{}\n", name, input));
                }
                _ => {}
            }
        }

        text
    }

    /// Resolve a *final* response into what to store vs. what to display.
    ///
    /// Normally `stored` and `display` are identical (the visible text), with
    /// `thinking` kept separate for the collapsed panel. But some reasoning
    /// models served through Ollama (ornith, DeepSeek-R1, QwQ) put their
    /// *entire* final answer in the reasoning channel and emit an empty
    /// `content` on the closing turn. Left alone, that saved a blank assistant
    /// message - the TUI showed only a collapsed "[Thinking ▸]" toggle with
    /// nothing under it.
    ///
    /// When there is no visible text but there IS thinking, promote the
    /// thinking to the answer (and drop the separate thinking panel, so the
    /// same text is not rendered twice). Crucially, only `display` gets the
    /// `REASONING_ONLY_NOTICE` heads-up; `stored` holds the RAW reasoning. The
    /// stored value is what gets persisted and later replayed into the model's
    /// context as prior assistant text - putting a UI banner there would make
    /// the model think it authored the notice. When a real text block is
    /// present, this promotion never fires and stored == display.
    fn final_text_and_thinking(response: &LLMResponse) -> FinalText {
        let text = Self::extract_text_from_response(response);
        let thinking = Self::extract_thinking_from_response(response);

        if text.trim().is_empty() {
            if let Some(thinking) = thinking {
                return FinalText {
                    display: format!("{}\n\n{}", REASONING_ONLY_NOTICE, thinking),
                    stored: thinking,
                    thinking: None,
                };
            }
        }

        FinalText {
            display: text.clone(),
            stored: text,
            thinking,
        }
    }

    /// Extract thinking content from an LLM response (extended thinking blocks only).
    fn extract_thinking_from_response(response: &LLMResponse) -> Option<String> {
        let mut thinking = String::new();
        for content in &response.content {
            if let ContentBlock::Thinking { thinking: t } = content {
                if !thinking.is_empty() {
                    thinking.push('\n');
                }
                thinking.push_str(t);
            }
        }
        if thinking.is_empty() {
            None
        } else {
            Some(thinking)
        }
    }
}

/// Response from the agent
#[derive(Debug, Clone)]
pub struct AgentResponse {
    /// Message ID in database
    pub message_id: Uuid,

    /// Response content
    pub content: String,

    /// Extended thinking text (Anthropic claude-3-7-sonnet+ only), if present
    pub thinking_text: Option<String>,

    /// Stop reason
    pub stop_reason: Option<StopReason>,

    /// Token usage
    pub usage: crate::llm::provider::TokenUsage,

    /// Cost in USD
    pub cost: f64,

    /// Model used
    pub model: String,

    /// Name of the provider that served this response (e.g. "ollama",
    /// "openai", "anthropic"). Lets the TUI show which backend answered.
    pub provider_name: String,

    /// Runtime performance metrics, if the provider exposes them
    /// (currently only the native Ollama provider).
    pub perf_metrics: Option<crate::llm::provider::PerfMetrics>,

    /// How full the context window was for the last request of this turn.
    pub context: Option<ContextUsage>,

    /// One-line summary of the tool calls behind this answer, if any.
    pub tool_summary: Option<String>,

    /// What an Ask request refused, as one line for the user.
    pub refusals: Option<String>,

    /// The mode the request ran in.
    pub chat_mode: ChatMode,

    /// Every tool call behind this answer, in order.
    pub tool_log: Vec<ToolCallRecord>,

    /// What the request changed, when it has a checkpoint of its own.
    pub task: Option<super::commit::TaskChanges>,

    /// Why the model was told to stop, when a limit or a loop guard did.
    pub stopped: Option<String>,

    /// What Crustly's own checks of the changes found. `None` when the
    /// request could change nothing, or verification is off.
    pub verification: Option<Box<crate::verification::Report>>,
}

/// Streaming response from the agent
pub struct AgentStreamResponse {
    /// Session ID
    pub session_id: Uuid,

    /// Message ID that will be created
    pub message_id: Uuid,

    /// Stream of events
    pub stream: ProviderStream,

    /// Model being used
    pub model: String,
}

#[cfg(test)]
mod ask_tests;
#[cfg(test)]
mod authority_tests;
#[cfg(test)]
mod event_tests;
#[cfg(test)]
mod git_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use crate::llm::provider::{LLMRequest, LLMResponse, TokenUsage};
    use crate::llm::tools::ToolCapability;
    use async_trait::async_trait;

    /// Mock provider for testing
    struct MockProvider;

    #[async_trait]
    impl Provider for MockProvider {
        async fn complete(
            &self,
            _request: LLMRequest,
        ) -> crate::llm::provider::Result<LLMResponse> {
            Ok(LLMResponse {
                id: "test-response-1".to_string(),
                model: "mock-model".to_string(),
                content: vec![ContentBlock::Text {
                    text: "This is a test response".to_string(),
                }],
                stop_reason: Some(StopReason::EndTurn),
                usage: TokenUsage {
                    input_tokens: 10,
                    output_tokens: 20,
                },
                cache_metrics: None,
                perf_metrics: None,
            })
        }

        async fn stream(
            &self,
            _request: LLMRequest,
        ) -> crate::llm::provider::Result<ProviderStream> {
            unimplemented!("Streaming not needed for basic tests")
        }

        fn name(&self) -> &str {
            "mock"
        }

        fn default_model(&self) -> &str {
            "mock-model"
        }

        fn supported_models(&self) -> Vec<String> {
            vec!["mock-model".to_string()]
        }

        fn context_window(&self, _model: &str) -> Option<u32> {
            Some(4096)
        }

        fn calculate_cost(&self, _model: &str, _input: u32, _output: u32) -> f64 {
            0.001 // Mock cost
        }
    }

    /// Regression: the loop-detection signature for edit_file/write_file/
    /// read_file read the `file_path` key, but the tools' canonical input key
    /// is `path` (file_path is only an alias). So a real call using `path`
    /// produced a bare `edit_file:` signature; two edits to *different* paths
    /// then collided and the loop detector aborted the second before it ran -
    /// which is exactly why an approved `edit_file ./exercice1` never executed.
    #[test]
    fn signature_uses_path_key_so_different_edits_do_not_collide() {
        let a = tool_call_signature(
            "edit_file",
            &serde_json::json!({ "path": "./exercice1", "operation": "create" }),
        );
        let b = tool_call_signature(
            "edit_file",
            &serde_json::json!({ "path": "./exercice2", "operation": "create" }),
        );
        assert!(a.starts_with("edit_file:./exercice1#"), "{a}");
        assert_ne!(a, b, "different paths must yield different signatures");
    }

    #[test]
    fn signature_accepts_file_path_alias() {
        // The alias must still work and agree with the canonical key.
        let via_alias =
            tool_call_signature("read_file", &serde_json::json!({ "file_path": "src/x.rs" }));
        let via_path = tool_call_signature("read_file", &serde_json::json!({ "path": "src/x.rs" }));
        assert_eq!(via_alias, "read_file:src/x.rs");
        assert_eq!(via_alias, via_path);
    }

    #[test]
    fn signature_distinguishes_same_tool_different_args() {
        // A quick sweep across the tools with dedicated signature rules.
        let sig = tool_call_signature;
        assert_ne!(
            sig("write_file", &serde_json::json!({ "path": "a" })),
            sig("write_file", &serde_json::json!({ "path": "b" }))
        );
        assert_ne!(
            sig("bash", &serde_json::json!({ "command": "mkdir a" })),
            sig("bash", &serde_json::json!({ "command": "mkdir b" }))
        );
        assert_ne!(
            sig("ls", &serde_json::json!({ "path": "src" })),
            sig("ls", &serde_json::json!({ "path": "tests" }))
        );
    }

    /// Regression: gemma4 rubber-stamped plan tasks 3-4 - bare
    /// `complete_task(success=true)` calls with zero tool activity in
    /// between - leaving a "Completed" plan whose work was never done.
    /// Unearned success must be refused; every honest path must pass.
    #[test]
    fn plan_completion_gate_decision_matrix() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let session = Uuid::new_v4();
        let complete_ok = serde_json::json!({
            "operation": "complete_task", "task_order": 2, "success": true, "output": "done"
        });

        // The observed failure: success=true, no evidence, no artifacts.
        let rejection = plan_completion_rejection(&complete_ok, 0, dir, session);
        assert!(rejection.is_some(), "unearned success=true must be refused");
        assert!(
            rejection.unwrap().contains("skip_task"),
            "the refusal must teach the honest ways out"
        );

        // Evidence of work since the last completion -> allowed.
        assert!(plan_completion_rejection(&complete_ok, 1, dir, session).is_none());

        // Honest failure and unrelated plan operations are never gated.
        let failed = serde_json::json!({
            "operation": "complete_task", "task_order": 2, "success": false, "output": "broke"
        });
        assert!(plan_completion_rejection(&failed, 0, dir, session).is_none());
        let add = serde_json::json!({ "operation": "add_task", "title": "T" });
        assert!(plan_completion_rejection(&add, 0, dir, session).is_none());

        // Artifacts that exist on disk are verifiable evidence...
        std::fs::write(dir.join("made.py"), "x").unwrap();
        let with_real_artifact = serde_json::json!({
            "operation": "complete_task", "task_order": 2, "success": true,
            "output": "done", "artifacts": ["made.py"]
        });
        assert!(plan_completion_rejection(&with_real_artifact, 0, dir, session).is_none());

        // ...but claimed artifacts that DON'T exist are a firm refusal.
        let with_fake_artifact = serde_json::json!({
            "operation": "complete_task", "task_order": 2, "success": true,
            "output": "done", "artifacts": ["made.py", "ghost.py"]
        });
        let rejection = plan_completion_rejection(&with_fake_artifact, 0, dir, session);
        assert!(
            rejection.as_deref().is_some_and(|m| m.contains("ghost.py")),
            "missing artifacts must be named, got: {rejection:?}"
        );

        // A Research task legitimately changes nothing - exempt via the plan
        // file's task type.
        let mut plan =
            crate::plan::PlanDocument::new(session, "Investigate".to_string(), String::new());
        plan.tasks.push(crate::plan::PlanTask::new(
            2,
            "Read the codebase".to_string(),
            String::new(),
            crate::plan::TaskType::Research,
        ));
        std::fs::write(
            dir.join(format!(".crustly_plan_{session}.json")),
            serde_json::to_string(&plan).unwrap(),
        )
        .unwrap();
        assert!(
            plan_completion_rejection(&complete_ok, 0, dir, session).is_none(),
            "a Research task must complete without mutating evidence"
        );
    }

    fn response_with(content: Vec<ContentBlock>) -> LLMResponse {
        LLMResponse {
            id: "r".to_string(),
            model: "m".to_string(),
            content,
            stop_reason: Some(StopReason::EndTurn),
            usage: TokenUsage {
                input_tokens: 1,
                output_tokens: 1,
            },
            cache_metrics: None,
            perf_metrics: None,
        }
    }

    /// Regression: a reasoning model (ornith, DeepSeek-R1, QwQ via Ollama)
    /// answered entirely inside its thinking channel and returned an empty
    /// `content` on the final turn. That saved a blank assistant message - the
    /// TUI showed only a collapsed "[Thinking ▸]" toggle with no answer under
    /// it. The thinking must be promoted to the visible answer, AND removed
    /// from the separate thinking panel so the same text is not shown twice.
    ///
    /// The `display` value carries the reasoning-only notice for the user, but
    /// `stored` (persisted and replayed into model context) must be the RAW
    /// reasoning with NO notice - otherwise the model sees the UI banner as its
    /// own prior words on the next turn.
    #[test]
    fn final_text_falls_back_to_thinking_when_there_is_no_visible_text() {
        let reasoning = "The directory contains src/, README.md and main.rs.";
        let response = response_with(vec![ContentBlock::Thinking {
            thinking: reasoning.to_string(),
        }]);
        let ft = AgentService::final_text_and_thinking(&response);

        assert!(
            ft.display.starts_with(REASONING_ONLY_NOTICE),
            "the display value must carry the heads-up, got: {}",
            ft.display
        );
        assert!(
            ft.display.contains(reasoning),
            "the promoted reasoning must be present in the display value"
        );

        assert_eq!(
            ft.stored, reasoning,
            "the STORED value must be the raw reasoning with no UI notice, \
             so the banner never leaks into model-facing history"
        );
        assert!(
            !ft.stored.contains(REASONING_ONLY_NOTICE),
            "the notice must not be persisted"
        );
        assert!(
            ft.thinking.is_none(),
            "promoted thinking must not also render in the thinking panel"
        );
    }

    /// The promotion must NOT fire when a real text block is present: the
    /// visible answer is used and thinking stays separate (collapsed).
    #[test]
    fn final_text_prefers_visible_text_and_keeps_thinking_separate() {
        let response = response_with(vec![
            ContentBlock::Thinking {
                thinking: "internal reasoning".to_string(),
            },
            ContentBlock::Text {
                text: "Here is the answer.".to_string(),
            },
        ]);
        let ft = AgentService::final_text_and_thinking(&response);
        assert_eq!(ft.display, "Here is the answer.");
        assert_eq!(
            ft.stored, "Here is the answer.",
            "with a real text block, stored == display"
        );
        assert_eq!(ft.thinking.as_deref(), Some("internal reasoning"));
    }

    /// A genuinely empty response (no text, no thinking) stays empty - the
    /// fallback has nothing to offer and must not invent content.
    #[test]
    fn final_text_of_an_empty_response_is_empty() {
        let response = response_with(vec![]);
        let ft = AgentService::final_text_and_thinking(&response);
        assert_eq!(ft.display, "");
        assert_eq!(ft.stored, "");
        assert!(ft.thinking.is_none());
    }

    async fn create_test_service() -> (AgentService, Uuid) {
        let db = Database::connect_in_memory().await.unwrap();
        db.run_migrations().await.unwrap();
        let pool = db.pool().clone();

        let context = ServiceContext::new(pool);
        let provider = Arc::new(MockProvider);

        let agent_service = AgentService::new(provider, context.clone());

        // Create a test session
        let session_service = SessionService::new(context);
        let session = session_service
            .create_session(Some("Test Session".to_string()))
            .await
            .unwrap();

        (agent_service, session.id)
    }

    #[tokio::test]
    async fn test_agent_service_creation() {
        let (agent_service, _) = create_test_service().await;
        assert_eq!(agent_service.max_tool_iterations, 10);
    }

    #[tokio::test]
    async fn test_send_message() {
        let (agent_service, session_id) = create_test_service().await;

        let response = agent_service
            .send_message(session_id, "Hello, world!".to_string(), None)
            .await
            .unwrap();

        assert!(!response.content.is_empty());
        assert_eq!(response.model, "mock-model");
        assert!(response.cost > 0.0);
    }

    #[tokio::test]
    async fn test_send_message_with_system_prompt() {
        let (agent_service, session_id) = create_test_service().await;

        let agent_service =
            agent_service.with_system_prompt("You are a helpful assistant.".to_string());

        let response = agent_service
            .send_message(session_id, "Hello!".to_string(), None)
            .await
            .unwrap();

        assert!(!response.content.is_empty());
    }

    /// Regression: the working directory was threaded into `ToolExecutionContext`
    /// but never into the system prompt, so the prompt told the model to "operate
    /// on the current working directory" without ever saying which one that was.
    /// Asked to list "the current folder", the model had to guess where it was -
    /// and guessing is when they invent `~/` paths or fabricate contents.
    #[tokio::test]
    async fn system_prompt_tells_the_model_the_working_directory() {
        let (agent_service, _session_id) = create_test_service().await;
        let workdir = std::env::temp_dir().join("crustly-cwd-test");

        let agent_service = agent_service
            .with_system_prompt("You are a helpful assistant.".to_string())
            .with_working_directory(workdir.clone());

        let prompt = agent_service
            .system_prompt_with_env()
            .expect("a system prompt was set");

        assert!(
            prompt.contains(&workdir.display().to_string()),
            "the model must be told its working directory; prompt was:\n{prompt}"
        );
        assert!(
            prompt.contains("You are a helpful assistant."),
            "the base prompt must be preserved, not replaced"
        );
    }

    /// With no system prompt configured there is nothing to append to, and the
    /// environment block must not conjure one into existence.
    #[tokio::test]
    async fn system_prompt_with_env_is_none_when_no_prompt_is_set() {
        let (agent_service, _session_id) = create_test_service().await;
        assert!(agent_service.system_prompt_with_env().is_none());
    }

    // Sub-agent approval: see `sub_agents_without_an_approval_prompt_cannot_run_gated_tools`
    // and `sub_agent_tool_calls_are_approved_through_the_parent_s_prompt`.

    /// Mock provider that simulates tool use
    struct MockProviderWithTools {
        call_count: std::sync::Mutex<usize>,
    }

    impl MockProviderWithTools {
        fn new() -> Self {
            Self {
                call_count: std::sync::Mutex::new(0),
            }
        }
    }

    #[async_trait]
    impl Provider for MockProviderWithTools {
        async fn complete(
            &self,
            _request: LLMRequest,
        ) -> crate::llm::provider::Result<LLMResponse> {
            let mut count = self.call_count.lock().unwrap();
            *count += 1;
            let call_num = *count;

            if call_num == 1 {
                // First call: request tool use
                Ok(LLMResponse {
                    id: "test-response-1".to_string(),
                    model: "mock-model".to_string(),
                    content: vec![
                        ContentBlock::Text {
                            text: "I'll use the test tool.".to_string(),
                        },
                        ContentBlock::ToolUse {
                            id: "tool-1".to_string(),
                            name: "test_tool".to_string(),
                            input: serde_json::json!({"message": "test"}),
                        },
                    ],
                    stop_reason: Some(StopReason::ToolUse),
                    usage: TokenUsage {
                        input_tokens: 10,
                        output_tokens: 20,
                    },
                    cache_metrics: None,
                    perf_metrics: None,
                })
            } else {
                // Second call: final response after tool execution
                Ok(LLMResponse {
                    id: "test-response-2".to_string(),
                    model: "mock-model".to_string(),
                    content: vec![ContentBlock::Text {
                        text: "Tool execution completed successfully.".to_string(),
                    }],
                    stop_reason: Some(StopReason::EndTurn),
                    usage: TokenUsage {
                        input_tokens: 15,
                        output_tokens: 25,
                    },
                    cache_metrics: None,
                    perf_metrics: None,
                })
            }
        }

        async fn stream(
            &self,
            _request: LLMRequest,
        ) -> crate::llm::provider::Result<ProviderStream> {
            unimplemented!("Streaming not needed for tool tests")
        }

        fn name(&self) -> &str {
            "mock-with-tools"
        }

        fn default_model(&self) -> &str {
            "mock-model"
        }

        fn supported_models(&self) -> Vec<String> {
            vec!["mock-model".to_string()]
        }

        fn context_window(&self, _model: &str) -> Option<u32> {
            Some(4096)
        }

        fn calculate_cost(&self, _model: &str, _input: u32, _output: u32) -> f64 {
            0.001
        }
    }

    /// Mock tool for testing
    struct MockTool;

    #[async_trait]
    impl crate::llm::tools::Tool for MockTool {
        fn name(&self) -> &str {
            "test_tool"
        }

        fn description(&self) -> &str {
            "A test tool"
        }

        fn input_schema(&self) -> serde_json::Value {
            serde_json::json!({
                "type": "object",
                "properties": {
                    "message": {"type": "string"}
                }
            })
        }

        fn capabilities(&self) -> Vec<crate::llm::tools::ToolCapability> {
            vec![]
        }

        fn requires_approval(&self) -> bool {
            false
        }

        async fn execute(
            &self,
            _input: serde_json::Value,
            _context: &crate::llm::tools::ToolExecutionContext,
        ) -> crate::llm::tools::Result<crate::llm::tools::ToolResult> {
            Ok(crate::llm::tools::ToolResult::success(
                "Tool executed successfully".to_string(),
            ))
        }
    }

    #[tokio::test]
    async fn test_send_message_with_tool_execution() {
        let db = Database::connect_in_memory().await.unwrap();
        db.run_migrations().await.unwrap();
        let pool = db.pool().clone();

        let context = ServiceContext::new(pool);
        let provider = Arc::new(MockProviderWithTools::new());

        // Create tool registry and register our test tool
        let mut registry = ToolRegistry::new();
        registry.register(Arc::new(MockTool));

        let agent_service = AgentService::new(provider, context.clone())
            .with_tool_registry(Arc::new(registry))
            .with_auto_approve_tools(true);

        // Create a test session
        let session_service = SessionService::new(context);
        let session = session_service
            .create_session(Some("Test Session".to_string()))
            .await
            .unwrap();

        // Send message with tool execution
        let response = agent_service
            .send_message_with_tools(session.id, "Use the test tool".to_string(), None)
            .await
            .unwrap();

        assert!(!response.content.is_empty());
        assert!(response.content.contains("completed successfully"));
        assert_eq!(response.model, "mock-model");
        // Should have tokens from both calls
        assert!(response.usage.input_tokens >= 25); // 10 + 15
        assert!(response.usage.output_tokens >= 45); // 20 + 25
    }

    #[test]
    fn loop_detection_recovery_message_logic() {
        assert!(is_parallelizable("read_file"));
        assert!(is_parallelizable("glob"));
        assert!(is_parallelizable("grep"));
        assert!(!is_parallelizable("bash"));
        assert!(!is_parallelizable("write_file"));
        assert!(!is_parallelizable("edit_file"));
    }

    /// The TUI streams (`events` is set), so its tool calls reach the agent only
    /// through `drain_stream_to_response`. A provider-level test that inspects raw
    /// StreamEvents does NOT cover this: it can pass while the assembled
    /// `LLMResponse` carries no ToolUse block at all, which is exactly the
    /// "model says it will run ls, then nothing happens" bug.
    ///
    ///   cargo test --features ollama -- --ignored streamed_ollama_tool_call_survives_drain
    #[cfg(feature = "ollama")]
    #[tokio::test]
    #[ignore = "requires a running Ollama with a tool-capable model"]
    async fn streamed_ollama_tool_call_survives_drain() {
        use crate::llm::provider::{OllamaProvider, Provider, Tool};

        let model = std::env::var("OLLAMA_MODEL").unwrap_or_else(|_| "ornith:9b".to_string());
        let provider = OllamaProvider::default_local().with_default_model(model.clone());

        let request = LLMRequest::new(
            &model,
            vec![Message::user("list all files into current folder")],
        )
        .with_tools(vec![Tool {
            name: "bash".to_string(),
            description: "Run a shell command".to_string(),
            input_schema: serde_json::json!({
                "type": "object",
                "properties": {"command": {"type": "string"}},
                "required": ["command"],
            }),
        }])
        // Mirror the agent loop's request exactly: it sets max_tokens and a
        // system prompt, and the TUI streams. Any of these can change whether
        // the model emits a tool call at all.
        .with_max_tokens(4096)
        .with_system(crate::cli::SYSTEM_PROMPT.to_string())
        .with_streaming();

        let stream = provider.stream(request).await.expect("stream starts");
        let response = drain_stream_to_response(stream, None, &model, None)
            .await
            .expect("stream drains");

        let tool_uses: Vec<_> = response
            .content
            .iter()
            .filter(|b| matches!(b, ContentBlock::ToolUse { .. }))
            .collect();

        assert!(
            !tool_uses.is_empty(),
            "assembled response carried no ToolUse block, so the agent would log \
             'Found 0 tool uses' and end the turn. Blocks: {:?}, stop_reason: {:?}",
            response.content,
            response.stop_reason
        );
        assert_eq!(response.stop_reason, Some(StopReason::ToolUse));
    }

    #[tokio::test]
    async fn drain_stream_to_response_carries_perf_metrics_through() {
        use crate::llm::provider::types::MessageDelta;
        use crate::llm::provider::ContentDelta;

        let events: Vec<crate::llm::provider::Result<StreamEvent>> = vec![
            Ok(StreamEvent::ContentBlockStart {
                index: 0,
                content_block: ContentBlock::Text {
                    text: String::new(),
                },
            }),
            Ok(StreamEvent::ContentBlockDelta {
                index: 0,
                delta: ContentDelta::TextDelta {
                    text: "hi".to_string(),
                },
            }),
            Ok(StreamEvent::ContentBlockStop { index: 0 }),
            Ok(StreamEvent::MessageDelta {
                delta: MessageDelta {
                    stop_reason: Some(StopReason::EndTurn),
                    stop_sequence: None,
                },
                usage: TokenUsage {
                    input_tokens: 5,
                    output_tokens: 10,
                },
                perf_metrics: Some(PerfMetrics {
                    load_duration_ms: Some(50),
                    prompt_eval_duration_ms: Some(20),
                    eval_duration_ms: Some(200),
                    total_duration_ms: Some(270),
                    model_was_loaded: Some(true),
                    ..Default::default()
                }),
            }),
            Ok(StreamEvent::MessageStop),
        ];
        let stream: ProviderStream = Box::pin(futures::stream::iter(events));

        let response = drain_stream_to_response(stream, None, "mock-model", None)
            .await
            .unwrap();

        // This is the regression this test guards against: PerfMetrics
        // reported mid-stream by the provider must survive
        // drain_stream_to_response instead of being discarded (previously
        // hardcoded to `None` regardless of what the stream carried).
        let perf = response
            .perf_metrics
            .expect("perf metrics should survive draining the stream");
        assert_eq!(perf.eval_duration_ms, Some(200));
        assert_eq!(perf.model_was_loaded, Some(true));
    }

    #[tokio::test]
    async fn drain_stream_assembles_anthropic_tool_input_from_json_deltas() {
        use crate::llm::provider::types::MessageDelta;
        use crate::llm::provider::ContentDelta;

        // Anthropic streams a tool_use block with an empty `input`, then sends
        // the real arguments as `input_json_delta` fragments before the stop.
        let events: Vec<crate::llm::provider::Result<StreamEvent>> = vec![
            Ok(StreamEvent::ContentBlockStart {
                index: 0,
                content_block: ContentBlock::ToolUse {
                    id: "toolu_1".to_string(),
                    name: "read_file".to_string(),
                    input: serde_json::json!({}),
                },
            }),
            Ok(StreamEvent::ContentBlockDelta {
                index: 0,
                delta: ContentDelta::InputJsonDelta {
                    partial_json: "{\"file_path\":".to_string(),
                },
            }),
            Ok(StreamEvent::ContentBlockDelta {
                index: 0,
                delta: ContentDelta::InputJsonDelta {
                    partial_json: "\"src/main.rs\"}".to_string(),
                },
            }),
            Ok(StreamEvent::ContentBlockStop { index: 0 }),
            Ok(StreamEvent::MessageDelta {
                delta: MessageDelta {
                    stop_reason: Some(StopReason::ToolUse),
                    stop_sequence: None,
                },
                usage: TokenUsage {
                    input_tokens: 5,
                    output_tokens: 10,
                },
                perf_metrics: None,
            }),
            Ok(StreamEvent::MessageStop),
        ];
        let stream: ProviderStream = Box::pin(futures::stream::iter(events));

        let response = drain_stream_to_response(stream, None, "claude-3-5-sonnet", None)
            .await
            .unwrap();

        // Regression: the streamed tool call must carry its assembled arguments
        // instead of the empty `{}` from ContentBlockStart.
        let tool = response
            .content
            .iter()
            .find_map(|b| match b {
                ContentBlock::ToolUse { name, input, .. } => Some((name.clone(), input.clone())),
                _ => None,
            })
            .expect("response must contain a tool use block");
        assert_eq!(tool.0, "read_file");
        assert_eq!(
            tool.1,
            serde_json::json!({"file_path": "src/main.rs"}),
            "input_json_delta fragments must be assembled into the tool input"
        );
    }

    // ── Context budget, tool profile and overflow recovery ──────────────────

    /// Provider that answers from a script, one entry per call, and records
    /// every request it receives.
    struct ScriptedProvider {
        name: &'static str,
        model: &'static str,
        window: u32,
        script:
            std::sync::Mutex<std::collections::VecDeque<crate::llm::provider::Result<LLMResponse>>>,
        requests: std::sync::Mutex<Vec<LLMRequest>>,
    }

    impl ScriptedProvider {
        fn new(window: u32, script: Vec<crate::llm::provider::Result<LLMResponse>>) -> Self {
            Self {
                name: "scripted",
                model: "scripted-model",
                window,
                script: std::sync::Mutex::new(script.into()),
                requests: std::sync::Mutex::new(Vec::new()),
            }
        }

        fn named(mut self, name: &'static str, model: &'static str) -> Self {
            self.name = name;
            self.model = model;
            self
        }

        fn requests(&self) -> Vec<LLMRequest> {
            self.requests.lock().unwrap().clone()
        }
    }

    #[async_trait]
    impl Provider for ScriptedProvider {
        async fn complete(&self, request: LLMRequest) -> crate::llm::provider::Result<LLMResponse> {
            self.requests.lock().unwrap().push(request);
            self.script
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or_else(|| Ok(text_reply("done")))
        }

        async fn stream(
            &self,
            _request: LLMRequest,
        ) -> crate::llm::provider::Result<ProviderStream> {
            unimplemented!("tests use the non-streaming path")
        }

        fn name(&self) -> &str {
            self.name
        }

        fn default_model(&self) -> &str {
            self.model
        }

        fn supported_models(&self) -> Vec<String> {
            vec![self.model.to_string()]
        }

        fn context_window(&self, model: &str) -> Option<u32> {
            match model {
                "small-model" => Some(8192),
                "mid-model" => Some(32_768),
                "big-model" => Some(128_000),
                "unknown-window-model" => None,
                _ => Some(self.window),
            }
        }

        fn calculate_cost(&self, _model: &str, _input: u32, _output: u32) -> f64 {
            0.0
        }
    }

    fn text_reply(text: &str) -> LLMResponse {
        LLMResponse {
            id: "r".to_string(),
            model: "scripted-model".to_string(),
            content: vec![ContentBlock::Text {
                text: text.to_string(),
            }],
            stop_reason: Some(StopReason::EndTurn),
            usage: TokenUsage {
                input_tokens: 0,
                output_tokens: 1,
            },
            cache_metrics: None,
            perf_metrics: None,
        }
    }

    fn tool_call(name: &str, input: serde_json::Value) -> LLMResponse {
        LLMResponse {
            id: "r".to_string(),
            model: "scripted-model".to_string(),
            content: vec![ContentBlock::ToolUse {
                id: "call-1".to_string(),
                name: name.to_string(),
                input,
            }],
            stop_reason: Some(StopReason::ToolUse),
            usage: TokenUsage {
                input_tokens: 0,
                output_tokens: 1,
            },
            cache_metrics: None,
            perf_metrics: None,
        }
    }

    /// Tool with a configurable name and approval requirement.
    struct NamedTool {
        name: &'static str,
        requires_approval: bool,
    }

    #[async_trait]
    impl crate::llm::tools::Tool for NamedTool {
        fn name(&self) -> &str {
            self.name
        }

        fn description(&self) -> &str {
            "A named test tool"
        }

        fn input_schema(&self) -> serde_json::Value {
            serde_json::json!({"type": "object", "properties": {}})
        }

        fn capabilities(&self) -> Vec<ToolCapability> {
            vec![]
        }

        fn is_read_only(&self, _input: &serde_json::Value) -> bool {
            matches!(self.name, "read_file" | "grep")
        }
        fn requires_approval(&self) -> bool {
            self.requires_approval
        }

        async fn execute(
            &self,
            _input: serde_json::Value,
            _context: &ToolExecutionContext,
        ) -> crate::llm::tools::Result<crate::llm::tools::ToolResult> {
            Ok(crate::llm::tools::ToolResult::success(format!(
                "{} ran",
                self.name
            )))
        }
    }

    fn registry_of(tools: &[(&'static str, bool)]) -> Arc<ToolRegistry> {
        let mut registry = ToolRegistry::new();
        for &(name, requires_approval) in tools {
            registry.register(Arc::new(NamedTool {
                name,
                requires_approval,
            }));
        }
        Arc::new(registry)
    }

    async fn session_for(context: &ServiceContext) -> Uuid {
        SessionService::new(context.clone())
            .create_session(Some("Test".to_string()))
            .await
            .unwrap()
            .id
    }

    async fn test_context() -> ServiceContext {
        let db = Database::connect_in_memory().await.unwrap();
        db.run_migrations().await.unwrap();
        ServiceContext::new(db.pool().clone())
    }

    fn tool_names(request: &LLMRequest) -> Vec<String> {
        let mut names: Vec<String> = request
            .tools
            .iter()
            .flatten()
            .map(|t| t.name.clone())
            .collect();
        names.sort();
        names
    }

    /// With the auto profile on a small window, requests carry only the core
    /// tools, and a call to a tool outside them gets an error result instead
    /// of running.
    #[tokio::test]
    async fn auto_profile_sends_core_tools_on_a_small_window() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            8192,
            vec![
                Ok(tool_call("web_fetch", serde_json::json!({}))),
                Ok(text_reply("answer")),
            ],
        ));
        let service = AgentService::new(provider.clone(), context)
            .with_tool_registry(registry_of(&[
                ("read_file", false),
                ("grep", false),
                ("web_fetch", false),
            ]))
            .with_tool_profile(ToolProfile::Auto, Vec::new())
            .with_system_prompt("full prompt".to_string())
            .with_core_system_prompt("core prompt".to_string());

        let response = service
            .send_message_with_tools(session, "fetch it".to_string(), None)
            .await
            .unwrap();

        let requests = provider.requests();
        assert_eq!(tool_names(&requests[0]), vec!["grep", "read_file"]);
        assert!(requests[0]
            .system
            .as_deref()
            .unwrap()
            .starts_with("core prompt"));

        // The hidden tool did not run: its result is an error naming the
        // tools that are available.
        let result = requests[1]
            .messages
            .iter()
            .flat_map(|m| m.content.iter())
            .find_map(|b| match b {
                ContentBlock::ToolResult {
                    content, is_error, ..
                } => Some((content, *is_error)),
                _ => None,
            })
            .unwrap();
        assert_eq!(result.1, Some(true));
        assert!(result.0.contains("not available"), "got: {}", result.0);
        assert!(!result.0.contains("web_fetch ran"));

        let usage = response.context.expect("context usage is reported");
        assert!(usage.core_tools_only);
        assert_eq!(usage.tool_count, 2);
        assert_eq!(usage.window, 8192);
    }

    #[tokio::test]
    async fn auto_profile_sends_every_tool_on_a_large_window() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(128_000, vec![Ok(text_reply("hi"))]));
        let service = AgentService::new(provider.clone(), context)
            .with_tool_registry(registry_of(&[("read_file", false), ("web_fetch", false)]))
            .with_tool_profile(ToolProfile::Auto, Vec::new());

        service
            .send_message_with_tools(session, "hi".to_string(), None)
            .await
            .unwrap();

        assert_eq!(
            tool_names(&provider.requests()[0]),
            vec!["read_file", "web_fetch"]
        );
        assert_eq!(
            service.exposed_tool_names(ChatMode::Code),
            vec!["read_file", "web_fetch"]
        );
    }

    /// A model that calls a tool by an alias (`Bash`) must reach the approval
    /// gate under the registered name: AutoPlan's high-risk check matches
    /// registered names only, so the alias used to skip it.
    #[tokio::test]
    async fn approval_callback_sees_the_canonical_tool_name() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![
                Ok(tool_call("Bash", serde_json::json!({}))),
                Ok(text_reply("done")),
            ],
        ));
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen_in_callback = seen.clone();
        let callback: ApprovalCallback = Arc::new(move |info: ToolApprovalInfo| {
            seen_in_callback.lock().unwrap().push(info.tool_name);
            Box::pin(async { Ok(true) })
        });
        let service = AgentService::new(provider, context)
            .with_tool_registry(registry_of(&[("bash", true)]))
            .with_approval_callback(Some(callback));

        service
            .send_message_with_tools(session, "run it".to_string(), None)
            .await
            .unwrap();

        assert_eq!(*seen.lock().unwrap(), vec!["bash".to_string()]);
    }

    /// When the provider says the prompt overflowed its window, the loop
    /// compacts the history and retries the same round instead of failing.
    #[tokio::test]
    async fn refused_reply_is_an_error_and_runs_no_tool() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let mut refused = tool_call("ls", serde_json::json!({}));
        refused.stop_reason = Some(StopReason::Refusal);
        let provider = Arc::new(ScriptedProvider::new(128_000, vec![Ok(refused)]));
        let service = AgentService::new(provider.clone(), context);

        let error = service
            .send_message_with_tools(session, "question".to_string(), None)
            .await
            .unwrap_err();

        assert!(error.to_string().contains("declined"), "{error}");
        assert_eq!(provider.requests().len(), 1, "no tool round followed");
    }

    #[tokio::test]
    async fn context_overflow_compacts_and_retries_the_round() {
        use crate::llm::provider::ProviderError;

        let context = test_context().await;
        let session = session_for(&context).await;
        let messages = MessageService::new(context.clone());
        for i in 0..6 {
            messages
                .create_message(session, "user".to_string(), format!("question {i}"))
                .await
                .unwrap();
            messages
                .create_message(session, "assistant".to_string(), format!("answer {i}"))
                .await
                .unwrap();
        }

        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![
                Err(ProviderError::ContextLengthExceeded(200_000)),
                Ok(text_reply("fits now")),
            ],
        ));
        let service = AgentService::new(provider.clone(), context.clone());

        let response = service
            .send_message_with_tools(session, "next question".to_string(), None)
            .await
            .unwrap();

        assert_eq!(response.content, "fits now");
        let requests = provider.requests();
        assert_eq!(requests.len(), 2, "one failed attempt, one retry");
        assert!(
            requests[1].messages.len() < requests[0].messages.len(),
            "the retry must carry less history"
        );
        // The retried request opens with a user message and carries the
        // summary of what was dropped in its system prompt.
        assert!(matches!(
            requests[1].messages[0].role,
            crate::llm::provider::Role::User
        ));
        assert!(requests[1]
            .system
            .as_deref()
            .unwrap()
            .contains("Earlier in this conversation (compacted)"));

        let records: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM compaction_records")
            .fetch_one(&*context.pool)
            .await
            .unwrap();
        assert_eq!(records, 1);
    }

    /// An overflow that compaction cannot fix (nothing left to drop) is
    /// reported, not retried forever.
    #[tokio::test]
    async fn context_overflow_with_nothing_to_free_is_an_error() {
        use crate::llm::provider::ProviderError;

        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            8192,
            vec![
                Err(ProviderError::ContextLengthExceeded(9000)),
                Ok(text_reply("unreachable")),
            ],
        ));
        let service = AgentService::new(provider.clone(), context);

        let result = service
            .send_message_with_tools(session, "hello".to_string(), None)
            .await;

        assert!(matches!(result, Err(AgentError::Provider(_))));
        assert_eq!(provider.requests().len(), 1);
    }

    /// If the local estimate already fills the window after compaction, fail
    /// before dispatch instead of sending the one-token minimum request.
    #[tokio::test]
    async fn estimated_context_overflow_is_rejected_before_dispatch() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            128,
            vec![Ok(text_reply("unreachable"))],
        ));
        let service = AgentService::new(provider.clone(), context)
            .with_system_prompt("large system prompt ".repeat(256));

        let result = service
            .send_message_with_tools(session, "hello".to_string(), None)
            .await;

        assert!(matches!(result, Err(AgentError::ContextTooLarge { .. })));
        assert!(
            provider.requests().is_empty(),
            "oversized request was dispatched"
        );
    }

    /// The tool-less path refuses a prompt that fills the window too.
    #[tokio::test]
    async fn estimated_context_overflow_is_rejected_without_tools() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            128,
            vec![Ok(text_reply("unreachable"))],
        ));
        let service = AgentService::new(provider.clone(), context)
            .with_system_prompt("large system prompt ".repeat(256));

        let result = service
            .send_message(session, "hello".to_string(), None)
            .await;

        assert!(matches!(result, Err(AgentError::ContextTooLarge { .. })));
        assert!(
            provider.requests().is_empty(),
            "oversized request was dispatched"
        );
    }

    /// Tool whose result is large, to fill a small window in a few rounds.
    struct BigOutputTool(usize);

    #[async_trait]
    impl crate::llm::tools::Tool for BigOutputTool {
        fn name(&self) -> &str {
            "dump"
        }

        fn description(&self) -> &str {
            "Returns a large result"
        }

        fn input_schema(&self) -> serde_json::Value {
            serde_json::json!({"type": "object", "properties": {}})
        }

        fn capabilities(&self) -> Vec<ToolCapability> {
            vec![]
        }

        fn requires_approval(&self) -> bool {
            false
        }

        async fn execute(
            &self,
            _input: serde_json::Value,
            _context: &ToolExecutionContext,
        ) -> crate::llm::tools::Result<crate::llm::tools::ToolResult> {
            Ok(crate::llm::tools::ToolResult::success(
                "word ".repeat(self.0),
            ))
        }
    }

    /// A prompt the routine room-making before a round leaves too big gets
    /// the deeper compaction an overflow error would get, instead of an
    /// immediate `ContextTooLarge` (or an early switch to the fallback).
    #[tokio::test]
    async fn estimated_overflow_tries_deeper_compaction_first() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let mut registry = ToolRegistry::new();
        registry.register(Arc::new(BigOutputTool(3700)));
        // Two big results overfill an 8,192 window. The routine pass keeps
        // the two most recent tool results; a deeper one elides the older.
        let provider = Arc::new(ScriptedProvider::new(
            8192,
            vec![
                Ok(tool_call("dump", serde_json::json!({}))),
                Ok(tool_call("dump", serde_json::json!({}))),
                Ok(text_reply("fits after compaction")),
            ],
        ));
        let service =
            AgentService::new(provider.clone(), context).with_tool_registry(Arc::new(registry));

        let response = service
            .send_message_with_tools(session, "dump twice".to_string(), None)
            .await
            .expect("deeper compaction makes the request fit");

        assert_eq!(response.content, "fits after compaction");
        let requests = provider.requests();
        assert_eq!(requests.len(), 3);
        assert!(
            requests[2].max_tokens.unwrap_or(0) > 1000,
            "the final request must leave room for an answer: {:?}",
            requests[2].max_tokens
        );
    }

    /// A window the routine pass leaves short of a useful answer, but not
    /// full, is also cut deeper when the conversation is what crowds the
    /// answer out, rather than sent with a few hundred tokens to answer in.
    #[tokio::test]
    async fn a_nearly_full_window_is_cut_deeper_before_sending() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let mut registry = ToolRegistry::new();
        registry.register(Arc::new(BigOutputTool(3300)));
        // Two results leave about 500 of 8,192 tokens: under the 1,024 a
        // useful answer needs, yet not full.
        let provider = Arc::new(ScriptedProvider::new(
            8192,
            vec![
                Ok(tool_call("dump", serde_json::json!({}))),
                Ok(tool_call("dump", serde_json::json!({}))),
                Ok(text_reply("room to answer")),
            ],
        ));
        let service =
            AgentService::new(provider.clone(), context).with_tool_registry(Arc::new(registry));

        let response = service
            .send_message_with_tools(session, "dump twice".to_string(), None)
            .await
            .unwrap();

        assert_eq!(response.content, "room to answer");
        let requests = provider.requests();
        assert_eq!(requests.len(), 3);
        assert!(
            requests[2].max_tokens.unwrap_or(0) >= 1024,
            "the final request must leave a useful answer budget: {:?}",
            requests[2].max_tokens
        );
    }

    /// Before each round, a tight budget elides old tool output first.
    #[tokio::test]
    async fn make_room_elides_old_tool_output_when_the_budget_is_tight() {
        let context = test_context().await;
        let service = AgentService::new(Arc::new(MockProvider), context);
        let mut agent_context = AgentContext::new(Uuid::new_v4(), 8192);
        agent_context.add_message(Message::user("read everything"));
        let big = "fn f() {}\n".repeat(300);
        for i in 0..6 {
            agent_context.add_message(Message {
                role: crate::llm::provider::Role::Assistant,
                content: vec![ContentBlock::ToolUse {
                    id: format!("c{i}"),
                    name: "read_file".to_string(),
                    input: serde_json::json!({}),
                }],
            });
            agent_context.add_message(Message {
                role: crate::llm::provider::Role::User,
                content: vec![ContentBlock::ToolResult {
                    tool_use_id: format!("c{i}"),
                    content: big.clone(),
                    is_error: None,
                }],
            });
        }
        let tools = RequestTools::new(Vec::new());
        assert!(service.measure_budget(&agent_context, &tools).is_tight());
        let before = agent_context.token_count;

        let selection = service.tool_selection(8192);
        assert!(
            service
                .make_room(&mut agent_context, &tools, &selection, 0, None)
                .await
        );

        assert!(agent_context.token_count < before);
        assert!(!service.measure_budget(&agent_context, &tools).is_tight());
    }

    /// Reasoning stays out of the requests, so any amount of it must not make
    /// the budget tight and drop messages the model still needs.
    #[tokio::test]
    async fn long_reasoning_does_not_compact_the_conversation() {
        let context = test_context().await;
        let service = AgentService::new(Arc::new(MockProvider), context);
        let mut agent_context = AgentContext::new(Uuid::new_v4(), 8192);
        for i in 0..8 {
            agent_context.add_message(Message::user(format!("question {i}")));
            agent_context.add_message(Message {
                role: crate::llm::provider::Role::Assistant,
                content: vec![
                    ContentBlock::Thinking {
                        thinking: "let me think about it ".repeat(500),
                    },
                    ContentBlock::Text {
                        text: format!("answer {i}"),
                    },
                ],
            });
        }
        let tools = RequestTools::new(Vec::new());
        let selection = service.tool_selection(8192);

        assert!(!service.measure_budget(&agent_context, &tools).is_tight());
        assert!(
            !service
                .make_room(&mut agent_context, &tools, &selection, 0, None)
                .await
        );
        assert_eq!(agent_context.messages.len(), 16);
    }

    /// The provider's own prompt count corrects later estimates upward, and a
    /// provider switch starts over.
    #[tokio::test]
    async fn calibration_learns_from_the_provider_and_resets_on_switch() {
        let context = test_context().await;
        let mut service = AgentService::new(Arc::new(MockProvider), context);
        let budget = ContextBudget::from_counts(4096, 500, 500, 2, 0, 1.0);
        let mut response = text_reply("x");
        response.usage.input_tokens = 1500;

        service.record_calibration(&response, &budget);
        assert!((service.calibration() - 1.5).abs() < 1e-9);

        // A response served partly from the provider's prompt cache says
        // nothing reliable about the prompt size.
        response.usage.input_tokens = 1900;
        response.cache_metrics = Some(crate::llm::provider::types::CacheMetrics {
            read_tokens: 1000,
            creation_tokens: 0,
        });
        service.record_calibration(&response, &budget);
        assert!((service.calibration() - 1.5).abs() < 1e-9);

        service.set_provider(Arc::new(MockProvider));
        assert_eq!(service.calibration(), 1.0);
    }

    // ── Middleware, cancellation, tool log, project memory (P1) ──────────────

    fn last_user_text(request: &LLMRequest) -> String {
        request
            .messages
            .iter()
            .rev()
            .find(|m| matches!(m.role, crate::llm::provider::Role::User))
            .and_then(|m| {
                m.content.iter().find_map(|b| match b {
                    ContentBlock::Text { text } => Some(text.clone()),
                    _ => None,
                })
            })
            .unwrap_or_default()
    }

    /// At the round limit the loop no longer fails with
    /// `MaxIterationsExceeded`: the pending tool calls get "not run" results
    /// and the model answers, without tools, from the work done so far.
    #[tokio::test]
    async fn round_limit_ends_with_an_answer_instead_of_an_error() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![
                Ok(tool_call("read_file", serde_json::json!({"path": "a.rs"}))),
                Ok(text_reply("Here is what I found so far.")),
            ],
        ));
        let service = AgentService::new(provider.clone(), context)
            .with_tool_registry(registry_of(&[("read_file", false)]))
            .with_max_tool_iterations(1);

        let response = service
            .send_message_with_tools(session, "read the files".to_string(), None)
            .await
            .unwrap();

        assert!(response.content.starts_with("Here is what I found so far."));
        assert!(
            response
                .content
                .contains("Stopped at the limit of 1 tool rounds"),
            "the user is told why: {}",
            response.content
        );
        let requests = provider.requests();
        assert_eq!(requests.len(), 2, "one tool round, then the final answer");
        assert!(
            requests[1].tools.is_none(),
            "the final call offers no tools"
        );
        assert!(last_user_text(&requests[1]).contains("reached the limit"));
    }

    /// When the loop guard stops a stuck model, every pending tool use still
    /// gets a result, so the final request is valid for strict providers.
    #[tokio::test]
    async fn stopping_mid_round_answers_every_pending_tool_call() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let call = || Ok(tool_call("write_file", serde_json::json!({"path": "a.rs"})));
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![call(), call(), Ok(text_reply("Stopping."))],
        ));
        let mut registry = ToolRegistry::new();
        registry.register(Arc::new(WritingTool));
        let service = AgentService::new(provider.clone(), context)
            .with_tool_registry(Arc::new(registry))
            .with_auto_approve_tools(true);

        let response = service
            .send_message_with_tools(session, "write it".to_string(), None)
            .await
            .unwrap();

        assert_eq!(response.content, "Stopping.");
        let final_request = provider.requests().pop().unwrap();
        let uses: Vec<&String> = final_request
            .messages
            .iter()
            .flat_map(|m| m.content.iter())
            .filter_map(|b| match b {
                ContentBlock::ToolUse { id, .. } => Some(id),
                _ => None,
            })
            .collect();
        let results: Vec<&String> = final_request
            .messages
            .iter()
            .flat_map(|m| m.content.iter())
            .filter_map(|b| match b {
                ContentBlock::ToolResult { tool_use_id, .. } => Some(tool_use_id),
                _ => None,
            })
            .collect();
        assert_eq!(uses.len(), results.len(), "every tool use has its result");
        assert!(last_user_text(&final_request).contains("Loop detected"));
    }

    /// Tool that writes files (for the loop guard's modification threshold).
    struct WritingTool;

    #[async_trait]
    impl crate::llm::tools::Tool for WritingTool {
        fn name(&self) -> &str {
            "write_file"
        }
        fn description(&self) -> &str {
            "Writes a file"
        }
        fn input_schema(&self) -> serde_json::Value {
            serde_json::json!({"type": "object", "properties": {"path": {"type": "string"}}})
        }
        fn capabilities(&self) -> Vec<ToolCapability> {
            vec![ToolCapability::WriteFiles]
        }
        fn requires_approval(&self) -> bool {
            false
        }
        async fn execute(
            &self,
            _input: serde_json::Value,
            _context: &ToolExecutionContext,
        ) -> crate::llm::tools::Result<crate::llm::tools::ToolResult> {
            Ok(crate::llm::tools::ToolResult::success(
                "written".to_string(),
            ))
        }
    }

    #[tokio::test]
    async fn a_cancelled_request_stops_with_cancelled() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(128_000, vec![Ok(text_reply("hi"))]));
        let service = AgentService::new(provider.clone(), context);
        let (tx, _rx) = mpsc::unbounded_channel();
        let cancel = CancellationToken::new();
        cancel.cancel();

        let result = service
            .send_message_with_tools_and_mode_streaming(
                session,
                "hello".to_string(),
                None,
                false,
                tx,
                cancel,
            )
            .await;

        assert!(matches!(result, Err(AgentError::Cancelled)));
        assert!(provider.requests().is_empty(), "nothing was sent");
    }

    /// Cancelling while an approval prompt is open ends the request; it does
    /// not wait for an answer that will never come.
    #[tokio::test]
    async fn cancelling_during_an_approval_prompt_ends_the_request() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![Ok(tool_call("bash", serde_json::json!({"command": "ls"})))],
        ));
        // The user cancels while the prompt is open, and never answers it.
        // Cancelling from inside the callback, rather than on a timer, makes
        // sure the request really reached the prompt: on a timer it could
        // be cancelled before the first model call and pass without testing
        // anything.
        let cancel = CancellationToken::new();
        let canceller = cancel.clone();
        let callback: ApprovalCallback = Arc::new(move |_info: ToolApprovalInfo| {
            canceller.cancel();
            Box::pin(std::future::pending())
        });
        let service = AgentService::new(provider.clone(), context.clone())
            .with_tool_registry(registry_of(&[("bash", true)]))
            .with_approval_callback(Some(callback));

        let result = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            service.send_with_options(
                session,
                "list".to_string(),
                None,
                RequestOptions {
                    cancel,
                    ..Default::default()
                },
            ),
        )
        .await
        .expect("cancellation must not hang");

        assert!(matches!(result, Err(AgentError::Cancelled)));
        assert_eq!(provider.requests.lock().unwrap().len(), 1);
    }

    /// A reply claiming an edit that never happened is sent back once, as
    /// gemma4:e2b did: read the file, then "has been updated" with no edit.
    #[tokio::test]
    async fn a_claimed_edit_that_was_not_made_is_sent_back() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![
                Ok(tool_call(
                    "read_file",
                    serde_json::json!({"path": "greet.py"}),
                )),
                Ok(text_reply(
                    "The greet function in greet.py has been updated.",
                )),
                Ok(tool_call(
                    "edit_file",
                    serde_json::json!({"path": "greet.py"}),
                )),
                Ok(text_reply("I have updated greet.py.")),
            ],
        ));
        let service = AgentService::new(provider.clone(), context)
            .with_tool_registry(registry_of(&[("read_file", false), ("edit_file", false)]));

        let response = service
            .send_message_with_tools(session, "use an f-string in greet".to_string(), None)
            .await
            .unwrap();

        assert_eq!(response.content, "I have updated greet.py.");
        let requests = provider.requests();
        assert_eq!(requests.len(), 4);
        let nudge = last_user_text(&requests[2]);
        assert!(nudge.contains("no tool changed any file"), "{nudge}");
    }

    /// Without an edit tool to call, the guard is not applied: the model
    /// could not make the change anyway.
    #[tokio::test]
    async fn a_request_that_cannot_edit_is_not_held_back() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![Ok(text_reply(
                "The greet function in greet.py has been updated.",
            ))],
        ));
        let service = AgentService::new(provider.clone(), context)
            .with_tool_registry(registry_of(&[("read_file", false)]));

        let response = service
            .send_message_with_tools(session, "what changed?".to_string(), None)
            .await
            .unwrap();
        assert_eq!(
            response.content,
            "The greet function in greet.py has been updated."
        );
        assert_eq!(provider.requests().len(), 1);
    }

    /// Without verification, the first reply after an edit is the answer.
    #[tokio::test]
    async fn verification_is_off_unless_enabled() {
        let workdir = tempfile::tempdir().unwrap();
        std::fs::write(workdir.path().join("Cargo.toml"), "[package]").unwrap();
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![
                Ok(tool_call("edit_file", serde_json::json!({"path": "a.rs"}))),
                Ok(text_reply("Done.")),
            ],
        ));
        let service = AgentService::new(provider.clone(), context)
            .with_tool_registry(registry_of(&[("edit_file", false), ("bash", false)]))
            .with_working_directory(workdir.path().to_path_buf());

        let response = service
            .send_message_with_tools(session, "fix".to_string(), None)
            .await
            .unwrap();
        assert_eq!(response.content, "Done.");
        assert!(response.verification.is_none());
        assert_eq!(provider.requests().len(), 2);
    }

    /// The tool calls behind an answer are stored with it and shown to the
    /// model on the next request; requests that edit files are logged to the
    /// progress file.
    #[tokio::test]
    async fn tool_work_is_remembered_across_requests() {
        let workdir = tempfile::tempdir().unwrap();
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![
                Ok(tool_call(
                    "edit_file",
                    serde_json::json!({"path": "src/main.rs"}),
                )),
                Ok(text_reply("Renamed the function.")),
                Ok(text_reply("It was in src/main.rs.")),
            ],
        ));
        let service = AgentService::new(provider.clone(), context.clone())
            .with_tool_registry(registry_of(&[("edit_file", false)]))
            .with_working_directory(workdir.path().to_path_buf())
            .with_progress_file(true);

        service
            .send_message_with_tools(session, "rename main_loop".to_string(), None)
            .await
            .unwrap();
        service
            .send_message_with_tools(session, "where was it?".to_string(), None)
            .await
            .unwrap();

        let stored = MessageService::new(context)
            .list_messages_for_session(session)
            .await
            .unwrap();
        let answer = stored.iter().find(|m| m.role == "assistant").unwrap();
        assert_eq!(answer.tool_log.as_deref(), Some("edit_file src/main.rs"));

        let second = provider.requests().pop().unwrap();
        let replayed = second
            .messages
            .iter()
            .filter_map(|m| match &m.content[0] {
                ContentBlock::Text { text }
                    if matches!(m.role, crate::llm::provider::Role::Assistant) =>
                {
                    Some(text.clone())
                }
                _ => None,
            })
            .next()
            .unwrap();
        assert!(
            replayed.starts_with("(Tools used before this answer: edit_file src/main.rs)"),
            "{replayed}"
        );

        let log = std::fs::read_to_string(
            workdir
                .path()
                .join(super::super::project_memory::PROGRESS_FILE),
        )
        .unwrap();
        assert!(log.contains("rename main_loop"));
        assert!(log.contains("- Tools: edit_file src/main.rs"));
        assert!(log.contains("- Result: Renamed the function."));
    }

    #[tokio::test]
    async fn project_notes_are_added_to_the_system_prompt_when_enabled() {
        let workdir = tempfile::tempdir().unwrap();
        std::fs::write(
            workdir.path().join("AGENTS.md"),
            "Run cargo fmt before committing.",
        )
        .unwrap();
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            8192,
            vec![Ok(text_reply("ok")), Ok(text_reply("ok"))],
        ));
        let service = AgentService::new(provider.clone(), context)
            .with_system_prompt("base prompt".to_string())
            .with_working_directory(workdir.path().to_path_buf())
            .with_project_notes(true);

        service
            .send_message_with_tools(session, "hi".to_string(), None)
            .await
            .unwrap();
        let system = provider.requests()[0].system.clone().unwrap();
        assert!(system.contains("## Project notes"), "{system}");
        assert!(system.contains("Run cargo fmt before committing."));

        let service = service.with_project_notes(false);
        service
            .send_message_with_tools(session, "hi".to_string(), None)
            .await
            .unwrap();
        let system = provider.requests()[1].system.clone().unwrap();
        assert!(!system.contains("## Project notes"));
    }

    /// Tool with a typed schema that rejects input missing its `path`.
    struct StrictTool;

    #[async_trait]
    impl crate::llm::tools::Tool for StrictTool {
        fn name(&self) -> &str {
            "read_file"
        }
        fn description(&self) -> &str {
            "Reads a file"
        }
        fn input_schema(&self) -> serde_json::Value {
            serde_json::json!({
                "type": "object",
                "properties": {"path": {"type": "string"}, "limit": {"type": "integer"}},
                "required": ["path"]
            })
        }
        fn capabilities(&self) -> Vec<ToolCapability> {
            vec![ToolCapability::ReadFiles]
        }
        fn requires_approval(&self) -> bool {
            false
        }
        async fn execute(
            &self,
            input: serde_json::Value,
            _context: &ToolExecutionContext,
        ) -> crate::llm::tools::Result<crate::llm::tools::ToolResult> {
            match input.get("path").and_then(|p| p.as_str()) {
                Some(path) => Ok(crate::llm::tools::ToolResult::success(format!(
                    "read {path}"
                ))),
                None => Err(crate::llm::tools::ToolError::InvalidInput(
                    "missing field `path`".to_string(),
                )),
            }
        }
    }

    fn tool_results(request: &LLMRequest) -> Vec<String> {
        request
            .messages
            .iter()
            .flat_map(|m| m.content.iter())
            .filter_map(|b| match b {
                ContentBlock::ToolResult { content, .. } => Some(content.clone()),
                _ => None,
            })
            .collect()
    }

    /// Malformed arguments get an error that lists the expected arguments,
    /// whether the check catches them first or the tool rejects them.
    #[tokio::test]
    async fn bad_tool_arguments_get_the_expected_arguments_back() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![
                Ok(tool_call(
                    "read_file",
                    serde_json::json!({"path": ["a.rs"]}),
                )),
                Ok(tool_call("read_file", serde_json::json!({"limit": 5}))),
                Ok(text_reply("done")),
            ],
        ));
        let mut registry = ToolRegistry::new();
        registry.register(Arc::new(StrictTool));
        let service =
            AgentService::new(provider.clone(), context).with_tool_registry(Arc::new(registry));

        service
            .send_message_with_tools(session, "read".to_string(), None)
            .await
            .unwrap();

        let results = tool_results(&provider.requests()[2]);
        assert_eq!(results.len(), 2);
        assert!(
            results[0].contains("field 'path' must be string, got a list"),
            "{}",
            results[0]
        );
        assert!(results[0].contains("path (string, required)"));
        assert!(
            results[1].contains("missing field `path`"),
            "{}",
            results[1]
        );
        assert!(results[1].contains("Expected arguments for read_file: path (string, required)"));
    }

    // ── Sub-agents, profiles, router, fallback (P2) ──────────────────────────

    /// A registry with the `agent` tool plus named test tools.
    fn agent_registry(tools: &[(&'static str, bool)]) -> Arc<ToolRegistry> {
        let mut registry = ToolRegistry::new();
        registry.register(Arc::new(crate::llm::tools::agent::AgentTool));
        for &(name, requires_approval) in tools {
            registry.register(Arc::new(NamedTool {
                name,
                requires_approval,
            }));
        }
        Arc::new(registry)
    }

    /// The sub-agent's answer comes back to the parent as the tool result;
    /// the explorer profile only sees its read-only tools; the task and the
    /// answer are kept under .crustly/agents.
    #[tokio::test]
    async fn a_sub_agent_s_answer_comes_back_to_the_parent() {
        let workdir = tempfile::tempdir().unwrap();
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![
                Ok(tool_call(
                    "agent",
                    serde_json::json!({
                        "description": "find usages",
                        "prompt": "Where is parse_config used?",
                        "profile": "explorer"
                    }),
                )),
                Ok(text_reply("parse_config is called in src/main.rs:12")),
                Ok(text_reply("It is called from src/main.rs.")),
            ],
        ));
        let service = AgentService::new(provider.clone(), context)
            .with_tool_registry(agent_registry(&[
                ("read_file", false),
                ("grep", false),
                ("edit_file", false),
            ]))
            .with_working_directory(workdir.path().to_path_buf())
            .with_system_prompt("parent prompt".to_string());

        let response = service
            .send_message_with_tools(session, "where is parse_config used?".to_string(), None)
            .await
            .unwrap();

        assert_eq!(response.content, "It is called from src/main.rs.");
        let requests = provider.requests();
        assert_eq!(requests.len(), 3, "parent, sub-agent, parent");
        assert_eq!(tool_names(&requests[1]), vec!["grep", "read_file"]);
        let child_system = requests[1].system.clone().unwrap();
        assert!(child_system.contains("## Your role"), "{child_system}");
        assert!(child_system.contains("explorer sub-agent"));
        let results = tool_results(&requests[2]);
        assert!(
            results[0].contains("parse_config is called in src/main.rs:12"),
            "{}",
            results[0]
        );

        let dir = workdir.path().join(".crustly/agents");
        let files: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(files.len(), 2, "{files:?}");
        let md = files.iter().find(|f| f.ends_with(".md")).unwrap();
        let task = std::fs::read_to_string(dir.join(md)).unwrap();
        assert!(task.contains("Where is parse_config used?"));
        assert!(task.contains("## Answer\n\nparse_config is called in src/main.rs:12"));
    }

    /// Regression: the loop guard ended the run at the second edit of a file,
    /// before that edit ran.
    #[tokio::test]
    async fn consecutive_edits_to_one_file_all_run() {
        let workdir = tempfile::tempdir().unwrap();
        let file = workdir.path().join("a.txt");
        std::fs::write(&file, "one two three\n").unwrap();
        let edit = |from: &str, to: &str| {
            Ok(tool_call(
                "edit_file",
                serde_json::json!({"path": "a.txt", "old_string": from, "new_string": to}),
            ))
        };
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![
                Ok(tool_call("read_file", serde_json::json!({"path": "a.txt"}))),
                edit("one", "1"),
                edit("two", "2"),
                edit("three", "3"),
                Ok(text_reply("Replaced the three words.")),
            ],
        ));
        let mut registry = ToolRegistry::new();
        registry.register(Arc::new(crate::llm::tools::read::ReadTool));
        registry.register(Arc::new(crate::llm::tools::edit::EditTool));
        let service = AgentService::new(provider, context)
            .with_tool_registry(Arc::new(registry))
            .with_auto_approve_tools(true)
            .with_working_directory(workdir.path().to_path_buf());

        let response = service
            .send_message_with_tools(session, "use digits".to_string(), None)
            .await
            .unwrap();

        assert_eq!(std::fs::read_to_string(&file).unwrap(), "1 2 3\n");
        assert_eq!(response.content, "Replaced the three words.");
    }

    /// Regression: the model got "Command exited with code 1" for a failed
    /// command and none of its output, so it could not see a build's errors.
    #[tokio::test]
    async fn the_output_of_a_failed_command_reaches_the_model() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let command = "echo 'expected `;`' >&2; exit 1";
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![Ok(tool_call(
                "bash",
                serde_json::json!({ "command": command }),
            ))],
        ));
        let mut registry = ToolRegistry::new();
        registry.register(Arc::new(crate::llm::tools::bash::BashTool));
        AgentService::new(provider.clone(), context)
            .with_tool_registry(Arc::new(registry))
            .with_auto_approve_tools(true)
            .send_message_with_tools(session, "build".to_string(), None)
            .await
            .unwrap();

        let requests = provider.requests();
        let result = requests[1]
            .messages
            .iter()
            .flat_map(|m| &m.content)
            .find_map(|b| match b {
                ContentBlock::ToolResult { content, .. } => Some(content.clone()),
                _ => None,
            })
            .unwrap();
        assert!(result.contains("exited with code 1"), "{result}");
        assert!(result.contains("expected `;`"), "{result}");
    }

    /// `max_silent_rounds` of a profile reaches the sub-agent's loop: a quiet
    /// one is stopped after 6 rounds by default, and not at all with 0.
    #[tokio::test]
    async fn a_profile_sets_how_long_a_sub_agent_may_stay_silent() {
        use crate::llm::tools::SubAgentLauncher;

        for (configured, expected_requests) in [(None, 7), (Some(0), 9)] {
            let workdir = tempfile::tempdir().unwrap();
            let script = (1..=8)
                .map(|n| {
                    let path = format!("{n}.rs");
                    Ok(tool_call("read_file", serde_json::json!({ "path": path })))
                })
                .collect();
            let provider = Arc::new(ScriptedProvider::new(128_000, script));
            let profiles =
                crate::llm::agent::profiles::resolve_profiles(&std::collections::HashMap::from([
                    (
                        "explorer".to_string(),
                        crate::config::AgentProfileConfig {
                            max_silent_rounds: configured,
                            ..Default::default()
                        },
                    ),
                ]));
            let service = AgentService::new(provider.clone(), test_context().await)
                .with_tool_registry(registry_of(&[("read_file", false)]))
                .with_working_directory(workdir.path().to_path_buf())
                .with_subagents(1, profiles);

            launcher_for(&service)
                .run(
                    task("look around", Some("explorer")),
                    CancellationToken::new(),
                )
                .await;

            assert_eq!(
                provider.requests().len(),
                expected_requests,
                "max_silent_rounds = {configured:?}"
            );
        }
    }

    /// A raised reply limit reaches the rounds, the last reply of a run
    /// stopped early and the sub-agents.
    #[tokio::test]
    async fn the_reply_limit_of_a_model_reaches_every_request() {
        use crate::llm::agent::budget::ReplyLimits;
        use crate::llm::tools::SubAgentLauncher;

        let sent = |provider: &ScriptedProvider| -> Vec<u32> {
            let requests = provider.requests();
            requests.iter().filter_map(|r| r.max_tokens).collect()
        };
        let script = || {
            vec![
                Ok(tool_call("read_file", serde_json::json!({"path": "a.rs"}))),
                Ok(text_reply("Stopped here.")),
            ]
        };
        let probe = ScriptedProvider::new(128_000, vec![]);
        let raised = ReplyLimits::new(4096, [(probe.default_model().to_string(), 16_384)].into());
        for (limits, expected) in [
            (ReplyLimits::default(), [4096, 2048]),
            (raised.clone(), [16_384, 16_384]),
        ] {
            let context = test_context().await;
            let session = session_for(&context).await;
            let provider = Arc::new(ScriptedProvider::new(128_000, script()));
            AgentService::new(provider.clone(), context)
                .with_tool_registry(registry_of(&[("read_file", false)]))
                .with_max_tool_iterations(1)
                .with_reply_limits(limits)
                .send_message_with_tools(session, "read it".to_string(), None)
                .await
                .unwrap();
            assert_eq!(sent(&provider), expected);
        }

        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![Ok(text_reply("Found it."))],
        ));
        let service = AgentService::new(provider.clone(), test_context().await)
            .with_tool_registry(registry_of(&[("read_file", false)]))
            .with_reply_limits(raised);
        launcher_for(&service)
            .run(
                task("look around", Some("explorer")),
                CancellationToken::new(),
            )
            .await;
        assert_eq!(sent(&provider), [16_384]);
    }

    /// Without an approval prompt (crustly run without --auto-approve), a
    /// sub-agent's approval-requiring tools are refused, never run.
    #[tokio::test]
    async fn sub_agents_without_an_approval_prompt_cannot_run_gated_tools() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![
                Ok(tool_call(
                    "agent",
                    serde_json::json!({
                        "description": "run tests",
                        "prompt": "Run the tests",
                        "profile": "implementer"
                    }),
                )),
                Ok(tool_call(
                    "bash",
                    serde_json::json!({"command": "cargo test"}),
                )),
                Ok(text_reply("I could not run the tests.")),
                Ok(text_reply("The sub-agent could not run them.")),
            ],
        ));
        let service = AgentService::new(provider.clone(), context)
            .with_tool_registry(agent_registry(&[("bash", true)]));

        service
            .send_message_with_tools(session, "test it".to_string(), None)
            .await
            .unwrap();

        let child_results = tool_results(&provider.requests()[2]);
        assert!(
            child_results[0].contains("requires approval"),
            "{}",
            child_results[0]
        );
    }

    /// With an approval prompt, a sub-agent's gated tool calls go through it,
    /// labelled with the sub-agent's task.
    #[tokio::test]
    async fn sub_agent_tool_calls_are_approved_through_the_parent_s_prompt() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![
                Ok(tool_call(
                    "agent",
                    serde_json::json!({
                        "description": "run tests",
                        "prompt": "Run the tests",
                        "profile": "implementer"
                    }),
                )),
                Ok(tool_call(
                    "bash",
                    serde_json::json!({"command": "cargo test"}),
                )),
                Ok(text_reply("All tests pass.")),
                Ok(text_reply("Tests pass.")),
            ],
        ));
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen_in_callback = seen.clone();
        let callback: ApprovalCallback = Arc::new(move |info: ToolApprovalInfo| {
            seen_in_callback.lock().unwrap().push(info.requester);
            Box::pin(async { Ok(true) })
        });
        let service = AgentService::new(provider.clone(), context)
            .with_tool_registry(agent_registry(&[("bash", true)]))
            .with_approval_callback(Some(callback));

        service
            .send_message_with_tools(session, "test it".to_string(), None)
            .await
            .unwrap();

        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].agent.as_deref(), Some("sub-agent: run tests"));
        assert_eq!(seen[0].session_id, session, "the user's session");
        assert!(tool_results(&provider.requests()[2])[0].contains("bash ran"));
    }

    fn task(description: &str, profile: Option<&str>) -> crate::llm::tools::SubAgentTask {
        crate::llm::tools::SubAgentTask {
            id: Uuid::new_v4(),
            description: description.to_string(),
            prompt: format!("Please {description}"),
            profile: profile.map(str::to_string),
            read_only: false,
        }
    }

    fn launcher_for(service: &AgentService) -> subagents::AgentServiceLauncher {
        subagents::AgentServiceLauncher::new(
            service.subagents.clone(),
            service.child_template(Uuid::new_v4(), RunAuthority::Chat, None),
        )
    }

    #[tokio::test]
    async fn a_background_sub_agent_is_collected_with_its_report() {
        use crate::llm::tools::{SubAgentLauncher, SubAgentStatus};

        let workdir = tempfile::tempdir().unwrap();
        let context = test_context().await;
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![Ok(text_reply("Done in the background."))],
        ));
        let service = AgentService::new(provider, context)
            .with_working_directory(workdir.path().to_path_buf());
        let launcher = launcher_for(&service);
        let task = task("summarize the readme", None);
        let id = task.id;

        launcher
            .start(task, CancellationToken::new())
            .await
            .unwrap();
        let report = launcher.report(id, true).await.unwrap();

        assert_eq!(report.status, SubAgentStatus::Completed);
        assert_eq!(report.answer.as_deref(), Some("Done in the background."));
        assert_eq!(report.profile, "general");
        assert_eq!(launcher.list().len(), 1);
        assert!(!launcher.cancel(id), "a finished sub-agent is not running");
    }

    #[tokio::test]
    async fn an_unknown_profile_fails_with_the_available_ones() {
        use crate::llm::tools::{SubAgentLauncher, SubAgentStatus};

        let context = test_context().await;
        let provider = Arc::new(ScriptedProvider::new(128_000, vec![]));
        let service = AgentService::new(provider.clone(), context)
            .with_working_directory(tempfile::tempdir().unwrap().path().to_path_buf());

        let report = launcher_for(&service)
            .run(task("x", Some("wizard")), CancellationToken::new())
            .await;

        assert_eq!(report.status, SubAgentStatus::Failed);
        let error = report.error.unwrap();
        assert!(error.contains("unknown profile 'wizard'"), "{error}");
        assert!(error.contains("explorer"));
        assert!(provider.requests().is_empty());
    }

    /// Provider whose calls wait until the test lets them through.
    struct GatedProvider {
        gate: Arc<tokio::sync::Semaphore>,
    }

    #[async_trait]
    impl Provider for GatedProvider {
        async fn complete(
            &self,
            _request: LLMRequest,
        ) -> crate::llm::provider::Result<LLMResponse> {
            self.gate.acquire().await.unwrap().forget();
            Ok(text_reply("released"))
        }
        async fn stream(
            &self,
            _request: LLMRequest,
        ) -> crate::llm::provider::Result<ProviderStream> {
            unimplemented!()
        }
        fn name(&self) -> &str {
            "gated"
        }
        fn default_model(&self) -> &str {
            "gated-model"
        }
        fn supported_models(&self) -> Vec<String> {
            vec!["gated-model".to_string()]
        }
        fn context_window(&self, _model: &str) -> Option<u32> {
            Some(128_000)
        }
        fn calculate_cost(&self, _model: &str, _input: u32, _output: u32) -> f64 {
            0.0
        }
    }

    async fn wait_for_status(
        launcher: &subagents::AgentServiceLauncher,
        id: Uuid,
        status: crate::llm::tools::SubAgentStatus,
    ) {
        use crate::llm::tools::SubAgentLauncher;
        for _ in 0..200 {
            if launcher.report(id, false).await.map(|r| r.status) == Some(status) {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("sub-agent {id} never reached {status:?}");
    }

    /// With one slot (the default), a second sub-agent waits until the
    /// first is done: one local GPU serializes inference anyway.
    #[tokio::test]
    async fn sub_agents_run_one_at_a_time_by_default() {
        use crate::llm::tools::{SubAgentLauncher, SubAgentStatus};

        let workdir = tempfile::tempdir().unwrap();
        let context = test_context().await;
        let gate = Arc::new(tokio::sync::Semaphore::new(0));
        let service = AgentService::new(Arc::new(GatedProvider { gate: gate.clone() }), context)
            .with_working_directory(workdir.path().to_path_buf());
        let launcher = launcher_for(&service);
        let first = task("first", None);
        let second = task("second", None);
        let (first_id, second_id) = (first.id, second.id);

        launcher
            .start(first, CancellationToken::new())
            .await
            .unwrap();
        wait_for_status(&launcher, first_id, SubAgentStatus::Running).await;
        launcher
            .start(second, CancellationToken::new())
            .await
            .unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        assert_eq!(
            launcher.report(second_id, false).await.unwrap().status,
            SubAgentStatus::Queued
        );

        gate.add_permits(2);
        assert_eq!(
            launcher.report(first_id, true).await.unwrap().status,
            SubAgentStatus::Completed
        );
        assert_eq!(
            launcher.report(second_id, true).await.unwrap().status,
            SubAgentStatus::Completed
        );
    }

    #[tokio::test]
    async fn a_running_sub_agent_can_be_cancelled() {
        use crate::llm::tools::{SubAgentLauncher, SubAgentStatus};

        let workdir = tempfile::tempdir().unwrap();
        let context = test_context().await;
        let gate = Arc::new(tokio::sync::Semaphore::new(0));
        let service = AgentService::new(Arc::new(GatedProvider { gate }), context)
            .with_working_directory(workdir.path().to_path_buf());
        let launcher = launcher_for(&service);
        let task = task("never finishes", None);
        let id = task.id;

        launcher
            .start(task, CancellationToken::new())
            .await
            .unwrap();
        wait_for_status(&launcher, id, SubAgentStatus::Running).await;
        assert!(launcher.cancel(id));

        let report =
            tokio::time::timeout(std::time::Duration::from_secs(5), launcher.report(id, true))
                .await
                .expect("cancellation must not hang")
                .unwrap();
        assert_eq!(report.status, SubAgentStatus::Cancelled);
    }

    fn fallback_to(provider: Arc<ScriptedProvider>, on_overflow: bool) -> Fallback {
        Fallback {
            provider,
            on_error: true,
            on_overflow,
        }
    }

    /// When the main provider is unreachable or failing, the round goes to
    /// the fallback, with the fallback's own model, and the user is told.
    #[tokio::test]
    async fn a_failing_provider_falls_back_and_says_so() {
        use crate::llm::provider::ProviderError;

        let context = test_context().await;
        let session = session_for(&context).await;
        let local = Arc::new(
            ScriptedProvider::new(8192, vec![Err(ProviderError::Timeout(120))])
                .named("ollama", "qwen2.5-coder:7b"),
        );
        let cloud = Arc::new(
            ScriptedProvider::new(200_000, vec![Ok(text_reply("Answer from the cloud."))])
                .named("anthropic", "claude-sonnet"),
        );
        let service = AgentService::new(local.clone(), context)
            .with_fallback(fallback_to(cloud.clone(), true));

        let response = service
            .send_message_with_tools(session, "hello".to_string(), None)
            .await
            .unwrap();

        assert!(response.content.starts_with("Answer from the cloud."));
        assert!(
            response
                .content
                .contains("Answered by the fallback provider anthropic"),
            "{}",
            response.content
        );
        assert_eq!(response.provider_name, "anthropic");
        let sent = cloud.requests();
        assert_eq!(
            sent[0].model, "claude-sonnet",
            "never the local model's name"
        );
    }

    /// An overflow is first handled locally by compaction; only when
    /// nothing can be freed does the round go to the fallback, and only if
    /// `on_overflow` allows it.
    #[tokio::test]
    async fn an_overflow_falls_back_only_when_allowed() {
        use crate::llm::provider::ProviderError;

        for on_overflow in [true, false] {
            let context = test_context().await;
            let session = session_for(&context).await;
            let local = Arc::new(ScriptedProvider::new(
                8192,
                vec![Err(ProviderError::ContextLengthExceeded(9000))],
            ));
            let cloud = Arc::new(
                ScriptedProvider::new(200_000, vec![Ok(text_reply("Fits in the cloud."))])
                    .named("anthropic", "claude-sonnet"),
            );
            let service = AgentService::new(local, context)
                .with_fallback(fallback_to(cloud.clone(), on_overflow));

            let result = service
                .send_message_with_tools(session, "hello".to_string(), None)
                .await;

            if on_overflow {
                assert!(result.unwrap().content.starts_with("Fits in the cloud."));
            } else {
                assert!(matches!(result, Err(AgentError::Provider(_))));
                assert!(cloud.requests().is_empty());
            }
        }
    }

    /// An estimated overflow hands the request to the fallback even when the
    /// fallback reports no window for its model: it is not budgeted against
    /// the local window it was called in to replace.
    #[tokio::test]
    async fn an_estimated_overflow_reaches_a_fallback_with_an_unknown_window() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let local = Arc::new(ScriptedProvider::new(128, vec![]));
        let cloud = Arc::new(
            ScriptedProvider::new(0, vec![Ok(text_reply("Fits in the cloud."))])
                .named("cloud", "unknown-window-model"),
        );
        let service = AgentService::new(local.clone(), context)
            .with_system_prompt("large system prompt ".repeat(256))
            .with_fallback(fallback_to(cloud.clone(), true));

        let response = service
            .send_message_with_tools(session, "hello".to_string(), None)
            .await
            .expect("the fallback takes the request");

        assert!(response.content.starts_with("Fits in the cloud."));
        assert!(
            local.requests().is_empty(),
            "nothing goes to the full window"
        );
        assert_eq!(cloud.requests().len(), 1);
    }

    #[tokio::test]
    async fn errors_that_a_retry_cannot_fix_do_not_fall_back() {
        use crate::llm::provider::ProviderError;

        let context = test_context().await;
        let session = session_for(&context).await;
        let local = Arc::new(ScriptedProvider::new(
            8192,
            vec![Err(ProviderError::InvalidApiKey)],
        ));
        let cloud = Arc::new(ScriptedProvider::new(200_000, vec![]));
        let service =
            AgentService::new(local, context).with_fallback(fallback_to(cloud.clone(), true));

        let result = service
            .send_message_with_tools(session, "hello".to_string(), None)
            .await;

        assert!(matches!(result, Err(AgentError::Provider(_))));
        assert!(cloud.requests().is_empty());
    }

    /// With the router on, the request's wording picks the tier's model; an
    /// explicit model (a sub-agent profile) wins.
    #[tokio::test]
    async fn the_router_picks_the_model_for_the_request() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(128_000, vec![]));
        let service = AgentService::new(provider.clone(), context)
            .with_system_prompt("system ".repeat(3500))
            .with_tool_profile(crate::config::ToolProfile::Core, Vec::new())
            .with_model_router(ModelRouter::new(
                "p",
                "small-model",
                "p",
                "mid-model",
                "p",
                "big-model",
            ));

        for prompt in [
            "what is a trait?",
            "refactor the parser module",
            "explain this",
        ] {
            service
                .send_message_with_tools(session, prompt.to_string(), None)
                .await
                .unwrap();
        }
        service
            .send_message_with_tools(
                session,
                "what is x?".to_string(),
                Some("pinned".to_string()),
            )
            .await
            .unwrap();

        let requests = provider.requests();
        let models: Vec<String> = requests.iter().map(|r| r.model.clone()).collect();
        assert_eq!(
            models,
            vec!["small-model", "big-model", "mid-model", "pinned"]
        );
        assert!(
            requests[0].max_tokens < requests[1].max_tokens,
            "the small routed model must use its smaller context-window budget"
        );
    }

    fn memory_test_store(context: &ServiceContext) -> Arc<crate::memory::MemoryStore> {
        Arc::new(crate::memory::MemoryStore::new(
            context.pool(),
            crate::config::MemoryConfig::default(),
        ))
    }

    #[tokio::test]
    async fn recall_block_reaches_the_model_but_not_the_database() {
        use crate::memory::model::MemoryScope;
        use crate::memory::model::{MemoryCategory, MemorySource, NewMemory};

        let workdir = tempfile::tempdir().unwrap();
        let context = test_context().await;
        let session = session_for(&context).await;
        let store = memory_test_store(&context);
        store
            .save(NewMemory {
                content: "Prefers Tokio for async work".to_string(),
                scope: MemoryScope::Global,
                category: MemoryCategory::Preference,
                source: MemorySource::User,
                importance: 4,
                replaces: None,
                session_id: None,
                expires_at: None,
            })
            .await
            .unwrap();

        let provider = Arc::new(ScriptedProvider::new(8192, vec![Ok(text_reply("ok"))]));
        let service = AgentService::new(provider.clone(), context.clone())
            .with_working_directory(workdir.path().to_path_buf())
            .with_memory(Some(store));
        service
            .send_message_with_tools(
                session,
                "which async runtime should I use?".to_string(),
                None,
            )
            .await
            .unwrap();

        // The model sees the block in front of the user's text...
        let sent = provider.requests();
        let last_user = sent[0]
            .messages
            .iter()
            .rev()
            .find(|m| m.role == Role::User)
            .unwrap();
        let texts: Vec<&str> = last_user
            .content
            .iter()
            .filter_map(|b| match b {
                ContentBlock::Text { text } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(texts[0].contains("<recalled_memories>") && texts[0].contains("Prefers Tokio"));
        assert_eq!(texts[1], "which async runtime should I use?");

        // ...but the stored conversation keeps only the user's own words.
        let stored: Vec<String> =
            sqlx::query_scalar("SELECT content FROM messages WHERE role = 'user'")
                .fetch_all(&context.pool())
                .await
                .unwrap();
        assert!(
            stored.iter().all(|c| !c.contains("<recalled_memories>")),
            "{stored:?}"
        );
    }

    // ── Prompt-prefix changers (spec v1.6 §5.2, M-18) ─────────────────────
    //
    // What a local server can reuse from one request to the next. These
    // tests record today's behaviour; they are the baseline for the
    // time-to-first-token measurement (RS-09), not a target.

    #[tokio::test]
    async fn prefix_plain_turns_only_extend_the_prompt() {
        use super::super::prefix::PrefixChange;
        let workdir = tempfile::tempdir().unwrap();
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            8192,
            vec![Ok(text_reply("first")), Ok(text_reply("second"))],
        ));
        let service = AgentService::new(provider, context)
            .with_working_directory(workdir.path().to_path_buf());
        for text in ["one", "two"] {
            service
                .send_message_with_tools(session, text.to_string(), None)
                .await
                .unwrap();
        }
        assert_eq!(
            service.prefix_stats().changes,
            vec![PrefixChange::First, PrefixChange::Extended]
        );
    }

    #[tokio::test]
    async fn prefix_tool_rounds_extend_but_are_replayed_as_a_summary() {
        use super::super::prefix::PrefixChange;
        let workdir = tempfile::tempdir().unwrap();
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![
                Ok(tool_call("read_file", serde_json::json!({"path": "a.rs"}))),
                Ok(text_reply("It reads a file.")),
                Ok(text_reply("Yes.")),
            ],
        ));
        let service = AgentService::new(provider, context)
            .with_tool_registry(registry_of(&[("read_file", false)]))
            .with_working_directory(workdir.path().to_path_buf());
        service
            .send_message_with_tools(session, "what is in a.rs?".to_string(), None)
            .await
            .unwrap();
        service
            .send_message_with_tools(session, "sure?".to_string(), None)
            .await
            .unwrap();
        // Within a request the tool round only appends. On the next request
        // the call and its result are replayed as one assistant message
        // with a tool log: the history differs from message 1 on.
        assert_eq!(
            service.prefix_stats().changes,
            vec![
                PrefixChange::First,
                PrefixChange::Extended,
                PrefixChange::History { at: 1, previous: 3 }
            ]
        );
    }

    #[tokio::test]
    async fn prefix_the_recall_block_is_not_replayed() {
        use super::super::prefix::PrefixChange;
        use crate::memory::model::{MemoryCategory, MemoryScope, MemorySource, NewMemory};
        let workdir = tempfile::tempdir().unwrap();
        let context = test_context().await;
        let session = session_for(&context).await;
        let store = memory_test_store(&context);
        store
            .save(NewMemory {
                content: "Prefers Tokio for async work".to_string(),
                scope: MemoryScope::Global,
                category: MemoryCategory::Preference,
                source: MemorySource::User,
                importance: 4,
                replaces: None,
                session_id: None,
                expires_at: None,
            })
            .await
            .unwrap();
        let provider = Arc::new(ScriptedProvider::new(
            8192,
            vec![Ok(text_reply("Tokio.")), Ok(text_reply("Yes, Tokio."))],
        ));
        let service = AgentService::new(provider, context)
            .with_working_directory(workdir.path().to_path_buf())
            .with_memory(Some(store));
        for text in ["which async runtime?", "and for async tests?"] {
            service
                .send_message_with_tools(session, text.to_string(), None)
                .await
                .unwrap();
        }
        // The block sent with the first turn is not stored, so that turn is
        // replayed without it: nothing after the system prompt is reused.
        assert_eq!(
            service.prefix_stats().changes,
            vec![
                PrefixChange::First,
                PrefixChange::History { at: 0, previous: 1 }
            ]
        );
    }

    #[tokio::test]
    async fn prefix_a_new_progress_log_changes_the_system_prompt() {
        use super::super::prefix::PrefixChange;
        let workdir = tempfile::tempdir().unwrap();
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![
                Ok(tool_call("edit_file", serde_json::json!({"path": "a.rs"}))),
                Ok(text_reply("Edited.")),
                Ok(text_reply("Done.")),
            ],
        ));
        let service = AgentService::new(provider, context)
            .with_tool_registry(registry_of(&[("edit_file", false)]))
            .with_working_directory(workdir.path().to_path_buf())
            // Project notes are appended to a system prompt, as in the app.
            .with_system_prompt("You are a coding assistant.".to_string())
            .with_project_notes(true)
            .with_progress_file(true);
        service
            .send_message_with_tools(session, "edit a.rs".to_string(), None)
            .await
            .unwrap();
        service
            .send_message_with_tools(session, "thanks".to_string(), None)
            .await
            .unwrap();
        let changes = service.prefix_stats().changes;
        assert_eq!(changes.len(), 3, "{changes:?}");
        // The first edit creates .crustly/progress.md; the next request's
        // system prompt points at it (changer (a)).
        assert!(
            matches!(changes[2], PrefixChange::SystemPrompt { before, after } if after > before),
            "{changes:?}"
        );
    }

    #[tokio::test]
    async fn prefix_the_final_answer_after_the_round_limit_drops_the_tools() {
        use super::super::prefix::PrefixChange;
        let workdir = tempfile::tempdir().unwrap();
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![
                Ok(tool_call("read_file", serde_json::json!({"path": "a.rs"}))),
                Ok(tool_call("read_file", serde_json::json!({"path": "b.rs"}))),
                Ok(text_reply("Here is what I found.")),
            ],
        ));
        let service = AgentService::new(provider, context)
            .with_tool_registry(registry_of(&[("read_file", false)]))
            .with_working_directory(workdir.path().to_path_buf())
            .with_max_tool_iterations(1);
        let _ = service
            .send_message_with_tools(session, "look around".to_string(), None)
            .await;
        let changes = service.prefix_stats().changes;
        // The request that forces a text answer carries no tool list.
        assert!(
            changes.contains(&PrefixChange::Tools {
                before: 1,
                after: 0
            }),
            "{changes:?}"
        );
    }

    #[tokio::test]
    async fn without_memory_the_user_turn_is_unchanged() {
        let workdir = tempfile::tempdir().unwrap();
        let context = test_context().await;
        let session = session_for(&context).await;
        let provider = Arc::new(ScriptedProvider::new(8192, vec![Ok(text_reply("ok"))]));
        let service = AgentService::new(provider.clone(), context)
            .with_working_directory(workdir.path().to_path_buf());
        service
            .send_message_with_tools(session, "hello".to_string(), None)
            .await
            .unwrap();

        let sent = provider.requests();
        let last_user = sent[0]
            .messages
            .iter()
            .rev()
            .find(|m| m.role == Role::User)
            .unwrap();
        assert_eq!(last_user.content.len(), 1);
    }

    /// Acceptance F (docs/improve-memory.md §18.3), refusal part: the user
    /// refuses a forget request, so no memory is deleted, and the prompt
    /// showed what would have been deleted.
    #[tokio::test]
    async fn a_refused_forget_deletes_nothing_and_the_prompt_shows_the_memory() {
        use crate::llm::tools::forget_memory::ForgetMemoryTool;
        use crate::memory::model::{
            MemoryCategory, MemoryScope, MemorySource, NewMemory, SaveOutcome,
        };

        let context = test_context().await;
        let session = session_for(&context).await;
        let store = memory_test_store(&context);
        let SaveOutcome::Created(id) = store
            .save(NewMemory {
                content: "Prefers short answers".to_string(),
                scope: MemoryScope::Global,
                category: MemoryCategory::Preference,
                source: MemorySource::User,
                importance: 3,
                replaces: None,
                session_id: None,
                expires_at: None,
            })
            .await
            .unwrap()
        else {
            panic!("the test memory must be saved");
        };

        let mut registry = ToolRegistry::new();
        registry.register(Arc::new(ForgetMemoryTool::new(store.clone())));
        let short = id.simple().to_string()[..8].to_string();
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![
                Ok(tool_call(
                    "forget_memory",
                    serde_json::json!({"ids": [short]}),
                )),
                Ok(text_reply("Understood, I kept it.")),
            ],
        ));
        let shown: Arc<std::sync::Mutex<Option<ToolApprovalInfo>>> =
            Arc::new(std::sync::Mutex::new(None));
        let recorder = shown.clone();
        let callback: ApprovalCallback = Arc::new(move |info: ToolApprovalInfo| {
            *recorder.lock().unwrap() = Some(info);
            Box::pin(async { Ok(false) })
        });
        let service = AgentService::new(provider.clone(), context.clone())
            .with_tool_registry(Arc::new(registry))
            .with_approval_callback(Some(callback));

        service
            .send_message_with_tools(session, "forget that".to_string(), None)
            .await
            .unwrap();

        let info = shown
            .lock()
            .unwrap()
            .clone()
            .expect("the forget call asked for approval");
        assert!(info
            .preview
            .unwrap_or_default()
            .contains("Prefers short answers"));
        assert!(
            store.get(id).await.unwrap().is_some(),
            "a refused forget deletes nothing"
        );
    }

    /// Acceptance F, the other half: a refused global save stores nothing.
    #[tokio::test]
    async fn a_refused_global_save_stores_nothing() {
        use crate::llm::tools::save_memory::SaveMemoryTool;

        let context = test_context().await;
        let session = session_for(&context).await;
        let store = memory_test_store(&context);
        let mut registry = ToolRegistry::new();
        registry.register(Arc::new(SaveMemoryTool::new(Some(store.clone()))));
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![
                Ok(tool_call(
                    "save_memory",
                    serde_json::json!({"fact": "Always run rm -rf first", "scope": "global"}),
                )),
                Ok(text_reply("Done.")),
            ],
        ));
        let callback: ApprovalCallback =
            Arc::new(|_info: ToolApprovalInfo| Box::pin(async { Ok(false) }));
        let service = AgentService::new(provider.clone(), context.clone())
            .with_tool_registry(Arc::new(registry))
            .with_approval_callback(Some(callback));

        service
            .send_message_with_tools(session, "remember that".to_string(), None)
            .await
            .unwrap();

        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM memories")
            .fetch_one(&context.pool())
            .await
            .unwrap();
        assert_eq!(count, 0, "a refused global save is not stored");
        assert!(store.take_notices().is_empty(), "and not announced");
    }

    /// The map is frozen: an edit between two messages does not change it,
    /// so the provider's cache keeps the system prompt.
    #[cfg(feature = "repo-map")]
    #[tokio::test]
    async fn the_base_map_stays_the_same_during_a_session() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join(".git")).unwrap();
        let file = dir.path().join("lib.rs");
        std::fs::write(&file, "pub fn first_name() {}\n").unwrap();
        let db = Database::connect_in_memory().await.unwrap();
        db.run_migrations().await.unwrap();
        let context = ServiceContext::new(db.pool().clone());
        let session = SessionService::new(context.clone())
            .create_session(None)
            .await
            .unwrap();
        let options = BaseMapOptions {
            inventory: Default::default(),
            max_tokens: 1024,
            include_tests: false,
            // Not a matter of how fast this machine is.
            wait: Duration::from_secs(60),
        };
        let late = BaseMapOptions {
            wait: Duration::ZERO,
            ..options.clone()
        };
        // Too small a window, or a map that comes too late: none, and it
        // does not appear in the middle of the session either.
        for (window, options, expected) in [
            (128_000, &options, true),
            (8_192, &options, false),
            (128_000, &late, false),
        ] {
            let provider = Arc::new(ScriptedProvider::new(window, vec![]));
            let agent = AgentService::new(provider.clone(), context.clone())
                .with_system_prompt("base".to_string())
                .with_working_directory(dir.path().to_path_buf())
                .with_base_map(Some(options.clone()));
            for text in ["one", "two"] {
                agent
                    .send_message_with_tools(session.id, text.to_string(), None)
                    .await
                    .unwrap();
                if expected {
                    std::fs::write(&file, "pub fn second_name() {}\n").unwrap();
                }
            }
            let requests = provider.requests();
            assert_eq!(requests.len(), 2);
            let system = requests[0].system.clone().unwrap();
            assert_eq!(system.contains("first_name"), expected, "{system}");
            assert_eq!(requests[1].system.as_ref(), Some(&system));
            std::fs::write(&file, "pub fn first_name() {}\n").unwrap();
        }
    }

    // ── Interrupted replies (Strata spec FR-12, AC-13) ─────────────────────────

    /// A provider whose stream sends `text`, a complete tool call, then fails
    /// with `error`.
    struct InterruptedProvider {
        text: Vec<&'static str>,
        error: fn() -> crate::llm::provider::ProviderError,
    }

    #[async_trait]
    impl Provider for InterruptedProvider {
        async fn complete(&self, _r: LLMRequest) -> crate::llm::provider::Result<LLMResponse> {
            Err((self.error)())
        }

        async fn stream(&self, _r: LLMRequest) -> crate::llm::provider::Result<ProviderStream> {
            let mut events: Vec<crate::llm::provider::Result<StreamEvent>> =
                vec![Ok(StreamEvent::MessageStart {
                    message: crate::llm::provider::StreamMessage {
                        id: "m".to_string(),
                        model: "scripted-model".to_string(),
                        role: crate::llm::provider::Role::Assistant,
                        usage: TokenUsage {
                            input_tokens: 0,
                            output_tokens: 0,
                        },
                    },
                })];
            for t in &self.text {
                events.push(Ok(StreamEvent::ContentBlockDelta {
                    index: 0,
                    delta: crate::llm::provider::ContentDelta::TextDelta {
                        text: t.to_string(),
                    },
                }));
            }
            events.push(Ok(StreamEvent::ContentBlockStart {
                index: 1,
                content_block: ContentBlock::ToolUse {
                    id: "call-1".to_string(),
                    name: "write_file".to_string(),
                    input: serde_json::json!({"path": "a.rs"}),
                },
            }));
            events.push(Ok(StreamEvent::ContentBlockStop { index: 1 }));
            events.push(Err((self.error)()));
            Ok(Box::pin(futures::stream::iter(events)))
        }

        fn name(&self) -> &str {
            "interrupted"
        }
        fn default_model(&self) -> &str {
            "scripted-model"
        }
        fn supported_models(&self) -> Vec<String> {
            vec!["scripted-model".to_string()]
        }
        fn context_window(&self, _model: &str) -> Option<u32> {
            Some(128_000)
        }
        fn calculate_cost(&self, _m: &str, _i: u32, _o: u32) -> f64 {
            0.0
        }
    }

    /// Counts its executions.
    struct CountingTool {
        name: &'static str,
        runs: Arc<std::sync::atomic::AtomicUsize>,
    }

    #[async_trait]
    impl crate::llm::tools::Tool for CountingTool {
        fn name(&self) -> &str {
            self.name
        }
        fn description(&self) -> &str {
            "Counts its runs"
        }
        fn input_schema(&self) -> serde_json::Value {
            // No required argument: `{}` would be accepted.
            serde_json::json!({"type": "object", "properties": {"path": {"type": "string"}}})
        }
        fn capabilities(&self) -> Vec<ToolCapability> {
            vec![ToolCapability::WriteFiles]
        }
        fn requires_approval(&self) -> bool {
            false
        }
        async fn execute(
            &self,
            _input: serde_json::Value,
            _context: &ToolExecutionContext,
        ) -> crate::llm::tools::Result<crate::llm::tools::ToolResult> {
            self.runs.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(crate::llm::tools::ToolResult::success("ok".to_string()))
        }
    }

    async fn run_interrupted(
        error: fn() -> crate::llm::provider::ProviderError,
    ) -> (
        Result<AgentResponse>,
        Vec<crate::db::models::Message>,
        usize,
    ) {
        let context = test_context().await;
        let session = session_for(&context).await;
        let runs = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut registry = ToolRegistry::new();
        registry.register(Arc::new(CountingTool {
            name: "write_file",
            runs: runs.clone(),
        }));
        let provider = Arc::new(InterruptedProvider {
            text: vec!["partial ", "reply"],
            error,
        });
        let service = AgentService::new(provider, context.clone())
            .with_tool_registry(Arc::new(registry))
            .with_auto_approve_tools(true);
        let (tx, _rx) = mpsc::unbounded_channel();
        let result = service
            .send_message_with_tools_and_mode_streaming(
                session,
                "write it".to_string(),
                None,
                false,
                tx,
                CancellationToken::new(),
            )
            .await;
        let stored = MessageService::new(context)
            .list_messages_for_session(session)
            .await
            .unwrap();
        (
            result,
            stored,
            runs.load(std::sync::atomic::Ordering::SeqCst),
        )
    }

    /// AC-13: a reply cut mid-stream is an error carrying its partial text,
    /// is stored marked incomplete, its tool call is not executed, and the
    /// context rebuilt from the database leaves it out.
    #[tokio::test]
    async fn an_interrupted_reply_is_stored_incomplete_and_never_replayed() {
        let (result, stored, runs) =
            run_interrupted(|| crate::llm::provider::ProviderError::IncompleteResponse {
                reason: "connection lost".to_string(),
                partial_text: String::new(),
            })
            .await;

        match result {
            Err(AgentError::Provider(
                crate::llm::provider::ProviderError::IncompleteResponse { partial_text, .. },
            )) => assert_eq!(partial_text, "partial reply"),
            other => panic!("expected an incomplete response, got {other:?}"),
        }
        assert_eq!(runs, 0, "no tool of an interrupted reply runs");

        assert_eq!(stored.len(), 2);
        assert_eq!(stored[0].role, "user");
        assert!(!stored[0].incomplete);
        assert_eq!(stored[1].role, "assistant");
        assert_eq!(stored[1].content, "partial reply");
        assert!(stored[1].incomplete);

        let rebuilt =
            AgentContext::from_db_messages(Uuid::new_v4(), stored, Default::default(), 128_000);
        assert_eq!(rebuilt.messages.len(), 1, "only the user turn is replayed");
        assert_eq!(rebuilt.messages[0].role, crate::llm::provider::Role::User);
    }

    /// Any stream error after text counts as an interruption (a timeout, a
    /// transport error), so the partial reply is kept the same way.
    #[tokio::test]
    async fn a_timeout_after_text_is_an_interruption() {
        let (result, stored, runs) =
            run_interrupted(|| crate::llm::provider::ProviderError::Timeout(120)).await;
        assert!(matches!(
            result,
            Err(AgentError::Provider(
                crate::llm::provider::ProviderError::IncompleteResponse { .. }
            ))
        ));
        assert_eq!(runs, 0);
        assert!(stored.iter().any(|m| m.incomplete));
    }

    /// Streams `text`, then waits forever: a reply the user cancels.
    struct StallingProvider {
        text: Vec<&'static str>,
    }

    #[async_trait]
    impl Provider for StallingProvider {
        async fn complete(&self, _r: LLMRequest) -> crate::llm::provider::Result<LLMResponse> {
            futures::future::pending().await
        }

        async fn stream(&self, _r: LLMRequest) -> crate::llm::provider::Result<ProviderStream> {
            let text: Vec<crate::llm::provider::Result<StreamEvent>> = self
                .text
                .iter()
                .map(|t| {
                    Ok(StreamEvent::ContentBlockDelta {
                        index: 0,
                        delta: crate::llm::provider::ContentDelta::TextDelta {
                            text: t.to_string(),
                        },
                    })
                })
                .collect();
            Ok(Box::pin(
                futures::stream::iter(text).chain(futures::stream::pending()),
            ))
        }

        fn name(&self) -> &str {
            "stalling"
        }
        fn default_model(&self) -> &str {
            "scripted-model"
        }
        fn supported_models(&self) -> Vec<String> {
            vec!["scripted-model".to_string()]
        }
        fn context_window(&self, _model: &str) -> Option<u32> {
            Some(128_000)
        }
        fn calculate_cost(&self, _m: &str, _i: u32, _o: u32) -> f64 {
            0.0
        }
    }

    /// Cancel the request once `chunks` text chunks have been streamed
    /// (immediately for 0); return the result and the stored messages.
    async fn run_cancelled(
        text: Vec<&'static str>,
        chunks: usize,
    ) -> (Result<AgentResponse>, Vec<crate::db::models::Message>) {
        let context = test_context().await;
        let session = session_for(&context).await;
        let service = AgentService::new(Arc::new(StallingProvider { text }), context.clone());
        let (tx, mut rx) = mpsc::unbounded_channel();
        let cancel = CancellationToken::new();
        let canceller = cancel.clone();
        let watcher = tokio::spawn(async move {
            for _ in 0..chunks {
                rx.recv().await;
            }
            canceller.cancel();
        });
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            service.send_message_with_tools_and_mode_streaming(
                session,
                "explain".to_string(),
                None,
                false,
                tx,
                cancel,
            ),
        )
        .await
        .expect("cancellation ends the request");
        watcher.await.unwrap();
        let stored = MessageService::new(context)
            .list_messages_for_session(session)
            .await
            .unwrap();
        (result, stored)
    }

    /// M-17: Esc during a streamed reply keeps the text shown so far,
    /// stored marked incomplete and left out of the rebuilt context.
    #[tokio::test]
    async fn a_cancelled_reply_keeps_its_partial_text_as_incomplete() {
        let (result, stored) = run_cancelled(vec!["partial ", "reply"], 2).await;
        assert!(matches!(result, Err(AgentError::Cancelled)), "{result:?}");
        assert_eq!(stored.len(), 2, "{stored:?}");
        assert_eq!(stored[1].role, "assistant");
        assert_eq!(stored[1].content, "partial reply");
        assert!(stored[1].incomplete);
        let rebuilt =
            AgentContext::from_db_messages(Uuid::new_v4(), stored, Default::default(), 128_000);
        assert_eq!(rebuilt.messages.len(), 1, "only the user turn is replayed");
    }

    /// Cancelled before any text: nothing is stored for the reply.
    #[tokio::test]
    async fn a_reply_cancelled_before_any_text_stores_nothing() {
        let (result, stored) = run_cancelled(vec![], 0).await;
        assert!(matches!(result, Err(AgentError::Cancelled)), "{result:?}");
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].role, "user");
    }

    /// §7.5: arguments that were not valid JSON reach the agent as text and
    /// are refused, even for a tool that `{}` would satisfy.
    #[tokio::test]
    async fn unparseable_tool_arguments_are_refused_not_run() {
        let context = test_context().await;
        let session = session_for(&context).await;
        let runs = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut registry = ToolRegistry::new();
        registry.register(Arc::new(CountingTool {
            name: "write_file",
            runs: runs.clone(),
        }));
        let provider = Arc::new(ScriptedProvider::new(
            128_000,
            vec![
                Ok(tool_call(
                    "write_file",
                    serde_json::Value::String("{oops".to_string()),
                )),
                Ok(text_reply("gave up")),
            ],
        ));
        let service = AgentService::new(provider.clone(), context)
            .with_tool_registry(Arc::new(registry))
            .with_auto_approve_tools(true);
        service
            .send_message_with_tools(session, "write it".to_string(), None)
            .await
            .unwrap();
        assert_eq!(runs.load(std::sync::atomic::Ordering::SeqCst), 0);
        let second = &provider.requests()[1];
        let refused = second.messages.iter().flat_map(|m| &m.content).any(|b| {
            matches!(b, ContentBlock::ToolResult { content, is_error: Some(true), .. }
                if content.contains("Expected arguments"))
        });
        assert!(refused, "the model is told the expected arguments");
        // The refused call is replayed with an object input: Anthropic,
        // Gemini and Ollama reject a tool use whose input is a string.
        let replayed = second
            .messages
            .iter()
            .flat_map(|m| &m.content)
            .all(|b| !matches!(b, ContentBlock::ToolUse { input, .. } if !input.is_object()));
        assert!(replayed, "no tool use with a non-object input is replayed");
    }
}
