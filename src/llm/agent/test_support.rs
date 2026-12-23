//! A scripted model and a project directory, for tests of whole requests.

use super::proposal::{ApprovedProposal, ValidatedProposal};
use super::proposal::{CheckedDraft, FileDraft, Origin, ProposalDraft, StepDraft, Validation};
use super::service::gate::{TrustAnswer, TrustCallback};
use super::service::{ApprovalCallback, ToolApprovalInfo};
use crate::db::Database;
use crate::llm::provider::capability::{Cap, Fingerprint};
use crate::llm::provider::vision::Relay;
use crate::llm::provider::{
    ContentBlock, ContentDelta, LLMRequest, LLMResponse, MessageDelta, Provider, ProviderStream,
    Role, StopReason, StreamEvent, StreamMessage, TokenUsage,
};
use crate::llm::tools::ToolRegistry;
use crate::plan::{FileOperation, RoleUsage};
use crate::services::{ServiceContext, SessionService};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

/// One reply of a [`Scripted`] model.
#[derive(Clone)]
pub enum Say {
    Text(&'static str),
    Call(&'static str, Value),
    /// Several calls in one reply.
    Calls(Vec<(&'static str, Value)>),
    /// The provider fails.
    Error,
    /// The server answers with this status.
    Status(u16),
    /// The call never returns; only a cancellation ends it.
    Hang,
}

/// A provider that answers from a script and keeps the requests it got. Once
/// the script is over it answers "done".
pub struct Scripted {
    pub name: &'static str,
    pub model: &'static str,
    pub local: bool,
    /// What it reports about images.
    pub vision: Cap,
    pub relay: Relay,
    pub endpoint: &'static str,
    pub fingerprint: Mutex<Option<Fingerprint>>,
    /// How many times it was asked to describe its model.
    pub described: std::sync::atomic::AtomicUsize,
    pub window: u32,
    /// Cost of each call.
    pub cost: f64,
    pub script: Mutex<VecDeque<Say>>,
    pub requests: Mutex<Vec<LLMRequest>>,
}

impl Scripted {
    pub fn new(script: Vec<Say>) -> Self {
        Self {
            name: "scripted",
            model: "scripted-model",
            local: true,
            vision: Cap::Unknown,
            relay: Relay::No,
            endpoint: "http://localhost:1",
            fingerprint: Mutex::default(),
            described: Default::default(),
            window: 128_000,
            cost: 0.0,
            script: Mutex::new(script.into()),
            requests: Mutex::default(),
        }
    }

    pub fn named(mut self, name: &'static str, model: &'static str) -> Self {
        (self.name, self.model) = (name, model);
        self
    }

    pub fn reading_images(mut self, vision: Cap) -> Self {
        self.vision = vision;
        self
    }

    pub fn remote(mut self) -> Self {
        self.local = false;
        self
    }

    pub fn costing(mut self, cost: f64) -> Self {
        self.cost = cost;
        self
    }

    pub fn windowed(mut self, window: u32) -> Self {
        self.window = window;
        self
    }

    pub fn say(&self, more: Vec<Say>) {
        self.script.lock().unwrap().extend(more);
    }

    pub fn requests(&self) -> Vec<LLMRequest> {
        self.requests.lock().unwrap().clone()
    }

    /// Everything the model was sent as messages, as one text.
    pub fn seen(&self) -> String {
        self.requests()
            .iter()
            .map(|r| serde_json::to_string(&r.messages).unwrap())
            .collect()
    }
}

#[async_trait::async_trait]
impl Provider for Scripted {
    async fn complete(&self, request: LLMRequest) -> crate::llm::provider::Result<LLMResponse> {
        let model = request.model.clone();
        let number = {
            let mut requests = self.requests.lock().unwrap();
            requests.push(request);
            requests.len()
        };
        let next = self.script.lock().unwrap().pop_front();
        let calls = |calls: Vec<(&str, Value)>| {
            calls
                .into_iter()
                .enumerate()
                .map(|(i, (name, input))| ContentBlock::ToolUse {
                    id: format!("call-{number}-{i}"),
                    name: name.to_string(),
                    input,
                })
                .collect::<Vec<_>>()
        };
        let text = |t: &str| {
            vec![ContentBlock::Text {
                text: t.to_string(),
            }]
        };
        let content = match next {
            Some(Say::Text(t)) => text(t),
            Some(Say::Call(name, input)) => calls(vec![(name, input)]),
            Some(Say::Calls(many)) => calls(many),
            Some(Say::Error) => {
                return Err(crate::llm::provider::ProviderError::InvalidRequest(
                    "scripted failure".to_string(),
                ))
            }
            Some(Say::Status(status)) => {
                return Err(crate::llm::provider::ProviderError::ApiError {
                    status,
                    message: "scripted status".to_string(),
                    error_type: None,
                })
            }
            Some(Say::Hang) => std::future::pending().await,
            None => text("done"),
        };
        let uses_tools = content
            .iter()
            .any(|b| matches!(b, ContentBlock::ToolUse { .. }));
        Ok(LLMResponse {
            id: format!("r{number}"),
            model,
            content,
            stop_reason: Some(if uses_tools {
                StopReason::ToolUse
            } else {
                StopReason::EndTurn
            }),
            usage: TokenUsage {
                input_tokens: 100,
                output_tokens: 10,
            },
            cache_metrics: None,
            perf_metrics: None,
        })
    }

    async fn stream(&self, request: LLMRequest) -> crate::llm::provider::Result<ProviderStream> {
        let reply = self.complete(request).await?;
        let mut events = vec![StreamEvent::MessageStart {
            message: StreamMessage {
                id: reply.id,
                model: reply.model,
                role: Role::Assistant,
                usage: reply.usage,
            },
        }];
        for (index, block) in reply.content.into_iter().enumerate() {
            let (start, delta) = match block {
                ContentBlock::ToolUse { id, name, input } => (
                    ContentBlock::ToolUse {
                        id,
                        name,
                        input: json!({}),
                    },
                    ContentDelta::InputJsonDelta {
                        partial_json: input.to_string(),
                    },
                ),
                ContentBlock::Text { text } => (
                    ContentBlock::Text {
                        text: String::new(),
                    },
                    ContentDelta::TextDelta { text },
                ),
                _ => continue,
            };
            events.push(StreamEvent::ContentBlockStart {
                index,
                content_block: start,
            });
            events.push(StreamEvent::ContentBlockDelta { index, delta });
            events.push(StreamEvent::ContentBlockStop { index });
        }
        events.push(StreamEvent::MessageDelta {
            delta: MessageDelta {
                stop_reason: reply.stop_reason,
                stop_sequence: None,
            },
            usage: reply.usage,
            perf_metrics: None,
        });
        events.push(StreamEvent::MessageStop);
        Ok(Box::pin(futures::stream::iter(events.into_iter().map(Ok))))
    }

    fn name(&self) -> &str {
        self.name
    }

    fn is_local(&self) -> bool {
        self.local
    }

    fn vision(&self, _model: &str) -> Cap {
        self.vision
    }

    async fn describe_model(&self, _model: &str) {
        self.described
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    fn relay(&self, _model: &str) -> Relay {
        self.relay
    }

    fn endpoint(&self) -> String {
        self.endpoint.to_string()
    }

    fn fingerprint(&self, _model: &str) -> Option<Fingerprint> {
        self.fingerprint.lock().unwrap().clone()
    }

    fn default_model(&self) -> &str {
        self.model
    }

    fn supported_models(&self) -> Vec<String> {
        vec![self.model.to_string()]
    }

    fn context_window(&self, _model: &str) -> Option<u32> {
        Some(self.window)
    }

    fn calculate_cost(&self, _model: &str, _input: u32, _output: u32) -> f64 {
        self.cost
    }
}

pub async fn context() -> ServiceContext {
    let db = Database::connect_in_memory().await.unwrap();
    db.run_migrations().await.unwrap();
    ServiceContext::new(db.pool().clone())
}

pub async fn session(context: &ServiceContext) -> Uuid {
    SessionService::new(context.clone())
        .create_session(Some("Test".to_string()))
        .await
        .unwrap()
        .id
}

/// The real file and shell tools.
pub fn tools() -> ToolRegistry {
    use crate::llm::tools::{
        bash::BashTool, edit::EditTool, glob::GlobTool, grep::GrepTool, ls::LsTool, read::ReadTool,
        write::WriteTool,
    };
    let mut registry = ToolRegistry::new();
    registry.register(Arc::new(ReadTool));
    registry.register(Arc::new(GrepTool));
    registry.register(Arc::new(GlobTool));
    registry.register(Arc::new(LsTool));
    registry.register(Arc::new(WriteTool));
    registry.register(Arc::new(EditTool));
    registry.register(Arc::new(BashTool));
    registry
}

pub fn read(path: &str) -> Say {
    Say::Call("read_file", json!({ "path": path }))
}

pub fn write(path: &str, content: &str) -> Say {
    Say::Call("write_file", json!({ "path": path, "content": content }))
}

pub fn bash(command: &str) -> Say {
    Say::Call("bash", json!({ "command": command }))
}

/// The calls the user was asked about, as `tool: path or command`.
pub type Asked = Arc<Mutex<Vec<String>>>;

/// A user who answers every prompt with `answer`.
pub fn user(answer: bool) -> (ApprovalCallback, Asked) {
    let asked = Asked::default();
    let log = asked.clone();
    let callback: ApprovalCallback = Arc::new(move |info: ToolApprovalInfo| {
        let what = ["path", "file_path", "command"]
            .iter()
            .find_map(|k| info.tool_input.get(*k).and_then(Value::as_str))
            .unwrap_or_default();
        log.lock()
            .unwrap()
            .push(format!("{}: {what}", info.tool_name));
        Box::pin(async move { Ok(answer) })
    });
    (callback, asked)
}

/// Give the project at `root` one check, a shell script named `check`.
pub fn script_check(root: &Path, script: &str) {
    let script = toml::Value::String(script.to_string());
    let text = format!(
        "version = 1\n[[check]]\nid = \"check\"\nkind = \"lint\"\nauto = true\n\
         run = [\"sh\", \"-c\", {script}]\n"
    );
    std::fs::create_dir_all(root.join(".crustly")).unwrap();
    std::fs::write(root.join(".crustly/verification.toml"), text).unwrap();
}

/// Verification with one check, `command`, and correction as asked.
pub fn checking(command: &str, auto_correct: bool) -> crate::config::VerificationConfig {
    crate::config::VerificationConfig {
        command: Some(command.to_string()),
        auto_correct,
        ..Default::default()
    }
}

/// What was asked about: the commands of each prompt.
pub type Questions = Arc<Mutex<Vec<Vec<String>>>>;

/// A user who answers `answer` when asked whether to trust checks.
pub fn trusting(answer: TrustAnswer) -> (TrustCallback, Questions) {
    let asked = Questions::default();
    let log = asked.clone();
    let callback: TrustCallback = Arc::new(move |request| {
        let commands = request.checks.iter().map(|c| c.command()).collect();
        log.lock().unwrap().push(commands);
        Box::pin(async move { answer })
    });
    (callback, asked)
}

pub fn step(title: &str, files: &[(&str, FileOperation)]) -> StepDraft {
    StepDraft {
        title: title.to_string(),
        instructions: format!("Do {title}."),
        files: files
            .iter()
            .map(|(path, operation)| FileDraft {
                path: path.to_string(),
                operation: *operation,
            })
            .collect(),
        depends_on: Vec::new(),
        acceptance_criteria: vec!["it works".to_string()],
    }
}

pub fn draft(steps: Vec<StepDraft>) -> ProposalDraft {
    ProposalDraft {
        title: "A change".to_string(),
        summary: "What it does.".to_string(),
        steps,
        out_of_scope: Vec::new(),
        assumptions: Vec::new(),
        open_questions: Vec::new(),
        risks: Vec::new(),
        suggested_checks: Vec::new(),
    }
}

pub fn check(root: &Path, draft: ProposalDraft) -> Result<CheckedDraft, Vec<String>> {
    Validation {
        root,
        denied: &|path| path.starts_with("secret").then(|| "secret".to_string()),
        read: &Default::default(),
        uncommitted: &Default::default(),
    }
    .check(draft)
}

pub fn proposal(root: &Path, session: Uuid, steps: Vec<StepDraft>) -> ValidatedProposal {
    let origin = Origin {
        session,
        request: "please".to_string(),
        architect_session: Uuid::new_v4(),
        revision: 1,
        supersedes: None,
    };
    check(root, draft(steps))
        .unwrap()
        .into_proposal(origin, RoleUsage::default())
}

pub fn approved(root: &Path, session: Uuid, steps: Vec<StepDraft>) -> ApprovedProposal {
    let proposal = proposal(root, session, steps);
    let hash = proposal.hash().to_string();
    proposal.approve(&hash).unwrap()
}
