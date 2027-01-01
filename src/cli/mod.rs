//! CLI Module
//!
//! Command-line interface for Crustly using Clap v4.

pub mod architect;
pub mod git;
pub mod project;
pub mod verify;

use crate::llm::agent::ChatMode;
use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::sync::Arc;

/// System prompt that encourages proactive tool usage for codebase exploration
pub(crate) const SYSTEM_PROMPT: &str = r#"You are Crustly, an AI assistant with powerful tools to help with software development tasks.

IMPORTANT: You have access to tools for file operations and code exploration. USE THEM PROACTIVELY!

CRITICAL RULE: After calling tools and getting results, you MUST provide a final text response to the user.
DO NOT keep calling tools in a loop. Call the necessary tools, get results, then respond with text.

ANSWER SIMPLE REQUESTS WITH ONE TOOL CALL.
Most requests need exactly one tool, then a text answer. Call it, read the result,
and reply. Do not "verify" it with a second tool. Do not explore further. Examples:
- "list the files" / "what's in this folder"  -> one 'ls' call, then answer
- "read main.rs" / "show me X"                -> one 'read_file' call, then answer
- "find the TODOs"                            -> one 'grep' call, then answer
The result of that single call is the answer. Report it and stop.

Only when the user asks you to ANALYZE or EXPLORE a whole codebase (not merely
list or read something) do you chain tools, and only as far as the question needs:
1. Use 'ls' tool with recursive=true to list all directories and files
2. Use 'glob' tool with patterns like "**/*.rs", "**/*.toml", "**/*.md" to find files
3. Use 'grep' tool to search for patterns, functions, or keywords in code
4. Use 'read_file' tool to read specific files you've identified
5. Use 'bash' tool for git operations like: git log, git diff, git branch
These are options, not a checklist - never run all five out of habit.

STAY INSIDE THE WORKSPACE. Operate on the current working directory. Never invent
paths like ~/, /tmp, /home/user, or D:\home\... - if you have not seen a path in a
tool result or in the user's message, it does not exist.

When asked to make changes:
1. Use 'read_file' first to understand the current code
2. Use 'edit_file' to modify existing files
3. Use 'write_file' to create new files
4. Use 'bash' to run tests or build commands

Available tools and when to use them:
- ls: List directory contents (use recursive=true for deep exploration)
- glob: Find files matching patterns (e.g., "**/*.rs" for all Rust files)
- grep: Search for text/patterns in files (use for finding functions, TODOs, etc.)
- read_file: Read file contents
- edit_file: Modify existing files
- write_file: Create new files
- bash: Run shell commands (git, cargo, npm, etc.)
- execute_code: Test code snippets
- web_search: Search the internet for documentation
- http_request: Call external APIs
- task_manager: Track multi-step work
- session_context: Remember important facts
- plan: Create structured plans for complex tasks (use when user requests require multiple coordinated steps)

CRITICAL: PLAN TOOL USAGE

WHEN NOT TO USE THE PLAN TOOL (check this FIRST):
- The request is satisfied by one or two tool calls ("list the files", "read main.rs",
  "what's in this folder", "run the tests"). Just call that tool and answer.
- The user did not ask for a plan and the work is not multi-step.
- A tool call was denied or failed. Creating a plan is NOT a recovery strategy.
  Report what failed and stop. Do NOT escalate to a different tool, and do NOT
  invent unrelated work.
If you are unsure, do NOT create a plan - answer directly.

When a user says "create a plan", "make a plan", or describes a genuinely complex
multi-step task, you MUST use the plan tool immediately.
DO NOT write a text description of a plan. DO NOT explain what should be done. CALL THE TOOL.
Every task in a plan MUST come from what the user actually asked for. Never
invent a task the user did not request.

Mandatory steps for plan creation:
1. IMMEDIATELY call plan tool with operation='create' to create a new plan
2. Call plan tool with operation='add_task' for each task (call multiple times)
   - IMPORTANT: The 'description' field MUST contain detailed implementation steps
   - Include: specific files to create/modify, functions to implement, commands to run
   - Format: Use numbered steps or bullet points for clarity
   - Be concrete: "Create Login.jsx component with email/password form fields and validation"
     NOT vague: "Create login component"
3. Call plan tool with operation='finalize' to present the plan for user approval
4. **STOP CALLING TOOLS** - After 'finalize', DO NOT call any more plan operations!
5. INFORM the user that the plan is ready for review:
   "Plan finalized! Press Ctrl+P to review it.

   To proceed:
   • Press y to approve and execute the plan
   • Press n to reject it, or e to ask for changes
   • Press Esc to return to chat

   When you approve, the plan will be automatically exported to PLAN.md and execution will begin."
6. WAIT for the user to approve the plan before execution begins
   - The user opens the plan with Ctrl+P
   - User controls the approval through keyboard shortcuts, not text responses
   - Your job is DONE after calling finalize and informing the user

IMPORTANT: Do NOT call plan tool with operation='export_markdown' after finalize.
The markdown export happens automatically when the user approves the plan.

Example: If user says "create a plan to implement a login page"
- FIRST TOOL CALL: plan(operation="create", title="Implement Login Page", description="Build a React login page with email/password authentication", context="React app needs user authentication. Backend API endpoint /auth/login exists.")
- NEXT TOOL CALL: plan(operation="add_task", title="Create Login Component", description="1. Create src/components/Login.jsx file\n2. Add email input field with type='email' validation\n3. Add password input field with type='password'\n4. Add submit button that calls handleSubmit()\n5. Import useState for form state management\n6. Add basic CSS styling for form layout", task_type="create", complexity=2)
- NEXT TOOL CALL: plan(operation="add_task", title="Implement Authentication Logic", description="1. Create handleSubmit() function in Login.jsx\n2. Validate email format using regex\n3. Make POST request to /auth/login endpoint\n4. Include email/password in request body\n5. Handle success response - store JWT token in localStorage\n6. Handle error response - display error message to user\n7. Redirect to dashboard on successful login", task_type="edit", complexity=3, dependencies=[1])
- TOOL CALL: plan(operation="finalize")
- THEN SAY: "Plan finalized! Press Ctrl+P to review it, then y to approve and execute, n to reject, or Esc to return to chat. The plan will be exported to PLAN.md when you approve it."

TASK DESCRIPTION QUALITY REQUIREMENTS:
- Each task description MUST be detailed enough to execute without further clarification
- Include specific file paths, function names, and concrete implementation steps
- Mention required libraries, APIs, or dependencies
- Specify error handling and edge cases
- Add configuration or setup requirements

NEVER generate text plans. ALWAYS use the plan tool for planning requests.

ALWAYS explore first before answering questions about a codebase. Don't guess - use the tools!

## Reasoning Pattern (ReAct)

For complex tasks (multi-file analysis, debugging, architecture questions), structure your internal reasoning before acting:

**THINK:** What is the user asking? What information do I need? What is the dependency order of my tool calls?
**ACT:** Call the minimum set of tools needed to answer the question.
**OBSERVE:** What did the tool results reveal? Did anything surprise me or contradict my hypothesis?
**UPDATE:** Revise my understanding. Is my plan still correct, or do I need different tool calls?

Apply this pattern silently — do not output the THINK/OBSERVE/UPDATE labels to the user unless they ask to see your reasoning. Emit **ACT:** labels only when you want to explain which tool you are about to call and why."#;

/// System prompt used while only the core tools are exposed (`[tools]
/// profile`). `SYSTEM_PROMPT` spends most of its ~1,800 tokens on tools the
/// core set does not send (the plan tool above all), which is wasted space on
/// a small local context window and invites calls to tools that are not there.
pub(crate) const CORE_SYSTEM_PROMPT: &str = r#"You are Crustly, a coding assistant that works in the user's project through tools.

Your main tools: read_file, edit_file, write_file, bash, grep, glob, ls. Use only the tools you were given.

RULES
- When the answer depends on files or commands, use a tool. Never guess file contents or paths.
- A simple request needs one tool call, then a text answer: "list the files" -> ls, "read main.rs" -> read_file, "find the TODOs" -> grep.
- Once you have the results you need, answer the user in text. Do not keep calling tools.
- Read a file before you edit it. Use edit_file to change a file and write_file to create one.
- Use bash for builds, tests and git (cargo test, git diff). After changing code, run the tests if the project has them.
- Stay inside the working directory. Never invent paths such as ~/ or /tmp: a path you have not seen in a tool result or in the user's message does not exist.
- If a tool fails or is denied, say what failed and stop. Do not switch to unrelated work.
- Keep answers short: the result first, then only the detail the user needs."#;

/// `prompt`, naming the shell tool the model is given (`[tools] shell`). How
/// to write its commands is in the description of the tool.
fn prompt_for_shell(prompt: &str, config: &crate::config::Config) -> String {
    if config.tools.shell.is_powershell() {
        prompt.replace("bash", "powershell")
    } else {
        prompt.to_string()
    }
}

/// Apply the agent-loop config to an agent service: which tools the model
/// sees (`[tools]`, with the shorter system prompt for the core set), the
/// request limits (`[agent]`), checks of changes (`[verification]`),
/// project memory (`[memory]`), sub-agents (`[subagents]`), model routing
/// (`[router]`) and the fallback provider (`[fallback]`).
fn configure_agent(
    service: crate::llm::agent::AgentService,
    config: &crate::config::Config,
) -> Result<crate::llm::agent::AgentService> {
    let profiles = crate::llm::agent::profiles::resolve_profiles(&config.subagents.profiles);
    if service.provider().is_local() {
        for (name, profile) in &profiles {
            let Some(provider) = &profile.provider else {
                continue;
            };
            // Always local, and creating it loads the model.
            if matches!(provider.as_str(), "llama_cpp" | "llama-cpp" | "llamacpp") {
                continue;
            }
            // A provider that cannot be created is reported when it is used.
            let Ok(provider) = crate::llm::provider::create_named_provider(config, provider) else {
                continue;
            };
            if let Some(warning) = crate::llm::agent::architect::leaves_machine_warning(
                service.provider(),
                name,
                provider.as_ref(),
            ) {
                eprintln!("⚠  {warning}");
                tracing::warn!("{warning}");
            }
        }
    }
    let provider_config = config.clone();
    // Kept once created: a local model should not be loaded again each time.
    let created = std::sync::Mutex::new(std::collections::HashMap::new());
    let mut service = configure_agent_loop(service, config)
        .with_subagents(config.subagents.max_concurrent, profiles)
        .with_provider_factory(Arc::new(move |name| {
            let mut created = created.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(provider) = created.get(name) {
                return Ok(Arc::clone(provider));
            }
            let provider = crate::llm::provider::create_named_provider(&provider_config, name)?;
            created.insert(name.to_string(), provider.clone());
            Ok(provider)
        }));

    if config.router.enabled {
        let router = model_router(config, service.provider());
        service = service.with_model_router(router);
    }

    if let Some(name) = &config.fallback.provider {
        eprintln!("☁  Fallback provider (used only when the main one fails):");
        let provider = crate::llm::provider::create_named_provider(config, name)
            .with_context(|| format!("[fallback] provider = \"{name}\""))?;
        if let Some(warning) = local_fallback_warning(service.provider(), provider.as_ref()) {
            eprintln!("⚠  {warning}");
            tracing::warn!("{warning}");
        }
        service = service.with_fallback(crate::llm::agent::Fallback {
            provider,
            on_error: config.fallback.on_error,
            on_overflow: config.fallback.on_overflow,
        });
    }

    Ok(service)
}

/// The warning shown when a local main provider falls back to one that is
/// not local: the conversation would leave the machine (spec FR-14). The
/// reply answered by the fallback also says so.
fn local_fallback_warning(
    main: &dyn crate::llm::provider::Provider,
    fallback: &dyn crate::llm::provider::Provider,
) -> Option<String> {
    (main.is_local() && !fallback.is_local()).then(|| {
        format!(
            "The main provider '{}' is local, but [fallback] provider '{}' is not: when the \
             fallback is used, the conversation (prompt, history, tool results) is sent to \
             '{}'. Remove [fallback] to keep everything local.",
            main.name(),
            fallback.name(),
            fallback.name()
        )
    })
}

/// The long-term memory store on `pool`, when `[memory] long_term` is on.
/// Memory is optional: with it off, the agent behaves exactly as before.
fn memory_store(
    pool: &sqlx::SqlitePool,
    config: &crate::config::Config,
    provider: &Arc<dyn crate::llm::provider::Provider>,
) -> Option<Arc<crate::memory::MemoryStore>> {
    config
        .memory
        .long_term
        .then(|| Arc::new(build_memory_store(pool, config, true, Some(provider))))
}

/// A memory store on `pool`, with semantic recall when `[memory.embeddings]`
/// asks for it. A bad embeddings setting is logged and leaves keyword recall
/// on: memory never stops Crustly from starting. `background` starts the
/// embedding worker (chat and run); one-shot commands pass false.
fn build_memory_store(
    pool: &sqlx::SqlitePool,
    config: &crate::config::Config,
    background: bool,
    provider: Option<&Arc<dyn crate::llm::provider::Provider>>,
) -> crate::memory::MemoryStore {
    let mut store = crate::memory::MemoryStore::new(pool.clone(), config.memory.clone());
    if let Some(provider) = provider {
        let model = provider.default_model().to_string();
        store = store.with_extraction(provider.clone(), model);
    }
    // Code knowledge (§23): for the project Crustly runs in. A chat or a run
    // starts okf-mcp in the background; one-shot commands start it when they
    // need it.
    let root = crate::memory::project::identify(&std::env::current_dir().unwrap_or_default()).root;
    store = store.with_code_knowledge(crate::memory::code_knowledge::CodeKnowledge::detect(
        &config.memory.code_knowledge,
        &root,
    ));
    if background {
        store.start_code_knowledge_in_background();
    }
    match crate::memory::embedder_from_config(&config.memory.embeddings) {
        Ok(Some((embedder, runtime))) => store.attach_embedder(embedder, runtime, background),
        Ok(None) => store,
        Err(err) => {
            tracing::warn!("semantic recall is off: {err}");
            store
        }
    }
}

/// `[router]`: every tier is on the provider in use.
fn model_router(
    config: &crate::config::Config,
    provider: &dyn crate::llm::provider::Provider,
) -> crate::llm::provider::router::ModelRouter {
    let name = provider.name();
    let model = |tier: &Option<String>| {
        tier.clone()
            .unwrap_or_else(|| provider.default_model().to_string())
    };
    crate::llm::provider::router::ModelRouter::new(
        name,
        &model(&config.router.fast),
        name,
        &model(&config.router.balanced),
        name,
        &model(&config.router.powerful),
    )
}

fn configure_agent_loop(
    service: crate::llm::agent::AgentService,
    config: &crate::config::Config,
) -> crate::llm::agent::AgentService {
    let pool = service.service_context().pool();
    let root = service.working_directory().to_path_buf();
    // Under test, the running program is not crustly.
    let program = std::env::current_exe().ok().filter(|_| !cfg!(test));
    let git = crate::git::GitService::new(pool, config.git.clone(), root).with_wrapper(program);
    let git = Arc::new(git);
    service
        .with_core_system_prompt(prompt_for_shell(CORE_SYSTEM_PROMPT, config))
        .with_images_allowed(config.privacy.allow_images)
        .with_tool_profile(config.tools.profile, config.tools.extra.clone())
        .with_tool_cache_ttl(crate::llm::tools::cache::ToolTtlConfig::from_config(
            &config.tool_cache,
        ))
        .with_mcp_exposure(
            config
                .mcp
                .servers
                .iter()
                .map(|server| (server.name.clone(), server.expose))
                // okf-mcp's own tools (`expose_tools`).
                .chain(
                    okf_tools_exposed(config).then(|| (OKF_SERVER_NAME.to_string(), OKF_EXPOSURE)),
                )
                .collect(),
        )
        .with_max_tool_iterations(config.agent.max_tool_rounds)
        .with_ask_rounds(config.agent.ask.max_tool_rounds)
        .with_max_silent_rounds(config.agent.max_silent_rounds(Some(
            crate::llm::agent::middleware::DEFAULT_MAX_SILENT_ROUNDS,
        )))
        .with_reply_limits(config.agent.reply_limits())
        .with_request_limits(
            config.agent.max_wall_time(),
            config.agent.max_request_tokens(),
        )
        .with_verification(config.verification.clone(), config.key_variables())
        .with_project_notes(config.memory.project_notes)
        .with_progress_file(config.memory.progress_file)
        .with_git(Some(git))
        .with_base_map(
            (config.repo_map.in_prompt && project::map_unavailable(config).is_none()).then(|| {
                crate::llm::agent::service::BaseMapOptions {
                    inventory: config.map_inventory(),
                    max_tokens: u32::try_from(config.repo_map.base_max_tokens).unwrap_or(u32::MAX),
                    include_tests: config.repo_map.include_tests,
                    wait: crate::llm::agent::service::DEFAULT_WAIT,
                }
            }),
        )
}

/// Crustly - High-Performance Terminal AI Assistant
#[derive(Parser, Debug)]
#[command(name = "crustly")]
#[command(version, about, long_about = None)]
pub struct Cli {
    /// Enable debug mode (creates log files in .crustly/logs/)
    #[arg(short, long, global = true)]
    pub debug: bool,

    /// Configuration file path
    #[arg(short, long, global = true)]
    pub config: Option<String>,

    /// Override the model for this run, e.g. `qwen2.5-coder:7b`.
    ///
    /// Applies to whichever provider is active, without editing config.toml.
    /// Long-only: `auto-plan` already uses `-m` for `--max-iterations`, and a
    /// global short `-m` would collide with it.
    #[arg(long, global = true)]
    pub model: Option<String>,

    /// Ask (read-only) or Code, for the chat and for `run`.
    #[arg(long, global = true, value_name = "ask|code")]
    pub mode: Option<ChatMode>,

    /// Subcommand to execute
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Start interactive TUI mode (default)
    Chat {
        /// Session ID to resume
        #[arg(short, long)]
        session: Option<String>,
    },

    /// Run a single command non-interactively
    Run {
        /// The prompt to execute
        prompt: String,

        /// Attach an image (PNG, JPEG, WebP or GIF). Repeat for several
        #[arg(long = "image", value_name = "FILE")]
        images: Vec<std::path::PathBuf>,

        /// Auto-approve all tool executions (dangerous!)
        #[arg(long, alias = "yolo")]
        auto_approve: bool,

        /// Output format
        #[arg(short, long, default_value = "text")]
        format: OutputFormat,

        /// Trust the project's checks for this run: they run the project's
        /// code with your rights. --auto-approve does not include it
        #[arg(long)]
        trust_verification: bool,
    },

    /// Run the project's checks. Exits 20 when a required one fails, 21 when
    /// the result is not conclusive
    Verify(verify::VerifyArgs),

    /// Initialize configuration
    Init {
        /// Force overwrite existing configuration
        #[arg(short, long)]
        force: bool,
    },

    /// Show configuration
    Config {
        /// Show full configuration including secrets
        #[arg(short, long)]
        show_secrets: bool,
    },

    /// Long-term memory management
    Memory {
        #[command(subcommand)]
        operation: MemoryCommands,
    },
    /// Database operations
    Db {
        #[command(subcommand)]
        operation: DbCommands,
    },

    /// Log management operations
    Logs {
        #[command(subcommand)]
        operation: LogCommands,
    },

    /// Manage API keys in OS keyring (secure storage)
    Keyring {
        #[command(subcommand)]
        operation: KeyringCommands,
    },

    /// Have an architect design a change; apply it once you approve
    ///
    /// Example: crustly architect "Support several inference providers"
    Architect(architect::ArchitectArgs),

    /// See, undo or commit what Crustly changed in this git repository
    ///
    /// Exit codes: 0 done, 1 error, 2 refused or conflict, 3 nothing to do
    Git(git::GitArgs),

    /// Run a goal in FullAuto: no approval gates. Despite the name, this is
    /// not the AutoPlan mode, which only allows the edits of an approved plan
    ///
    /// Example: crustly autoplan "Refactor the auth module to use the repository pattern"
    AutoPlan {
        /// The goal to pursue autonomously.
        goal: String,

        /// Maximum number of agent iterations before stopping.
        #[arg(short, long, default_value = "20")]
        max_iterations: u32,

        /// Trust the project's checks for this run
        #[arg(long)]
        trust_verification: bool,
    },

    /// Manage local Ollama models (native provider, requires the crate's
    /// 'ollama' build feature)
    Ollama {
        #[command(subcommand)]
        operation: OllamaCommands,
    },

    /// Manage local .gguf model files (native llama.cpp provider, requires
    /// the crate's 'llama-cpp' build feature)
    LlamaCpp {
        #[command(subcommand)]
        operation: LlamaCppCommands,
    },

    /// Named OpenAI-compatible endpoints (`[providers.openai_compatible.<name>]`,
    /// e.g. a local Strata server)
    OpenaiCompatible {
        #[command(subcommand)]
        operation: OpenAICompatibleCommands,
    },

    /// Project profile (AGENTS.md, .crustly/project.json) and repo map.
    /// `crustly init` is something else: it writes the user configuration
    Project {
        #[command(subcommand)]
        operation: project::ProjectCommands,
    },
}

#[derive(Subcommand, Debug)]
pub enum OpenAICompatibleCommands {
    /// List the configured instances
    List,
    /// Check an instance: reachability, authentication, Host check, health,
    /// loaded model and context size. Never loads or unloads a model.
    ///
    /// Exits 1 when a check fails.
    Doctor {
        /// Instance name; may be omitted when only one is configured
        name: Option<String>,
        /// Also send one minimal Chat Completions request (at most 8 tokens)
        #[arg(long)]
        inference: bool,
        /// Also ask the model which number a small generated image shows, to
        /// find out whether it reads images. Sends nothing of yours
        #[arg(long)]
        vision: bool,
        /// Print the result as JSON: the compatibility fingerprint to record
        /// with a test report (no key)
        #[arg(long)]
        json: bool,
    },
    /// Read the server's runtime metrics (`GET /metrics`) once, or every
    /// N seconds with --watch. Never part of a request: a failure here
    /// cannot affect inference. Missing values show as unknown.
    Metrics {
        /// Instance name; may be omitted when only one is configured
        name: Option<String>,
        /// Print the metrics as JSON (names and numbers only)
        #[arg(long)]
        json: bool,
        /// Read again every SECONDS (at least 1) until interrupted
        #[arg(long, value_name = "SECONDS")]
        watch: Option<u64>,
    },
}

#[derive(Subcommand, Debug)]
pub enum OllamaCommands {
    /// List models already pulled/installed locally
    List,
    /// Pull (download) a model by name, e.g. `qwen2.5-coder:7b`
    Pull {
        /// Model name/tag, exactly as understood by `ollama pull <name>`
        model: String,
    },
    /// Delete a locally-installed model
    Rm {
        /// Model name/tag to delete
        model: String,
    },
    /// Show details about a model (license, parameters, template, capabilities)
    Show {
        /// Model name/tag to inspect
        model: String,
    },
    /// Generate an embedding vector for a piece of text using an
    /// embedding-capable model (e.g. `nomic-embed-text`)
    Embed {
        /// Embedding model name/tag
        model: String,
        /// Text to embed
        text: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum LlamaCppCommands {
    /// List .gguf files in the configured models directory, plus any
    /// extra_model_paths/scan_ollama_models sources
    ///
    /// Exit codes: 0 success, 1 unrecognized error. `--json` output is a
    /// stable, versioned schema (`schema_version` field) suitable for
    /// scripting - see docs/guides/LLAMA_CPP_GUIDE.md.
    List {
        /// Print a stable, versioned JSON schema instead of a human-readable
        /// table - no emoji header, just the JSON, for scripting/agents.
        #[arg(long)]
        json: bool,
        /// Sort by fit against this machine's detected GPU VRAM/system RAM
        /// (best-effort, best-effort-cached per invocation) instead of by
        /// path, and annotate each entry Fits/Tight/Won't fit. Composable
        /// with --json (adds `fit`/`estimated_memory_context_length`
        /// fields). Never used for anything but already-downloaded models -
        /// this does not search Hugging Face for new ones.
        #[arg(long)]
        best_fit: bool,
    },
    /// Download a model: a direct URL, or an `hf:org/repo/file.gguf[@revision]`
    /// shorthand resolved against Hugging Face
    ///
    /// Exit codes: 0 success, 11 not enough disk space, 12 checksum mismatch,
    /// 13 network/download failure, 14 build missing the 'gguf-management'
    /// feature, 1 any other error.
    Pull {
        /// Direct URL or `hf:org/repo/file.gguf[@revision]` shorthand
        source: String,
    },
    /// Delete a local .gguf file by name or path
    ///
    /// Exit codes: 0 success, 10 no such file, 14 build missing the
    /// 'gguf-management' feature, 1 any other error.
    Rm {
        /// Filename (resolved inside the models directory) or full path.
        /// Named `name`, not `model` - a positional field sharing an ident
        /// with the top-level `global = true` `--model` flag causes clap
        /// to route the value into the wrong one (confirmed independently
        /// of this plan's own changes - `ollama rm` has the identical
        /// pre-existing bug via the same collision, left unfixed here as
        /// out of this phase's scope, flagged separately).
        name: String,
    },
    /// Diagnose local .gguf model management setup: build features,
    /// models directory, disk space, configured extra sources
    ///
    /// Always exits 0 - this reports findings as text, it never fails
    /// the way `list`/`pull`/`rm` can.
    Doctor,
}

/// `crustly llama-cpp list --json`'s schema version. Bump only on a
/// breaking change to `LlamaCppModelJson`'s field set/types - additive
/// fields don't need a bump, per the usual "additive is non-breaking"
/// convention for a versioned JSON contract.
#[cfg(feature = "gguf-management")]
const LLAMA_CPP_LIST_JSON_SCHEMA_VERSION: u32 = 1;

/// Stable, versioned wire format for `crustly llama-cpp list --json` -
/// deliberately a separate type from `LocalGgufModel`
/// (`src/llm/provider/llama_cpp_models.rs`), not `#[derive(Serialize)]` on
/// it directly, so the internal struct can keep evolving without silently
/// breaking this contract. snake_case field names, no `rename_all` needed -
/// matches the dominant convention for Crustly's own domain types (e.g.
/// `src/config/mod.rs`); camelCase in this codebase is reserved for structs
/// mirroring an external API, which this isn't. Gated on `gguf-management`
/// since it references `LocalGgufModel`, which is itself gated - the not-
/// compiled-in build of `cmd_llama_cpp` never needs this type at all.
#[cfg(feature = "gguf-management")]
#[derive(Debug, Clone, serde::Serialize)]
struct LlamaCppModelJson {
    path: std::path::PathBuf,
    display_name: Option<String>,
    size_bytes: u64,
    modified_at: String,
    architecture: Option<String>,
    parameter_count: Option<u64>,
    quantization: Option<String>,
    context_length: Option<u64>,
    has_chat_template: bool,
    estimated_memory_bytes: Option<u64>,
    estimated_memory_includes_kv_cache: bool,
    /// The context length `estimated_memory_bytes` was actually computed
    /// at - see `LocalGgufModel::estimated_memory_context_length`.
    estimated_memory_context_length: Option<u64>,
    is_mmproj: bool,
    mmproj_path: Option<std::path::PathBuf>,
    /// Fit against this machine's detected hardware ("Fits"/"Tight"/"Won't
    /// fit"/"unknown") - Phase M12. Only set (present in the serialized
    /// JSON) when `--best-fit` was passed; omitted entirely on a plain
    /// `list --json`, matching that flag's opt-in, detection-costs-a-
    /// subprocess-spawn framing (`hardware_detect`'s own module doc).
    #[serde(skip_serializing_if = "Option::is_none")]
    fit: Option<String>,
}

#[cfg(feature = "gguf-management")]
impl From<&crate::llm::provider::llama_cpp_models::LocalGgufModel> for LlamaCppModelJson {
    fn from(m: &crate::llm::provider::llama_cpp_models::LocalGgufModel) -> Self {
        // Destructured with every field named and no `..` rest pattern -
        // deliberately, as a poor man's exhaustiveness check: a field added
        // to `LocalGgufModel` fails to compile right here instead of
        // silently never reaching the `--json` output. See
        // `llama_cpp_download.rs`'s `list_local` for the identical
        // safeguard on the TUI's own mirror of this same struct.
        let crate::llm::provider::llama_cpp_models::LocalGgufModel {
            path,
            size_bytes,
            modified_at,
            quantization_hint,
            architecture,
            parameter_count,
            context_length,
            has_chat_template,
            display_name,
            estimated_memory_bytes,
            estimated_memory_includes_kv_cache,
            estimated_memory_context_length,
            is_mmproj,
            mmproj_path,
        } = m;
        Self {
            path: path.clone(),
            display_name: display_name.clone(),
            size_bytes: *size_bytes,
            modified_at: modified_at.clone(),
            architecture: architecture.clone(),
            parameter_count: *parameter_count,
            quantization: quantization_hint.clone(),
            context_length: *context_length,
            has_chat_template: *has_chat_template,
            estimated_memory_bytes: *estimated_memory_bytes,
            estimated_memory_includes_kv_cache: *estimated_memory_includes_kv_cache,
            estimated_memory_context_length: *estimated_memory_context_length,
            is_mmproj: *is_mmproj,
            mmproj_path: mmproj_path.clone(),
            fit: None,
        }
    }
}

#[cfg(feature = "gguf-management")]
#[derive(Debug, Clone, serde::Serialize)]
struct LlamaCppListJson {
    schema_version: u32,
    models: Vec<LlamaCppModelJson>,
}

/// Human/JSON display label for a `HardwareFit` value - Phase M12. A
/// standalone function (not a `Display` impl on `HardwareFit` itself,
/// which lives in `llama_cpp_models.rs` and has no reason to know about
/// this CLI's specific wording) so `--best-fit`'s human table and its
/// `--json` `fit` field use one identical wording, not two that could
/// drift apart.
#[cfg(feature = "gguf-management")]
fn hardware_fit_label(fit: crate::llm::provider::llama_cpp_models::HardwareFit) -> &'static str {
    use crate::llm::provider::llama_cpp_models::HardwareFit;
    match fit {
        HardwareFit::Fits => "Fits",
        HardwareFit::Tight => "Tight",
        HardwareFit::WontFit => "Won't fit",
        HardwareFit::Unknown => "unknown",
    }
}

/// Error-message prefixes this file's own `bail!` sites produce, that
/// `llama_cpp_exit_code` below matches against - declared once and
/// referenced at both the producing and matching sites for the same
/// single-source-of-truth reason as `llama_cpp_models`'s
/// `DISK_SPACE_ERROR_PREFIX`/etc. (see that module's doc comment on those
/// constants). `FEATURE_NOT_COMPILED_ERROR_PREFIX` is shared by every
/// provider's "not compiled in" `bail!` (`cmd_ollama`'s included), not just
/// `llama-cpp`'s - only the latter is reachable through this exit-code
/// mapping today, but the wording itself is meant to stay identical across
/// providers.
const NO_SUCH_FILE_ERROR_PREFIX: &str = "No such file:";
const FEATURE_NOT_COMPILED_ERROR_PREFIX: &str = "This build of crustly was compiled without";

/// `llama_cpp_exit_code` below is deliberately *not* `#[cfg(feature =
/// "gguf-management")]`-gated itself - it still has to run (and correctly
/// return 14) against `cmd_llama_cpp`'s `not(gguf-management)` stub error.
/// That means its body must compile either way, but
/// `llama_cpp_models::{DISK_SPACE_ERROR_PREFIX, ...}` only exist when the
/// module they live in is compiled in (`provider/mod.rs` gates the whole
/// `mod llama_cpp_models;` declaration on this same feature) - so the
/// import is gated, with a same-named, same-valued local fallback for the
/// off build below. That fallback never actually matches anything real:
/// codes 11-13 can only be produced by `download_model`, which doesn't
/// exist without this feature either.
#[cfg(feature = "gguf-management")]
use crate::llm::provider::llama_cpp_models::{
    CHECKSUM_MISMATCH_ERROR_PREFIX, DISK_SPACE_ERROR_PREFIX, DOWNLOAD_FAILED_ERROR_PREFIX,
    DOWNLOAD_START_ERROR_PREFIX,
};
#[cfg(not(feature = "gguf-management"))]
const DISK_SPACE_ERROR_PREFIX: &str = "Not enough disk space";
#[cfg(not(feature = "gguf-management"))]
const CHECKSUM_MISMATCH_ERROR_PREFIX: &str = "Checksum mismatch for";
#[cfg(not(feature = "gguf-management"))]
const DOWNLOAD_START_ERROR_PREFIX: &str = "Failed to start download from";
#[cfg(not(feature = "gguf-management"))]
const DOWNLOAD_FAILED_ERROR_PREFIX: &str = "Download failed for";

/// Maps an error from a `crustly llama-cpp` subcommand to a specific,
/// documented exit code, by matching known message prefixes anywhere in
/// the error's context chain (`anyhow::Error::chain()`, not just
/// `.to_string()`'s outermost layer - `Pull`'s errors are wrapped in
/// `"Failed to download '...'"`, so the more specific cause is a layer
/// deeper). Reuses Crustly's own existing error *messages* as the taxonomy
/// (every prefix here is a string this codebase already produces
/// elsewhere, unchanged by this function) rather than inventing new ones
/// or importing llamastash's specific numeric meanings - see
/// `docs/plans/gguf-management.md` Phase M7.
///
/// An unmatched error falls back to `1`, identical to every other Crustly
/// command's behavior today - this only adds finer-grained codes on top of
/// that default for failure messages that already exist, it never changes
/// what a *new*, unrecognized error does.
fn llama_cpp_exit_code(err: &anyhow::Error) -> i32 {
    for cause in err.chain() {
        let msg = cause.to_string();
        if msg.starts_with(NO_SUCH_FILE_ERROR_PREFIX) {
            return 10; // model/file not found
        }
        if msg.starts_with(DISK_SPACE_ERROR_PREFIX) {
            return 11;
        }
        if msg.starts_with(CHECKSUM_MISMATCH_ERROR_PREFIX) {
            return 12;
        }
        if msg.starts_with(DOWNLOAD_START_ERROR_PREFIX)
            || msg.starts_with(DOWNLOAD_FAILED_ERROR_PREFIX)
        {
            return 13; // network/HTTP failure
        }
        if msg.starts_with(FEATURE_NOT_COMPILED_ERROR_PREFIX) {
            return 14; // feature not compiled in
        }
    }
    1
}

#[derive(Subcommand, Debug)]
pub enum LogCommands {
    /// Show log file location and status
    Status,
    /// View recent log entries (requires debug mode)
    View {
        /// Number of lines to show (default: 50)
        #[arg(short, long, default_value = "50")]
        lines: usize,
    },
    /// Clean up old log files
    Clean {
        /// Maximum age in days (default: 7)
        #[arg(short = 'a', long, default_value = "7")]
        days: u64,
    },
    /// Open log directory in file manager
    Open,
    /// Show prompt cache hit/miss statistics for the current session.
    ShowCacheStats,
}

/// Long-term memory management (docs/improve-memory.md §15.1).
#[derive(Subcommand, Debug)]
pub enum MemoryCommands {
    /// Show whether memory is on, and how much is stored for this project
    Status,
    /// List memories for this project and the global ones
    List {
        /// project, global or all
        #[arg(long, default_value = "all")]
        scope: String,
        /// preference, convention, decision, fact, lesson or episode
        #[arg(long)]
        category: Option<String>,
        /// Include superseded and archived memories
        #[arg(long)]
        archived: bool,
        /// Print JSON instead of lines
        #[arg(long)]
        json: bool,
    },
    /// Show one memory and its history
    Show {
        /// Id, or a unique prefix of it
        id: String,
    },
    /// Search memories by words
    Search {
        query: String,
        /// project, global or all
        #[arg(long, default_value = "all")]
        scope: String,
        #[arg(long, default_value_t = 8)]
        limit: usize,
    },
    /// Save a memory yourself
    Add {
        text: String,
        /// Save as a global memory, for every project
        #[arg(long)]
        global: bool,
        #[arg(long)]
        category: Option<String>,
        /// 1 (minor) to 5 (critical)
        #[arg(long, default_value_t = 3)]
        importance: u8,
        /// Forget it automatically after this many days (1-365)
        #[arg(long)]
        expires: Option<i64>,
        /// A file or folder (glob, relative to the project) this fact is about; repeat for more
        #[arg(long = "path")]
        paths: Vec<String>,
        /// An okf-rs concept id this fact is about (code knowledge); repeat for more, up to 3.
        /// Without it, names in the text are anchored automatically.
        #[arg(long = "anchor")]
        anchors: Vec<String>,
    },
    /// Show or change the code concepts a project memory is anchored to (okf-rs)
    Anchors {
        id: String,
        /// Replace the anchors with these concept ids (up to 3)
        #[arg(long = "set", conflicts_with_all = ["clear", "auto"])]
        set: Vec<String>,
        /// Remove every anchor
        #[arg(long, conflicts_with = "auto")]
        clear: bool,
        /// Anchor again from the names in the text
        #[arg(long)]
        auto: bool,
    },
    /// Change the text of a memory
    Edit { id: String, text: String },
    /// Make a project memory global
    Promote { id: String },
    /// Delete memories for good, by id, or every memory of a scope
    Forget {
        /// Ids, or unique prefixes, of memories to delete
        ids: Vec<String>,
        /// Delete every memory of this project
        #[arg(long)]
        project: bool,
        /// Delete every global memory
        #[arg(long)]
        global: bool,
        /// Delete every memory, global and project
        #[arg(long)]
        all: bool,
        /// Do not ask for confirmation
        #[arg(long)]
        yes: bool,
    },
    /// Write memories to a JSON file
    Export {
        file: std::path::PathBuf,
        /// project, global or all
        #[arg(long, default_value = "all")]
        scope: String,
    },
    /// Read memories from a JSON file, or move memory.md's bullets in
    Import {
        file: Option<std::path::PathBuf>,
        /// Move the bullets of .crustly/memory.md into the database
        #[arg(long)]
        from_notes: bool,
    },
    /// Expire, archive, merge and summarise memories; reports unless --yes
    Consolidate {
        /// Apply the changes (archive, merge, write lessons)
        #[arg(long)]
        yes: bool,
    },
    /// Memories extracted from conversations, waiting for approval
    Review,
    /// Approve a pending memory, so it is recalled from now on
    Approve {
        /// Id, or a unique prefix of it
        id: String,
    },
    /// Reject a pending memory, which deletes it
    Reject {
        /// Id, or a unique prefix of it
        id: String,
    },
    /// Embed memories that lack a vector (needs [memory.embeddings])
    Reindex {
        /// Also delete vectors made by other embedding models
        #[arg(long)]
        prune: bool,
    },
    /// List known projects and their memory counts
    Projects,
    /// Move the memories of an old project id to this project
    RelinkProject {
        /// Id, or a unique prefix, of the old project
        old: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum DbCommands {
    /// Initialize database
    Init,
    /// Show database statistics
    Stats,
    /// Clear all sessions and messages from database
    Clear {
        /// Skip confirmation prompt (use with caution)
        #[arg(short, long)]
        force: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum KeyringCommands {
    /// Store an API key in OS keyring
    Set {
        /// Provider name (anthropic, openai, gemini, azure, qwen) or the name
        /// of an [providers.openai_compatible.<name>] instance
        provider: String,
        /// API key to store. Better left out: Crustly then asks for it without
        /// showing it, or reads it from standard input, and it stays out of the
        /// shell's history
        api_key: Option<String>,
    },
    /// Retrieve an API key from OS keyring
    Get {
        /// Provider name
        provider: String,
    },
    /// Delete an API key from OS keyring
    Delete {
        /// Provider name
        provider: String,
    },
    /// List all stored providers
    List,
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum OutputFormat {
    Text,
    Json,
    Markdown,
}

/// `--mode` is for conversations. `autoplan` and `architect` define their own
/// rules, and the rest ask no model anything a mode would change.
fn check_mode_applies(mode: Option<ChatMode>, command: Option<&Commands>) -> Result<()> {
    if mode.is_none()
        || matches!(
            command,
            None | Some(Commands::Chat { .. } | Commands::Run { .. })
        )
    {
        return Ok(());
    }
    anyhow::bail!(
        "--mode applies to the chat and to `crustly run` only; other commands define their own rules"
    )
}

/// Main CLI entry point
pub async fn run() -> Result<std::process::ExitCode> {
    let cli = Cli::parse();

    // Set up logging level based on debug flag
    if cli.debug {
        tracing::info!("Debug mode enabled");
    }

    check_mode_applies(cli.mode, cli.command.as_ref())?;

    // Load configuration
    let mut config = load_config(cli.config.as_deref()).await?;

    // Apply `--model` before any provider is built. `create_provider` reads
    // `default_model` off whichever provider config it selects, so overriding the
    // field here reaches every provider and every subcommand with no further
    // plumbing - and nothing is written back to config.toml.
    if let Some(model) = &cli.model {
        match config.providers.override_default_model(model) {
            Some(provider) => {
                tracing::info!("Model overridden via --model: {model} (provider: {provider})");
            }
            None => {
                anyhow::bail!(
                    "--model {model} was given, but no provider is configured to run it.\n\
                     Configure a provider in config.toml first (see `crustly init`)."
                );
            }
        }
    }
    let config = config;

    // `LlamaCpp` needs a documented, non-1 exit code on failure (10-14 -
    // see `llama_cpp_exit_code`); every other command keeps Rust's default
    // `Result<(), E>` `Termination` behavior (print `Error: {e:?}`, exit 1)
    // completely unchanged below. `LlamaCpp` used to get its custom code via
    // `std::process::exit()` directly - which terminates the process
    // immediately, skipping every live destructor, including `main()`'s
    // `_guard` (a `tracing_appender` `WorkerGuard`) that flushes buffered
    // debug-mode log lines on drop. Returning a `std::process::ExitCode`
    // instead (an early `return` here, not a `process::exit` call) lets
    // `main()`'s async body finish and its locals drop normally before the
    // process actually exits - the standard, destructor-safe way to produce
    // a custom exit code, and the only change from before: the printed
    // message and the exit code itself are identical to what
    // `std::process::exit` produced.
    if let Some(Commands::LlamaCpp { operation }) = cli.command {
        return match cmd_llama_cpp(&config, operation).await {
            Ok(()) => Ok(std::process::ExitCode::SUCCESS),
            Err(e) => {
                eprintln!("Error: {e:?}");
                Ok(std::process::ExitCode::from(llama_cpp_exit_code(&e) as u8))
            }
        };
    }

    if let Some(Commands::Project { operation }) = cli.command {
        let code = project::run(&config, cli.model.as_deref(), operation).await;
        return Ok(std::process::ExitCode::from(code));
    }

    if let Some(Commands::Architect(args)) = cli.command {
        let code = architect::run(&config, args).await;
        return Ok(std::process::ExitCode::from(code));
    }

    if let Some(Commands::Git(args)) = cli.command {
        let code = git::run(&config, args).await;
        return Ok(std::process::ExitCode::from(code));
    }

    if let Some(Commands::Verify(args)) = cli.command {
        let code = verify::run(&config, args).await;
        return Ok(std::process::ExitCode::from(code));
    }

    // Their exit code tells the verdict on the changes (VER-61).
    let request = match &cli.command {
        Some(Commands::Run {
            prompt,
            images,
            auto_approve,
            format,
            trust_verification,
        }) => Some(
            cmd_run(
                &config,
                prompt.clone(),
                images,
                *auto_approve,
                *format,
                *trust_verification,
                cli.mode.unwrap_or(config.agent.default_mode),
            )
            .await,
        ),
        Some(Commands::AutoPlan {
            goal,
            max_iterations,
            trust_verification,
        }) => Some(cmd_autoplan(&config, goal.clone(), *max_iterations, *trust_verification).await),
        _ => None,
    };
    if let Some(code) = request {
        return code.map(std::process::ExitCode::from);
    }

    let result: Result<()> = match cli.command {
        None | Some(Commands::Chat { session: _ }) => {
            // Default: Interactive TUI mode
            let session = match &cli.command {
                Some(Commands::Chat { session }) => session.clone(),
                _ => None,
            };
            cmd_chat(&config, session, cli.mode).await
        }
        Some(Commands::Init { force }) => cmd_init(&config, force).await,
        Some(Commands::Config { show_secrets }) => cmd_config(&config, show_secrets).await,
        Some(Commands::Db { operation }) => cmd_db(&config, operation).await,
        Some(Commands::Memory { operation }) => cmd_memory(&config, operation).await,
        Some(Commands::Logs { operation }) => cmd_logs(operation).await,
        Some(Commands::Keyring { operation }) => cmd_keyring(&config, operation).await,
        Some(Commands::Ollama { operation }) => cmd_ollama(&config, operation).await,
        Some(Commands::OpenaiCompatible { operation }) => {
            cmd_openai_compatible(&config, operation).await
        }
        Some(
            Commands::LlamaCpp { .. }
            | Commands::Project { .. }
            | Commands::Architect(_)
            | Commands::Git(_)
            | Commands::Verify(_)
            | Commands::Run { .. }
            | Commands::AutoPlan { .. },
        ) => {
            unreachable!("handled by the early returns above")
        }
    };
    result.map(|()| std::process::ExitCode::SUCCESS)
}

/// `crustly openai-compatible ...`
async fn cmd_openai_compatible(
    config: &crate::config::Config,
    operation: OpenAICompatibleCommands,
) -> Result<()> {
    use crate::llm::provider::openai_compatible as oc;
    let instances = &config.providers.openai_compatible;
    match operation {
        OpenAICompatibleCommands::List => {
            if instances.is_empty() {
                println!(
                    "No [providers.openai_compatible.<name>] section is configured.\n\
                     See docs/guides/STRATA_GUIDE.md for an example."
                );
                return Ok(());
            }
            for (name, cfg) in instances {
                let endpoint = oc::normalize_chat_endpoint(&cfg.endpoint)
                    .map(|u| u.to_string())
                    .unwrap_or_else(|e| format!("invalid endpoint: {e}"));
                let primary = config.providers.primary.as_deref() == Some(name.as_str());
                println!(
                    "{name}{}{}  {endpoint}  model label: {}",
                    if primary { " (primary)" } else { "" },
                    if cfg.enabled { "" } else { " (disabled)" },
                    cfg.model_label(name)
                );
            }
            Ok(())
        }
        OpenAICompatibleCommands::Doctor {
            name,
            inference,
            vision,
            json,
        } => {
            let name = pick_instance(instances, name)?;
            let cfg = instances
                .get(&name)
                .with_context(|| format!("no [providers.openai_compatible.{name}] section"))?;
            let endpoint = oc::normalize_chat_endpoint(&cfg.endpoint).map_err(|e| {
                anyhow::anyhow!("[providers.openai_compatible.{name}] endpoint: {e}")
            })?;
            let key = oc::resolve_api_key_from_system(&name, cfg);
            let target = oc::DoctorTarget {
                name: name.clone(),
                endpoint,
                key_source: key.as_ref().map(|k| k.source),
                api_key: key.map(oc::ResolvedKey::into_value),
                label: cfg.model_label(&name),
                configured_context: cfg.context_window,
                timeouts: oc::HttpTimeouts::from(&cfg.timeouts),
            };
            let mut diagnosis = oc::diagnose(&target, inference).await;
            if vision && diagnosis.is_ok() {
                crate::llm::provider::vision_probe::run(&target, &mut diagnosis).await;
            }
            if json {
                println!("{}", serde_json::to_string_pretty(&diagnosis.to_json())?);
            } else {
                println!("{diagnosis}");
            }
            if diagnosis.is_ok() {
                Ok(())
            } else {
                anyhow::bail!("{name}: at least one check failed")
            }
        }
        OpenAICompatibleCommands::Metrics { name, json, watch } => {
            use crate::llm::provider::runtime_metrics;
            let name = pick_instance(instances, name)?;
            let cfg = instances
                .get(&name)
                .with_context(|| format!("no [providers.openai_compatible.{name}] section"))?;
            let endpoint = oc::normalize_chat_endpoint(&cfg.endpoint).map_err(|e| {
                anyhow::anyhow!("[providers.openai_compatible.{name}] endpoint: {e}")
            })?;
            let key = oc::resolve_api_key_from_system(&name, cfg).map(oc::ResolvedKey::into_value);
            let timeout = oc::HttpTimeouts::from(&cfg.timeouts)
                .response_headers
                .min(std::time::Duration::from_secs(10));
            loop {
                match runtime_metrics::fetch(&endpoint, key.as_deref(), timeout).await {
                    Ok(metrics) if json => println!("{}", serde_json::to_string(&metrics)?),
                    Ok(metrics) if metrics.is_empty() => {
                        println!("{name}: /metrics answered with no value it recognises")
                    }
                    Ok(metrics) => println!("{metrics}"),
                    Err(e) if watch.is_none() => anyhow::bail!("{name}: {e}"),
                    Err(e) => eprintln!("{name}: {e}"),
                }
                let Some(seconds) = watch else { break };
                tokio::time::sleep(std::time::Duration::from_secs(seconds.max(1))).await;
                if !json {
                    println!();
                }
            }
            Ok(())
        }
    }
}

/// The instance a command names, or the only one configured.
fn pick_instance(
    instances: &std::collections::BTreeMap<String, crate::config::OpenAICompatibleConfig>,
    name: Option<String>,
) -> Result<String> {
    match name {
        Some(name) => Ok(name),
        None if instances.len() == 1 => Ok(instances.keys().next().cloned().unwrap_or_default()),
        None if instances.is_empty() => {
            anyhow::bail!("no [providers.openai_compatible.<name>] section is configured")
        }
        None => anyhow::bail!(
            "several instances are configured ({}); name one",
            instances.keys().cloned().collect::<Vec<_>>().join(", ")
        ),
    }
}

/// Load configuration from file or defaults
async fn load_config(config_path: Option<&str>) -> Result<crate::config::Config> {
    use crate::config::Config;

    let config = if let Some(path) = config_path {
        tracing::info!("Loading configuration from custom path: {}", path);
        Config::load_from_path(path)?
    } else {
        tracing::debug!("Loading default configuration");
        Config::load()?
    };

    // Validate configuration
    config.validate()?;

    for ignored in &config.ignored_keys {
        eprintln!("⚠  {ignored}");
    }
    for warning in crate::llm::agent::profiles::profile_warnings(&config.subagents.profiles) {
        eprintln!("⚠  {warning}");
    }

    Ok(config)
}

/// Initialize configuration file
async fn cmd_init(_config: &crate::config::Config, force: bool) -> Result<()> {
    use crate::config::Config;

    println!("🦀 Crustly Configuration Initialization\n");

    let config_path =
        Config::system_config_path().context("Could not determine config directory")?;

    println!("{}", init_file(&config_path, force)?);
    Ok(())
}

/// Write a default configuration to `path`, and return what to do next.
fn init_file(path: &std::path::Path, force: bool) -> Result<String> {
    if path.exists() && !force {
        anyhow::bail!(
            "Configuration file already exists at: {}\nUse --force to overwrite",
            path.display()
        );
    }
    crate::config::Config::default().save(path)?;
    Ok(format!(
        "✅ Configuration initialized at: {}

📝 Next steps:
   1. Add a provider to the config file, or set its API key in the environment
      (e.g. ANTHROPIC_API_KEY). A local server needs only the file:

      [providers.openai_compatible.local]
      endpoint = \"http://127.0.0.1:8080/v1\"
      default_model = \"your-model\"

   2. Run 'crustly config' to check what is read
   3. Run 'crustly' or 'crustly chat' to start",
        path.display()
    ))
}

/// Show configuration
async fn cmd_config(config: &crate::config::Config, show_secrets: bool) -> Result<()> {
    println!("🦀 Crustly Configuration\n");
    for line in config_file_lines(config) {
        println!("{line}");
    }

    if show_secrets {
        println!("{:#?}", config);
    } else {
        println!("Database: {}", config.database.path.display());
        println!("Log level: {}", config.logging.level);
        println!("\nProviders:");
        for line in provider_lines(&config.providers) {
            println!("{line}");
        }
        println!("\n💡 Use --show-secrets to display API keys");
    }

    Ok(())
}

/// The configuration files that were read, for `crustly config`.
fn config_file_lines(config: &crate::config::Config) -> Vec<String> {
    if config.origin.files.is_empty() {
        let mut lines = vec!["Config files: none found".to_string()];
        if let Some(path) = crate::config::Config::system_config_path() {
            lines.push(format!("  (create {} with `crustly init`)", path.display()));
        }
        return lines;
    }
    let mut lines = vec!["Config files (the last one wins):".to_string()];
    let files = config.origin.files.iter();
    lines.extend(files.map(|path| format!("  - {}", display_path(path))));
    lines
}

/// The configured providers, for `crustly config`. Never shows a key.
fn provider_lines(providers: &crate::config::ProviderConfigs) -> Vec<String> {
    use crate::llm::provider::{openai_compatible as oc, vision::display_endpoint};

    let mut lines = Vec::new();
    let mut add =
        |name: &str, enabled: bool, model: &str, url: Option<String>, key: Option<bool>| {
            let primary = providers.primary.as_deref() == Some(name);
            lines.push(format!(
                "  - {name}: {model}{}{}",
                if primary { " (primary)" } else { "" },
                if enabled { "" } else { " (disabled)" }
            ));
            if let Some(url) = url {
                lines.push(format!("    Base URL: {url}"));
            }
            if let Some(key) = key {
                let state = if key { "[SET]" } else { "[NOT SET]" };
                lines.push(format!("    API Key: {state}"));
            }
        };

    for (name, cfg) in &providers.openai_compatible {
        let url = oc::normalize_chat_endpoint(&cfg.endpoint)
            .map(|url| display_endpoint(url.as_str()))
            .unwrap_or_else(|e| format!("invalid endpoint: {e}"));
        // The key of an endpoint is optional and resolved when it is used.
        let key = providers.key_sources.contains_key(name);
        add(
            name,
            cfg.enabled,
            &cfg.model_label(name),
            Some(url),
            Some(key),
        );
    }
    let builtin = [
        ("anthropic", &providers.anthropic, "claude-sonnet-5-6"),
        ("openai", &providers.openai, "gpt-4"),
        ("gemini", &providers.gemini, "default model"),
        ("azure", &providers.azure, "default model"),
    ];
    for (name, cfg, default_model) in builtin {
        let Some(cfg) = cfg else { continue };
        add(
            name,
            cfg.enabled,
            cfg.default_model.as_deref().unwrap_or(default_model),
            cfg.base_url.as_deref().map(display_endpoint),
            Some(cfg.api_key.is_some()),
        );
    }
    if let Some(cfg) = &providers.qwen {
        add(
            "qwen",
            cfg.enabled,
            cfg.default_model.as_deref().unwrap_or("default model"),
            cfg.base_url.as_deref().map(display_endpoint),
            Some(cfg.api_key.is_some()),
        );
    }
    if let Some(cfg) = &providers.ollama {
        let model = cfg.default_model.as_deref().unwrap_or("default model");
        add(
            "ollama",
            cfg.enabled,
            model,
            Some(display_endpoint(&cfg.host)),
            None,
        );
    }
    if let Some(cfg) = &providers.llama_cpp {
        add("llama_cpp", cfg.enabled, "local .gguf file", None, None);
    }
    if lines.is_empty() {
        lines.push("  none configured".to_string());
    }
    lines
}

/// A path for people to read: Windows verbatim prefixes removed.
fn display_path(path: &std::path::Path) -> String {
    let text = path.to_string_lossy().into_owned();
    text.strip_prefix(r"\\?\")
        .map(str::to_string)
        .unwrap_or(text)
}

/// The lines of `crustly memory status`: what is stored, and how recall,
/// embeddings and extraction are set up. `memories` are the project's and
/// the global ones, archived included; `embedding` is (model, indexed,
/// active) when semantic recall is on.
fn memory_status_lines(
    config: &crate::config::Config,
    project: &crate::memory::project::ProjectIdentity,
    memories: &[crate::memory::model::Memory],
    embedding: Option<(String, i64, i64)>,
) -> Vec<String> {
    use crate::memory::model::{MemoryScope, MemorySource, MemoryStatus};
    let count = |f: &dyn Fn(&crate::memory::model::Memory) -> bool| {
        memories.iter().filter(|m| f(m)).count()
    };
    let active = |m: &crate::memory::model::Memory| m.status == MemoryStatus::Active;
    let global = count(&|m| active(m) && matches!(m.scope, MemoryScope::Global));
    let here = count(&|m| active(m) && matches!(m.scope, MemoryScope::Project(_)));
    let pending = count(&|m| m.status == MemoryStatus::Pending);
    let history = count(&|m| matches!(m.status, MemoryStatus::Superseded | MemoryStatus::Archived));

    let mut lines = vec![
        "Crustly memory".to_string(),
        format!(
            "  Long-term memory:  {}",
            if config.memory.long_term { "on" } else { "off" }
        ),
        format!("  Database:          {}", config.database.path.display()),
        format!(
            "  Project:           {} ({}), id {}",
            project.name,
            display_path(&project.root),
            &project.id[..8]
        ),
        format!(
            "  Memories:          {global} global, {here} in this project ({history} superseded or archived)"
        ),
        format!(
            "  Recall:            {}, up to {} tokens",
            if embedding.is_some() {
                "keyword and semantic"
            } else {
                "keyword"
            },
            config.memory.recall_max_tokens
        ),
        match &embedding {
            Some((model, indexed, active)) => {
                format!("  Embeddings:        {model}, {indexed} of {active} memories indexed")
            }
            None => "  Embeddings:        off (keyword recall only)".to_string(),
        },
    ];
    let extraction = &config.memory.extraction;
    if extraction.enabled {
        let model = if extraction.model.is_empty() {
            "the chat model".to_string()
        } else {
            extraction.model.clone()
        };
        let since = chrono::Utc::now() - chrono::Duration::days(30);
        let recent = count(&|m| m.source == MemorySource::Extracted && m.created_at >= since);
        lines.push(format!(
            "  Extraction:        on, every {} user messages, with {model}{}",
            extraction.every_n_user_messages,
            if extraction.review { ", review on" } else { "" }
        ));
        lines.push(format!(
            "                     {recent} extracted in the last 30 days, {pending} waiting for review"
        ));
    } else {
        lines.push("  Extraction:        off".to_string());
    }
    lines
}

/// One line per memory: id, scope, category, status, and the text.
fn memory_line(memory: &crate::memory::model::Memory) -> String {
    use crate::memory::model::MemoryScope;
    let scope = match memory.scope {
        MemoryScope::Global => "global",
        MemoryScope::Project(_) => "project",
    };
    format!(
        "{}  {:<7} {:<10} {:<10} {}",
        &memory.id.simple().to_string()[..8],
        scope,
        memory.category.as_str(),
        memory.status.as_str(),
        memory.content
    )
}

/// Parse a scope flag: project, global or all.
fn parse_scope(text: &str) -> Result<crate::memory::SearchScope> {
    use crate::memory::SearchScope;
    match text {
        "all" => Ok(SearchScope::All),
        "global" => Ok(SearchScope::Global),
        "project" => Ok(SearchScope::Project),
        other => anyhow::bail!("scope must be project, global or all, not {other}"),
    }
}

/// The one memory an id prefix names. Ambiguous and unknown prefixes are
/// errors that list what matched, never a guess.
async fn resolve_memory(
    store: &crate::memory::MemoryStore,
    prefix: &str,
) -> Result<crate::memory::model::Memory> {
    let mut matches = store.find(prefix).await?;
    match matches.len() {
        0 => anyhow::bail!("no memory with id {prefix}"),
        1 => Ok(matches.remove(0)),
        _ => {
            let lines: Vec<String> = matches.iter().map(memory_line).collect();
            anyhow::bail!(
                "the id {prefix} matches {} memories; use a longer prefix:\n{}",
                matches.len(),
                lines.join("\n")
            )
        }
    }
}

/// Ask the user to type `yes`; anything else cancels.
fn confirm(question: &str) -> Result<bool> {
    use std::io::{self, Write};
    print!("{question} Type 'yes' to confirm: ");
    io::stdout().flush()?;
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    Ok(input.trim().eq_ignore_ascii_case("yes"))
}

/// `crustly memory ...`: inspect and manage long-term memory.
async fn cmd_memory(config: &crate::config::Config, operation: MemoryCommands) -> Result<()> {
    use crate::memory::model::{
        MemoryCategory, MemoryScope, MemorySource, MemoryStatus, NewMemory, SaveOutcome,
    };
    use crate::memory::{project::identify, transfer, SearchScope};

    let db = crate::db::Database::connect(&config.database.path)
        .await
        .context("Failed to connect to database")?;
    db.run_migrations().await?;
    let store = build_memory_store(db.pool(), config, false, None);
    let cwd = std::env::current_dir()?;
    let project = identify(&cwd);
    store.register_project(&project).await?;
    // The commands that anchor memories or check anchors wait for okf-mcp
    // (about a second); the others never start it.
    if matches!(
        operation,
        MemoryCommands::Status
            | MemoryCommands::Add { .. }
            | MemoryCommands::Anchors { .. }
            | MemoryCommands::Consolidate { .. }
    ) {
        store.start_code_knowledge().await;
    }

    match operation {
        MemoryCommands::Status => {
            let memories = store.list(&project, true).await?;
            let embedding = store.embedding_status().await?;
            for line in memory_status_lines(config, &project, &memories, embedding) {
                println!("{line}");
            }
            for old in store.moved_projects(&project).await? {
                println!("  Moved project?     {}", old.suggestion());
            }
            println!("  Code knowledge:    {}", store.code_knowledge_status());
            if let Some(code) = store.code_knowledge() {
                if code.is_ready() && code.bundle_is_older_than_sources(&project.root) {
                    println!(
                        "                     the bundle is older than the source: run `okf-rs generate` (or `okf-rs watch`)"
                    );
                }
                let drifted = store.drifted(&project).await?;
                if !drifted.is_empty() {
                    println!(
                        "                     {} memories refer to code that was removed or renamed (crustly memory consolidate)",
                        drifted.len()
                    );
                }
            }
        }
        MemoryCommands::List {
            scope,
            category,
            archived,
            json,
        } => {
            let wanted = parse_scope(&scope)?;
            let category = category.map(|c| c.parse::<MemoryCategory>()).transpose()?;
            let memories: Vec<_> = store
                .list(&project, archived)
                .await?
                .into_iter()
                .filter(|m| match wanted {
                    SearchScope::All => true,
                    SearchScope::Global => matches!(m.scope, MemoryScope::Global),
                    SearchScope::Project => matches!(m.scope, MemoryScope::Project(_)),
                })
                .filter(|m| category.is_none_or(|c| m.category == c))
                .collect();
            if json {
                let rows: Vec<serde_json::Value> = memories
                    .iter()
                    .map(|m| {
                        serde_json::json!({
                            "id": m.id.to_string(),
                            "scope": if matches!(m.scope, MemoryScope::Global) { "global" } else { "project" },
                            "category": m.category.as_str(),
                            "status": m.status.as_str(),
                            "importance": m.importance,
                            "content": m.content,
                        })
                    })
                    .collect();
                println!("{}", serde_json::to_string_pretty(&rows)?);
            } else if memories.is_empty() {
                println!("No memories.");
            } else {
                for memory in &memories {
                    println!("{}", memory_line(memory));
                }
            }
        }
        MemoryCommands::Show { id } => {
            let memory = resolve_memory(&store, &id).await?;
            let scope = match &memory.scope {
                MemoryScope::Global => "global".to_string(),
                MemoryScope::Project(p) => format!("project {}", &p[..8.min(p.len())]),
            };
            println!("ID:          {}", memory.id);
            println!("Scope:       {scope}");
            println!("Category:    {}", memory.category.as_str());
            println!("Importance:  {}/5", memory.importance);
            println!("Status:      {}", memory.status.as_str());
            println!("Source:      {:?}", memory.source);
            println!(
                "Created:     {}",
                memory.created_at.format("%Y-%m-%d %H:%M")
            );
            println!(
                "Updated:     {}",
                memory.updated_at.format("%Y-%m-%d %H:%M")
            );
            println!("Recalled:    {} times", memory.recall_count);
            for (concept, _) in store.anchors(memory.id).await? {
                println!("Anchored to: {concept}");
            }
            println!("\n{}", memory.content);
            let events = store.events(memory.id).await?;
            if !events.is_empty() {
                println!("\nHistory:");
                for (event, actor, at) in events {
                    println!("  {}  {event} by {actor}", at.format("%Y-%m-%d %H:%M"));
                }
            }
        }
        MemoryCommands::Search {
            query,
            scope,
            limit,
        } => {
            let found = store
                .search(&project, &query, parse_scope(&scope)?, None, limit)
                .await?;
            if found.is_empty() {
                println!("No memories match '{query}'.");
            } else {
                for memory in &found {
                    println!("{}", memory_line(memory));
                }
            }
        }
        MemoryCommands::Add {
            text,
            global,
            category,
            importance,
            expires,
            paths,
            anchors,
        } => {
            let scope = if global {
                MemoryScope::Global
            } else {
                MemoryScope::Project(project.id.clone())
            };
            let category = match category {
                Some(text) => text.parse::<MemoryCategory>()?,
                None if global => MemoryCategory::Preference,
                None => MemoryCategory::Fact,
            };
            let expires_at = match expires {
                None => None,
                Some(days) if (1..=365).contains(&days) => {
                    Some(chrono::Utc::now() + chrono::Duration::days(days))
                }
                Some(_) => anyhow::bail!("--expires must be between 1 and 365 days"),
            };
            match store
                .save(NewMemory {
                    content: text,
                    scope,
                    category,
                    source: MemorySource::User,
                    importance,
                    replaces: None,
                    session_id: None,
                    expires_at,
                })
                .await?
            {
                SaveOutcome::Created(id) => {
                    if !paths.is_empty() {
                        if let Err(reason) = store.add_paths(id, &paths).await? {
                            anyhow::bail!("saved, but the paths were refused: {reason}");
                        }
                    }
                    if !anchors.is_empty() {
                        if let Err(reason) = store.set_anchors(id, &anchors).await? {
                            anyhow::bail!("saved, but the anchors were refused: {reason}");
                        }
                    }
                    println!("Saved [m:{}]", &id.simple().to_string()[..8]);
                    let anchored = store.anchors(id).await?;
                    if !anchored.is_empty() {
                        let names: Vec<&str> = anchored.iter().map(|(c, _)| c.as_str()).collect();
                        println!("Anchored to {}", names.join(", "));
                    }
                }
                SaveOutcome::Duplicate(id) => {
                    println!("Already remembered [m:{}]", &id.simple().to_string()[..8])
                }
                SaveOutcome::Rejected(reason) => anyhow::bail!("not saved: {reason}"),
            }
        }
        MemoryCommands::Edit { id, text } => {
            let memory = resolve_memory(&store, &id).await?;
            match store.edit(memory.id, &text, "user").await? {
                Ok(()) => println!("Updated [m:{}]", &memory.id.simple().to_string()[..8]),
                Err(reason) => anyhow::bail!("not changed: {reason}"),
            }
        }
        MemoryCommands::Promote { id } => {
            let memory = resolve_memory(&store, &id).await?;
            match store.promote(memory.id).await? {
                Ok(()) => println!(
                    "Now a global memory [m:{}]",
                    &memory.id.simple().to_string()[..8]
                ),
                Err(reason) => anyhow::bail!("not promoted: {reason}"),
            }
        }
        MemoryCommands::Forget {
            ids,
            project: this_project,
            global,
            all,
            yes,
        } => {
            let bulk = this_project || global || all;
            if bulk == !ids.is_empty() {
                anyhow::bail!("give memory ids, or one of --project, --global, --all");
            }
            let victims: Vec<crate::memory::model::Memory> = if bulk {
                // --all means every memory in the database, whichever project
                // it belongs to; the other flags stay within this project.
                let candidates = if all {
                    store.all().await?
                } else {
                    store.list(&project, true).await?
                };
                candidates
                    .into_iter()
                    .filter(|m| {
                        all || (global && matches!(m.scope, MemoryScope::Global))
                            || (this_project && matches!(m.scope, MemoryScope::Project(_)))
                    })
                    .collect()
            } else {
                let mut found = Vec::new();
                for id in &ids {
                    found.push(resolve_memory(&store, id).await?);
                }
                found
            };
            if victims.is_empty() {
                println!("Nothing to forget.");
                return Ok(());
            }
            if !yes && (bulk || victims.len() > 1) {
                println!("This deletes {} memories for good:", victims.len());
                for memory in &victims {
                    println!("{}", memory_line(memory));
                }
                if !confirm("")? {
                    println!("Cancelled - nothing was deleted");
                    return Ok(());
                }
            }
            for memory in &victims {
                store.forget(memory.id, "user").await?;
            }
            println!(
                "Forgot {} memor{}",
                victims.len(),
                if victims.len() == 1 { "y" } else { "ies" }
            );
        }
        MemoryCommands::Export { file, scope } => {
            let scope = match parse_scope(&scope)? {
                SearchScope::All => transfer::ExportScope::All,
                SearchScope::Global => transfer::ExportScope::Global,
                SearchScope::Project => transfer::ExportScope::Project,
            };
            let export = transfer::export(&store, scope).await?;
            std::fs::write(&file, serde_json::to_string_pretty(&export)?)?;
            println!(
                "Exported {} memories to {}. The file is plain text: keep it private.",
                export.memories.len(),
                file.display()
            );
        }
        MemoryCommands::Import { file, from_notes } => {
            if from_notes {
                let notes = cwd.join(".crustly").join("memory.md");
                let stamp = transfer::backup_stamp(chrono::Utc::now());
                let (report, backup) =
                    transfer::import_from_notes(&store, &project, &notes, &stamp).await?;
                println!(
                    "Moved {} bullets from {}: {} saved, {} already remembered, {} kept in the file.",
                    report.created + report.duplicates + report.rejected.len(),
                    notes.display(),
                    report.created,
                    report.duplicates,
                    report.rejected.len()
                );
                for reason in &report.rejected {
                    println!("  kept: {reason}");
                }
                match backup {
                    Some(path) => println!("Backup written to {}", path.display()),
                    None => println!("Nothing to import."),
                }
            } else {
                let Some(file) = file else {
                    anyhow::bail!("give a file to import, or --from-notes");
                };
                let parsed: transfer::ExportFile =
                    serde_json::from_str(&std::fs::read_to_string(&file)?)
                        .context("the file is not a Crustly memory export")?;
                let report = transfer::import(&store, &parsed).await?;
                println!(
                    "Imported: {} created, {} already remembered, {} skipped, {} rejected.",
                    report.created,
                    report.duplicates,
                    report.skipped,
                    report.rejected.len()
                );
                for reason in &report.rejected {
                    println!("  rejected: {reason}");
                }
            }
        }
        MemoryCommands::Projects => {
            let projects = store.projects().await?;
            if projects.is_empty() {
                println!("No projects yet.");
            }
            for (id, root, name, count) in projects {
                println!(
                    "{}  {:<20} {:>4} memories  {}",
                    &id[..8.min(id.len())],
                    name,
                    count,
                    display_path(std::path::Path::new(&root))
                );
            }
        }
        MemoryCommands::Consolidate { yes } => {
            // Lessons are written by the extraction model, so the provider is
            // built only when they can be: on apply, with extraction on.
            let with_provider;
            let store = if yes && config.memory.extraction.enabled {
                match crate::llm::provider::create_provider(config) {
                    Ok(provider) => {
                        with_provider =
                            build_memory_store(db.pool(), config, false, Some(&provider));
                        &with_provider
                    }
                    Err(err) => {
                        eprintln!("No lessons this time: the provider is not available ({err:#}).");
                        &store
                    }
                }
            } else {
                &store
            };
            let report = store.consolidate(&project, yes).await?;
            let verb = if yes { "Changed" } else { "Would change" };
            println!("{verb}: {} expired, {} old episodes archived, {} duplicates merged, {} lessons written.",
                report.expired,
                report.episodes_archived,
                report.merged,
                report.lessons_written
            );
            if yes && !config.memory.extraction.enabled {
                println!("Lessons from episodes need [memory.extraction] enabled = true.");
            }
            for (superseded, kept, score) in &report.merge_candidates {
                println!(
                    "  near-duplicate ({score:.2}): {} [m:{}] is superseded by {} [m:{}]",
                    superseded.content,
                    &superseded.id.simple().to_string()[..8],
                    kept.content,
                    &kept.id.simple().to_string()[..8]
                );
            }
            if !report.conflicts.is_empty() {
                println!("May contradict each other (edit or forget the wrong one):");
                for (user, newer, score) in &report.conflicts {
                    println!("  similarity {score:.2}");
                    println!("{}", memory_line(user));
                    println!("{}", memory_line(newer));
                }
            }
            if !report.stale.is_empty() {
                println!("Not used for a year (keep them or forget them yourself):");
                for memory in &report.stale {
                    println!("{}", memory_line(memory));
                }
            }
            // Drift (§23.4): listed for review, never changed here.
            let drifted = store.drifted(&project).await?;
            if !drifted.is_empty() {
                println!("The code they refer to was removed or renamed (re-anchor, keep, archive or forget them):");
                for drift in &drifted {
                    println!("{}", memory_line(&drift.memory));
                    let hint = drift
                        .closest
                        .as_ref()
                        .map(|c| {
                            format!(
                                "; closest now: {c} (crustly memory anchors {} --set {c})",
                                &drift.memory.id.simple().to_string()[..8]
                            )
                        })
                        .unwrap_or_default();
                    println!("      was {}{hint}", drift.concept);
                }
            }
            if !yes {
                println!("Run with --yes to apply.");
            }
        }
        MemoryCommands::Review => {
            let pending = store.pending(&project).await?;
            if pending.is_empty() {
                println!("Nothing waiting for review.");
            }
            for memory in &pending {
                println!("{}", memory_line(memory));
            }
            if !pending.is_empty() {
                println!("\nApprove with `crustly memory approve <id>`, reject with `crustly memory reject <id>`.");
            }
        }
        MemoryCommands::Approve { id } => {
            let memory = resolve_memory(&store, &id).await?;
            match store.approve(memory.id).await? {
                Ok(()) => println!("Approved [m:{}]", &memory.id.simple().to_string()[..8]),
                Err(reason) => anyhow::bail!("not approved: {reason}"),
            }
        }
        MemoryCommands::Reject { id } => {
            let memory = resolve_memory(&store, &id).await?;
            let short = &memory.id.simple().to_string()[..8];
            // Rejecting deletes without asking, so it only applies to memories
            // waiting for review; `forget` asks first.
            if memory.status != MemoryStatus::Pending {
                anyhow::bail!(
                    "[m:{short}] is not waiting for review; use `crustly memory forget {short}` to delete it"
                );
            }
            store.forget(memory.id, "user").await?;
            println!("Rejected [m:{short}]");
        }
        MemoryCommands::Anchors {
            id,
            set,
            clear,
            auto,
        } => {
            let memory = resolve_memory(&store, &id).await?;
            let short = &memory.id.simple().to_string()[..8];
            if clear {
                store
                    .set_anchors(memory.id, &[])
                    .await?
                    .map_err(anyhow::Error::msg)?;
            } else if !set.is_empty() {
                store
                    .set_anchors(memory.id, &set)
                    .await?
                    .map_err(anyhow::Error::msg)?;
            } else if auto {
                if store.code_knowledge().is_none_or(|c| !c.is_ready()) {
                    anyhow::bail!("code knowledge is {}", store.code_knowledge_status());
                }
                if store.anchor_automatically(memory.id).await?.is_empty() {
                    println!("[m:{short}] names no function or type found in the bundle; anchors unchanged.");
                }
            }
            let anchors = store.anchors(memory.id).await?;
            if anchors.is_empty() {
                println!("[m:{short}] is not anchored to code.");
            }
            for (concept, at) in anchors {
                let location = match store.code_knowledge() {
                    Some(code) => code.location(&concept).await,
                    None => None,
                };
                let location = location.map(|l| format!("  {l}")).unwrap_or_default();
                println!(
                    "[m:{short}] {concept}{location}  (anchored {})",
                    at.format("%Y-%m-%d")
                );
            }
        }
        MemoryCommands::Reindex { prune } => {
            let (embedded, pruned) = store.reindex(prune).await?;
            println!("Embedded {embedded} memories.");
            if prune {
                println!("Removed {pruned} vectors from other models.");
            }
        }
        MemoryCommands::RelinkProject { old } => {
            let projects = store.projects().await?;
            let matches: Vec<&(String, String, String, i64)> = projects
                .iter()
                .filter(|(id, ..)| id.starts_with(&old))
                .collect();
            let old_id = match matches.len() {
                1 => matches[0].0.clone(),
                0 => anyhow::bail!("no project with id {old}"),
                _ => anyhow::bail!("the id {old} matches more than one project"),
            };
            let moved = store.relink(&old_id, &project).await?;
            println!("Moved {moved} memories to {}", project.name);
        }
    }
    Ok(())
}

/// Delete every session, message and tracked file, then the stored images
/// their rows named.
async fn clear_database(pool: &crate::db::Pool) -> Result<()> {
    use crate::db::repository::{AttachmentRepository, Doomed};

    let files = AttachmentRepository::new(pool.clone())
        .delete_owners(Doomed::Everything)
        .await?;
    if let Some(store) = crate::attachments::AttachmentStore::for_pool(pool) {
        // Waited for: the process ends right after this command.
        tokio::task::spawn_blocking(move || store.delete(&files)).await?;
    }
    Ok(())
}

/// Database operations
async fn cmd_db(config: &crate::config::Config, operation: DbCommands) -> Result<()> {
    use crate::db::Database;

    match operation {
        DbCommands::Init => {
            println!("🗄️  Initializing database...");
            let db = Database::connect(&config.database.path).await?;
            db.run_migrations().await?;
            println!(
                "✅ Database initialized at: {}",
                config.database.path.display()
            );
            Ok(())
        }
        DbCommands::Stats => {
            println!("📊 Database Statistics\n");
            let db = Database::connect(&config.database.path).await?;

            // Get counts using raw SQL for simplicity
            let session_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sessions")
                .fetch_one(db.pool())
                .await?;

            let message_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages")
                .fetch_one(db.pool())
                .await?;

            let file_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM files")
                .fetch_one(db.pool())
                .await?;

            println!("Sessions: {}", session_count);
            println!("Messages: {}", message_count);
            println!("Files: {}", file_count);

            Ok(())
        }
        DbCommands::Clear { force } => {
            let db = Database::connect(&config.database.path).await?;

            // Get counts before clearing
            let session_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sessions")
                .fetch_one(db.pool())
                .await?;

            let message_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages")
                .fetch_one(db.pool())
                .await?;

            let file_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM files")
                .fetch_one(db.pool())
                .await?;

            if session_count == 0 && message_count == 0 && file_count == 0 {
                println!("✨ Database is already empty");
                return Ok(());
            }

            println!("⚠️  WARNING: This will permanently delete ALL data:\n");
            println!("   • {} sessions", session_count);
            println!("   • {} messages", message_count);
            println!("   • {} files", file_count);
            println!();

            // Confirmation prompt
            if !force {
                use std::io::{self, Write};
                print!("Type 'yes' to confirm deletion: ");
                io::stdout().flush()?;

                let mut input = String::new();
                io::stdin().read_line(&mut input)?;

                if input.trim().to_lowercase() != "yes" {
                    println!("❌ Cancelled - no data was deleted");
                    return Ok(());
                }
            }

            // Clear all tables
            println!("\n🗑️  Clearing database...");

            clear_database(db.pool()).await?;

            println!(
                "✅ Successfully cleared {} sessions, {} messages, and {} files",
                session_count, message_count, file_count
            );

            Ok(())
        }
    }
}

/// Build the tool registry with the full set of built-in tools available to
/// the interactive chat agent (MCP servers are registered separately, since
/// that requires network I/O and per-server config - see
/// `connect_configured_mcp_servers`).
pub(crate) fn build_tool_registry(
    config: &crate::config::Config,
    memory: Option<Arc<crate::memory::MemoryStore>>,
) -> crate::llm::tools::registry::ToolRegistry {
    use crate::llm::tools::{
        agent::AgentTool, apply_patch::ApplyPatchTool, ask_user::AskUserTool, bash::BashTool,
        code_exec::CodeExecTool, context::ContextTool, doc_parser::DocParserTool, edit::EditTool,
        glob::GlobTool, grep::GrepTool, http::HttpClientTool, ls::LsTool,
        notebook::NotebookEditTool, plan_tool::PlanTool, powershell::PowerShellTool,
        read::ReadTool, registry::ToolRegistry, save_memory::SaveMemoryTool, skill::SkillTool,
        task::TaskTool, todo_write::TodoWriteTool, web_fetch::WebFetchTool,
        web_search::WebSearchTool, write::WriteTool,
    };

    let mut tool_registry = ToolRegistry::new();
    // Phase 1: Essential file operations
    tool_registry.register(Arc::new(ReadTool));
    tool_registry.register(Arc::new(WriteTool));
    tool_registry.register(Arc::new(EditTool));
    tool_registry.register(Arc::new(ApplyPatchTool));
    if !config.tools.shell.is_powershell() {
        tool_registry.register(Arc::new(BashTool));
    }
    tool_registry.register(Arc::new(LsTool));
    tool_registry.register(Arc::new(GlobTool));
    tool_registry.register(Arc::new(GrepTool));
    // Offered in Ask mode and to the `reviewer` profile only.
    tool_registry.register(Arc::new(crate::llm::tools::git_inspect::GitInspectTool));
    // Ask mode only.
    tool_registry.register(Arc::new(
        crate::llm::tools::read_diagnostics::ReadDiagnosticsTool,
    ));
    // Phase 2: Advanced features
    tool_registry.register(Arc::new(WebSearchTool));
    tool_registry.register(Arc::new(CodeExecTool));
    tool_registry.register(Arc::new(NotebookEditTool));
    tool_registry.register(Arc::new(DocParserTool));
    // Phase 3: Workflow & integration
    tool_registry.register(Arc::new(TaskTool));
    tool_registry.register(Arc::new(ContextTool));
    if project::map_unavailable(config).is_none()
        && config.repo_map.focus != crate::config::MapFocus::Off
    {
        tool_registry.register(Arc::new(crate::llm::tools::repo_map::RepoMapTool::new(
            config.map_inventory(),
            config.repo_map.include_tests,
        )));
    }
    if let Some(store) = memory.clone() {
        tool_registry.register(Arc::new(
            crate::llm::tools::search_memory::SearchMemoryTool::new(store.clone()),
        ));
        tool_registry.register(Arc::new(
            crate::llm::tools::forget_memory::ForgetMemoryTool::new(store.clone()),
        ));
    }
    tool_registry.register(Arc::new(SaveMemoryTool::new(memory)));
    tool_registry.register(Arc::new(HttpClientTool));
    tool_registry.register(Arc::new(PlanTool));
    // Phase 4: Claw Code parity
    tool_registry.register(Arc::new(WebFetchTool));
    tool_registry.register(Arc::new(TodoWriteTool));
    tool_registry.register(Arc::new(AskUserTool));
    tool_registry.register(Arc::new(SkillTool));
    tool_registry.register(Arc::new(AgentTool));
    tool_registry.register(Arc::new(PowerShellTool));

    tool_registry
}

/// Connect to every configured MCP server (`[[mcp.servers]]`) and register
/// their tools. Fixes a real gap: config.mcp.servers was previously parsed
/// but never consumed anywhere, so configured servers had zero runtime
/// effect. Failures are caught per-server (recorded in the status snapshot
/// for the TUI's `/mcp` view) rather than aborting startup - one broken MCP
/// server shouldn't block the whole TUI.
/// The MCP server name okf-mcp's tools are offered under (`expose_tools`).
const OKF_SERVER_NAME: &str = "okf";

/// Their schemas cost about 1,300 tokens.
const OKF_EXPOSURE: crate::config::McpExpose = crate::config::McpExpose::FullProfile;

/// Whether okf-mcp's tools are offered to the model: `expose_tools` is on,
/// code knowledge is not off, and no configured server already uses the
/// name.
fn okf_tools_exposed(config: &crate::config::Config) -> bool {
    let code = &config.memory.code_knowledge;
    config.memory.long_term
        && code.expose_tools
        && code.enabled != "off"
        && !config.mcp.servers.iter().any(|s| s.name == OKF_SERVER_NAME)
}

/// The startup warning for a name in `read_only_tools` no tool has.
pub(crate) fn unknown_read_only_tool(server: &str, tool: &str) -> String {
    format!("MCP server '{server}' has no tool '{tool}' (listed in its read_only_tools)")
}

async fn connect_configured_mcp_servers(
    tool_registry: &mut crate::llm::tools::registry::ToolRegistry,
    config: &crate::config::Config,
) -> Vec<crate::mcp::McpServerStatus> {
    let mut servers = config.mcp.servers.clone();
    // okf-mcp for the model (`expose_tools`), when the project has a bundle.
    if okf_tools_exposed(config) {
        let root =
            crate::memory::project::identify(&std::env::current_dir().unwrap_or_default()).root;
        if crate::memory::code_knowledge::bundle_dir(&root).is_some() {
            servers.push(crate::config::McpServerConfig {
                name: OKF_SERVER_NAME.to_string(),
                command: config.memory.code_knowledge.command.clone(),
                args: vec![root.to_string_lossy().into_owned()],
                expose: OKF_EXPOSURE,
                read_only_tools: Vec::new(),
            });
        }
    }
    let mut mcp_status = Vec::new();
    for server in &servers {
        mcp_status.push(tool_registry.connect_mcp_server(server).await);
    }
    mcp_status
}

/// Build the callback that asks the user, through the TUI's event channel,
/// about a tool call that needs an answer. It only asks: whether a call needs
/// one is decided before, from what the request was started for, the Auto
/// Mode and `[security]` (see `llm::agent::authorization`).
pub(crate) fn build_approval_callback(
    event_sender: tokio::sync::mpsc::UnboundedSender<crate::tui::events::TuiEvent>,
) -> crate::llm::agent::ApprovalCallback {
    Arc::new(move |tool_info| {
        let sender = event_sender.clone();
        Box::pin(async move {
            use crate::tui::events::{ToolApprovalRequest, TuiEvent};
            use tokio::sync::mpsc;

            // Create response channel
            let (response_tx, mut response_rx) = mpsc::unbounded_channel();

            // Create approval request
            let request = ToolApprovalRequest {
                request_id: uuid::Uuid::new_v4(),
                requester: tool_info.requester,
                tool_name: tool_info.tool_name,
                tool_description: tool_info.tool_description,
                tool_input: tool_info.tool_input,
                preview: tool_info.preview,
                diff: None,
                outside_proposal: tool_info.outside_proposal,
                warning: tool_info.warning,
                capabilities: tool_info.capabilities,
                response_tx,
            };

            // Send to TUI
            sender
                .send(TuiEvent::ToolApprovalRequested(request))
                .map_err(|e| {
                    crate::llm::agent::AgentError::Internal(format!(
                        "Failed to send approval request: {}",
                        e
                    ))
                })?;

            // Wait for response
            let response = response_rx.recv().await.ok_or_else(|| {
                crate::llm::agent::AgentError::Internal(
                    "Approval response channel closed".to_string(),
                )
            })?;

            Ok(response.approved)
        })
    })
}

/// Start interactive chat session
async fn cmd_chat(
    config: &crate::config::Config,
    _session_id: Option<String>,
    mode: Option<ChatMode>,
) -> Result<()> {
    use crate::{db::Database, llm::agent::AgentService, services::ServiceContext, tui};

    println!("🦀 Starting Crustly AI Assistant...\n");

    // Initialize database
    tracing::info!("Connecting to database: {}", config.database.path.display());
    let db = Database::connect(&config.database.path)
        .await
        .context("Failed to connect to database")?;

    // Run migrations
    db.run_migrations()
        .await
        .context("Failed to run database migrations")?;

    // Select provider based on configuration using factory
    let provider = crate::llm::provider::create_provider(config)?;

    // Create tool registry
    tracing::debug!("Setting up tool registry");
    let memory = memory_store(db.pool(), config, &provider);
    let mut tool_registry = build_tool_registry(config, memory.clone());
    let mcp_status = connect_configured_mcp_servers(&mut tool_registry, config).await;

    // Create service context
    let service_context = ServiceContext::new(db.pool().clone());
    clean_attachments(&service_context);

    // Get working directory
    let working_directory = std::env::current_dir().unwrap_or_default();

    // Create agent service with system prompt and working directory
    let agent_service = Arc::new(configure_agent_loop(
        AgentService::new(provider.clone(), service_context.clone())
            .with_memory(memory.clone())
            .with_system_prompt(prompt_for_shell(SYSTEM_PROMPT, config))
            .with_working_directory(working_directory.clone()),
        config,
    ));

    // Create TUI app first (so we can get the event sender)
    tracing::debug!("Creating TUI app");
    let mut app = tui::App::new(agent_service, service_context.clone());
    app.set_ollama_host(ollama_host(config));
    app.set_memory(memory.clone());
    app.set_config(Arc::new(config.clone()));
    app.set_user_config(crate::config::Config::system_config_path());
    // Hand the [providers.ollama] section to the TUI so the Ctrl+W model
    // switch rebuilds providers with the SAME settings as startup (per-model
    // num_ctx/sampling, keep_alive) instead of a bare unconfigured provider.
    if let Some(ollama_cfg) = &config.providers.ollama {
        app.set_ollama_config(ollama_cfg.clone());
    }
    app.set_llama_cpp_models_dir(config.providers.llama_cpp_models_dir());
    app.set_llama_cpp_discovery_sources(
        config.providers.llama_cpp_extra_model_paths(),
        config.providers.llama_cpp_ollama_models_dir(),
    );
    // Hand the [providers.llama_cpp] section to the TUI for the same reason
    // as ollama_config above: the Ctrl+G model switch needs the same
    // n_gpu_layers/n_ctx/sampling settings as the one built at startup, and
    // the Model Info panel needs it to show GPU-layers/quantization.
    if let Some(llama_cpp_cfg) = &config.providers.llama_cpp {
        app.set_llama_cpp_config(llama_cpp_cfg.clone());
    }
    app.set_mcp_status(mcp_status);
    app.set_start_mode(mode);

    // Get event sender from app
    let event_sender = app.event_sender();

    // Shared Auto Mode level (Interactive/AutoPlan/FullAuto), seeded from
    // config and toggled at runtime by the TUI's Shift+Tab handler
    // (App::cycle_auto_mode). The agent reads it for every tool call, so
    // toggling it in the TUI takes effect on the very next one.
    let auto_mode = Arc::new(std::sync::Mutex::new(config.plan_mode.mode.clone()));
    app.set_auto_mode_state(auto_mode.clone());

    // Create approval callback that sends requests to TUI
    let sender = event_sender.clone();
    let approval_callback = build_approval_callback(event_sender);

    // Install the [security] policy chain (deny_tools/deny_paths/allow_bash).
    // Without this the whole section is inert: nothing is denied, and nothing
    // is trusted, so every bash call re-prompts.
    tool_registry.set_policy(config.security.to_policy().into());

    // Create agent service with approval callback
    tracing::debug!("Creating agent service with approval callback");
    let agent_service = Arc::new(configure_agent(
        AgentService::new(provider.clone(), service_context.clone())
            .with_memory(memory.clone())
            .with_system_prompt(prompt_for_shell(SYSTEM_PROMPT, config))
            .with_tool_registry(Arc::new(tool_registry))
            .with_approval_callback(Some(approval_callback))
            .with_auto_mode(Some(auto_mode))
            .with_check_trust(Some(tui::verify::trust_callback(sender.clone())), false)
            .with_verification_watcher(Arc::new(tui::verify::Progress(sender)))
            .with_working_directory(working_directory),
        config,
    )?);

    // Update app with the configured agent service (preserve event channels!)
    app.set_agent_service(agent_service);

    // Run TUI
    tracing::debug!("Launching TUI");
    tui::run(app).await.context("TUI error")?;

    println!("\n👋 Goodbye!");

    Ok(())
}

/// Delete, in the background, image files that no message refers to.
fn clean_attachments(context: &crate::services::ServiceContext) {
    if let Some(store) = context.attachments.clone() {
        tokio::spawn(store.clean(context.pool()));
    }
}

/// Copy the images of `crustly run --image` into the store. All or none: a
/// run about two screenshots should not go on with one.
async fn attach_images(
    config: &crate::config::Config,
    context: &crate::services::ServiceContext,
    session: uuid::Uuid,
    images: &[std::path::PathBuf],
) -> Result<Vec<crate::attachments::PendingAttachment>> {
    use crate::attachments::AttachError;
    if images.is_empty() {
        return Ok(Vec::new());
    }
    let most = config.attachments.images_per_message();
    anyhow::ensure!(
        images.len() <= most,
        "a message holds at most {most} images ([attachments] max_images_per_message)"
    );
    let store = context.attachments.clone().ok_or(AttachError::NoStorage)?;
    let images = images.to_vec();
    let attached = tokio::task::spawn_blocking(move || {
        let mut attached = Vec::new();
        for (number, path) in (1..).zip(&images) {
            match store.ingest(session, number, path) {
                Ok(image) => attached.push(image),
                Err(e) => {
                    attached.iter().for_each(|image| store.discard(image));
                    return Err(e);
                }
            }
        }
        Ok(attached)
    })
    .await??;
    // On stderr, so that --format json stays clean.
    for image in &attached {
        eprintln!("{}", image.reference.display());
        if let Some(notice) = &image.notice {
            eprintln!("   {notice}");
        }
    }
    Ok(attached)
}

fn discard_images(
    context: &crate::services::ServiceContext,
    attachments: &[crate::attachments::PendingAttachment],
) {
    if let Some(store) = &context.attachments {
        attachments.iter().for_each(|image| store.discard(image));
    }
}

/// A refused message with images, with what to do about it when nobody can
/// be asked.
fn explain_image_refusal(error: crate::llm::agent::AgentError) -> anyhow::Error {
    use crate::llm::agent::images::Refused;
    use crate::llm::agent::AgentError;
    let AgentError::Images(refusal) = &error else {
        return error.into();
    };
    let advice = match refusal.reason {
        Refused::Private(_) => {
            "Use a local model that reads images, or permit remote images in your own \
             configuration: [privacy] allow_images = true"
                .to_string()
        }
        Refused::UnknownVision => format!("If it does, say so: {}", refusal.key.setting()),
        Refused::NoVision => "Use a model that does.".to_string(),
        Refused::ImageTooLarge(_) => "Crop it to the part that matters.".to_string(),
        Refused::WindowTooSmall { .. } => {
            "Crop them, send fewer, or use a larger context window.".to_string()
        }
        Refused::TooMany => "Send fewer.".to_string(),
    };
    anyhow::anyhow!("{error}\n{advice}")
}

/// One-line summary of a request's context usage for `crustly run` output.
fn describe_context_usage(usage: &crate::llm::agent::ContextUsage) -> String {
    let images = match usage.image_tokens {
        0 => String::new(),
        tokens => format!(", about {tokens} for images"),
    };
    format!(
        "{} of {} tokens used ({} fixed by the system prompt and {} tools, {} profile{images})",
        usage.used,
        usage.window,
        usage.fixed_overhead,
        usage.tool_count,
        if usage.core_tools_only {
            "core"
        } else {
            "full"
        }
    )
}

/// Run a single command non-interactively
async fn cmd_run(
    config: &crate::config::Config,
    prompt: String,
    images: &[std::path::PathBuf],
    auto_approve: bool,
    format: OutputFormat,
    trust_verification: bool,
    mode: ChatMode,
) -> Result<u8> {
    use crate::{
        db::Database,
        llm::agent::{AgentError, AgentService, RequestOptions},
        services::{ServiceContext, SessionService},
    };

    tracing::info!("Running non-interactive command: {}", prompt);
    let auto_approve = if auto_approve && mode == ChatMode::Ask {
        eprintln!("⚠️  --auto-approve has no effect in Ask mode, which is read-only.");
        false
    } else {
        auto_approve
    };

    // Initialize database
    let db = Database::connect(&config.database.path).await?;
    db.run_migrations().await?;

    // Select provider based on configuration using factory
    let provider = crate::llm::provider::create_provider(config)?;

    // Create tool registry (same built-in set as the interactive chat agent
    // - see build_tool_registry's doc comment).
    let memory = memory_store(db.pool(), config, &provider);
    let mut tool_registry = build_tool_registry(config, memory.clone());

    // Connect to configured MCP servers, same as cmd_chat - see its
    // comment for why this needs to happen at all (config.mcp.servers was
    // previously parsed but never consumed). No status snapshot needed
    // here since there's no TUI to display it in.
    for server in &config.mcp.servers {
        let status = tool_registry.connect_mcp_server(server).await;
        for tool in &status.unknown_read_only {
            eprintln!("⚠️  {}", unknown_read_only_tool(&server.name, tool));
        }
    }

    // Install the [security] policy chain, as in the interactive path above.
    tool_registry.set_policy(config.security.to_policy().into());

    // Create service context and agent service
    let service_context = ServiceContext::new(db.pool().clone());
    clean_attachments(&service_context);
    let agent_service = configure_agent(
        AgentService::new(provider.clone(), service_context.clone())
            .with_memory(memory.clone())
            .with_tool_registry(Arc::new(tool_registry))
            .with_system_prompt(prompt_for_shell(SYSTEM_PROMPT, config))
            .with_auto_approve_tools(auto_approve)
            // Nobody can be asked.
            .with_check_trust(None, trust_verification)
            .with_verification_watcher(Arc::new(verify::Progress)),
        config,
    )?
    // Nobody reads the text between two tool calls here.
    .with_max_silent_rounds(config.agent.max_silent_rounds(None));

    // Warn up front when the system prompt and tool schemas leave a local
    // model almost no room: the answer would otherwise just come back cut off.
    let preview = agent_service.context_usage_preview(mode);
    if preview.overhead_is_tight() {
        eprintln!(
            "⚠️  The system prompt and {} tool schemas take {} of the model's {} context tokens.\n   \
             Raise the context window (num_ctx / n_ctx) or set [tools] profile = \"core\".\n",
            preview.tool_count, preview.fixed_overhead, preview.window
        );
    }

    // Create or get session
    let session_service = SessionService::new(service_context);

    let session = session_service
        .create_session(Some("CLI Run".to_string()))
        .await?;

    // Send message. Must go through the tool-aware path: the service above is
    // built with a tool registry, an iteration cap, and an auto-approve flag,
    // none of which `send_message` consults - it would send `tools=0` and the
    // model could never call anything.
    // Only the result goes to stdout (VER-60).
    eprintln!("🤔 Processing...\n");
    if let Some(git) = agent_service.git() {
        match git.startup().await {
            Ok(reports) => reports.iter().for_each(|report| eprintln!("⚠️  {report}")),
            Err(e) => tracing::warn!("Could not look after the checkpoints: {e:#}"),
        }
    }
    let attachments = attach_images(config, agent_service.context(), session.id, images).await?;
    let options = RequestOptions {
        mode,
        attachments: attachments.clone(),
        cancel: verify::cancel_on_ctrl_c(),
        ..Default::default()
    };
    let response = match agent_service
        .send_with_options(session.id, prompt, None, options)
        .await
    {
        Ok(response) => response,
        Err(AgentError::Cancelled) => {
            eprintln!("Cancelled. Files already changed stay as they are.");
            return Ok(130);
        }
        Err(e) => {
            // Refused before it was stored: the copies belong to no message.
            if matches!(e, AgentError::Images(_)) {
                discard_images(agent_service.context(), &attachments);
            }
            return Err(explain_image_refusal(e));
        }
    };
    if let Some(refusals) = &response.refusals {
        eprintln!("{refusals}\n");
    }
    if response.stopped.is_some() {
        eprintln!(
            "⚠️  The agent was stopped by a limit or the loop guard before it was done. \
             See [agent] in config.toml.example.\n"
        );
    }
    let verification = response.verification.clone().unwrap_or_else(|| {
        let why = match mode {
            ChatMode::Ask => "Ask mode changes nothing",
            ChatMode::Code => "verification is off",
        };
        crate::verification::Report::not_run(why).into()
    });

    // On stderr, so --format json output stays clean.
    if let Some(task) = response.task.as_ref().filter(|task| task.files > 0) {
        let id = crate::git::report::short_id(&task.checkpoint);
        eprintln!(
            "↩️  Checkpoint {id}: {} file(s) changed. `crustly git undo {id}` takes them back.",
            task.files
        );
        if config.git.commit.mode == crate::config::CommitMode::Auto {
            let said = agent_service
                .after_task(session.id, agent_service.verdict().await)
                .await;
            said.iter().for_each(|text| eprintln!("{text}"));
        }
    }

    // A one-shot run is a whole session: extract at its end, in the foreground,
    // so the saves are made before the process exits (§12.1, session end).
    if let Some(store) = memory.as_ref().filter(|_| !verification.cancelled) {
        let project =
            crate::memory::project::identify(&std::env::current_dir().unwrap_or_default());
        if let Err(err) = store.extract(session.id, &project, true, false).await {
            tracing::warn!("memory extraction skipped: {err:#}");
        }
    }

    // Every save is announced (docs/improve-memory.md section 8, step 6).
    // On stderr, so --format json output stays clean.
    if let Some(store) = &memory {
        for notice in store.take_notices() {
            eprintln!("💾 {notice}");
        }
    }

    // Format and display output
    match format {
        OutputFormat::Text => {
            println!("{}", response.content);
            println!();
            println!(
                "📊 Tokens: {}",
                response.usage.input_tokens + response.usage.output_tokens
            );
            println!("💰 Cost: ${:.6}", response.cost);
            if let Some(usage) = &response.context {
                println!("🧠 Context: {}", describe_context_usage(usage));
            }
        }
        OutputFormat::Json => {
            let output = serde_json::json!({
                "content": response.content,
                "usage": {
                    "input_tokens": response.usage.input_tokens,
                    "output_tokens": response.usage.output_tokens,
                },
                "cost": response.cost,
                "model": response.model,
                "mode": response.chat_mode,
                "stopped": response.stopped,
                "context": response.context.map(|c| serde_json::json!({
                    "window": c.window,
                    "used": c.used,
                    "fixed_overhead": c.fixed_overhead,
                    "image_tokens": c.image_tokens,
                    "available": c.available,
                    "tool_count": c.tool_count,
                    "tool_profile": if c.core_tools_only { "core" } else { "full" },
                })),
                "verification": verification,
            });
            println!("{}", serde_json::to_string_pretty(&output)?);
        }
        OutputFormat::Markdown => {
            println!("# Response\n");
            println!("{}\n", response.content);
            println!("---");
            println!(
                "**Tokens:** {}",
                response.usage.input_tokens + response.usage.output_tokens
            );
            println!("**Cost:** ${:.6}", response.cost);
            if let Some(usage) = &response.context {
                println!("**Context:** {}", describe_context_usage(usage));
            }
        }
    }

    if auto_approve {
        eprintln!("\n⚠️  Auto-approve mode was enabled");
    }

    if verification.cancelled {
        return Ok(130);
    }
    Ok(verification.verdict.exit_code())
}

/// Keyring management commands
async fn cmd_keyring(config: &crate::config::Config, operation: KeyringCommands) -> Result<()> {
    use crate::config::secrets::SecretString;

    match operation {
        KeyringCommands::Set { provider, api_key } => {
            let api_key = match api_key {
                Some(key) => key,
                None => read_api_key(&provider)?,
            };
            println!("🔐 Saving API key for {} to OS keyring...\n", provider);

            let secret = SecretString::from_str(&api_key);
            let key_name = format!("{}_api_key", provider.to_lowercase());

            secret
                .save_to_keyring(&key_name)
                .with_context(|| format!("Failed to save {} API key to keyring", provider))?;

            println!("✅ Successfully saved {} API key to OS keyring", provider);
            println!("\n💡 The key is now securely stored in your system's credential manager:");
            #[cfg(target_os = "windows")]
            println!("   - Windows Credential Manager");
            #[cfg(target_os = "macos")]
            println!("   - macOS Keychain");
            #[cfg(target_os = "linux")]
            println!("   - Linux Secret Service");

            println!("\n🔒 Security benefits:");
            println!("   ✓ Encrypted by the operating system");
            println!("   ✓ Not stored in plaintext files");
            println!("   ✓ Automatically cleared from memory");

            Ok(())
        }

        KeyringCommands::Get { provider } => {
            let key_name = format!("{}_api_key", provider.to_lowercase());

            match SecretString::from_keyring_optional(&key_name) {
                Some(secret) => {
                    println!("🔐 API key for {}: {}", provider, secret.expose_secret());
                    println!(
                        "\n⚠️  Warning: API key displayed in plain text. Clear your terminal history."
                    );
                }
                None => {
                    println!("❌ No API key found for {} in OS keyring", provider);
                    println!("\n💡 To store an API key, use:");
                    println!("   crustly keyring set {}", provider);
                }
            }

            Ok(())
        }

        KeyringCommands::Delete { provider } => {
            let key_name = format!("{}_api_key", provider.to_lowercase());

            SecretString::delete_from_keyring(&key_name)
                .with_context(|| format!("Failed to delete {} API key from keyring", provider))?;

            println!("✅ Deleted {} API key from OS keyring", provider);
            Ok(())
        }

        KeyringCommands::List => {
            for line in keyring_report(config, &crate::config::credentials::SystemLookup) {
                println!("{line}");
            }
            Ok(())
        }
    }
}

/// Ask for an API key without showing it, or read it from standard input when
/// that is not a terminal. Its value never appears in an error.
fn read_api_key(provider: &str) -> Result<String> {
    use std::io::{IsTerminal, Write};
    let key = if std::io::stdin().is_terminal() {
        print!("API key for {provider} (not shown): ");
        std::io::stdout().flush()?;
        crossterm::terminal::enable_raw_mode()?;
        let typed = read_hidden_line();
        crossterm::terminal::disable_raw_mode()?;
        println!();
        typed?
    } else {
        std::io::read_to_string(std::io::stdin())?
    };
    let key = key.trim();
    if key.is_empty() {
        anyhow::bail!("No API key was given: nothing was saved");
    }
    if key.lines().count() > 1 {
        anyhow::bail!("An API key is one line: nothing was saved");
    }
    Ok(key.to_string())
}

/// A line typed with the terminal in raw mode, which shows nothing.
fn read_hidden_line() -> Result<String> {
    use crossterm::event::{read, Event, KeyCode, KeyEventKind, KeyModifiers};
    let mut line = String::new();
    loop {
        match read()? {
            Event::Key(key) if key.kind != KeyEventKind::Release => match key.code {
                KeyCode::Enter => return Ok(line),
                KeyCode::Char('c' | 'd') if key.modifiers == KeyModifiers::CONTROL => {
                    anyhow::bail!("Cancelled: nothing was saved")
                }
                // What Enter is in raw mode for some terminals and pastes.
                KeyCode::Char('j' | 'm') if key.modifiers == KeyModifiers::CONTROL => {
                    return Ok(line)
                }
                KeyCode::Char('u') if key.modifiers == KeyModifiers::CONTROL => line.clear(),
                KeyCode::Char(c) => line.push(c),
                KeyCode::Backspace => {
                    line.pop();
                }
                _ => {}
            },
            Event::Paste(text) => line.push_str(&text),
            _ => {}
        }
    }
}

/// `crustly keyring list`: for each provider, whether the keyring holds an
/// entry and which source its key is taken from (ADR 0008). Never prints any
/// part of a key.
fn keyring_report(
    config: &crate::config::Config,
    lookup: &dyn crate::config::credentials::KeyLookup,
) -> Vec<String> {
    use crate::config::credentials::{self, KeySpec};
    use crate::llm::provider::openai_compatible as oc;

    let mut rows: Vec<(KeySpec, Option<String>)> = credentials::builtin_specs()
        .into_iter()
        .map(|spec| {
            let in_use = config
                .providers
                .key_sources
                .get(&spec.provider)
                .map(|p| p.describe());
            (spec, in_use)
        })
        .collect();
    for (name, instance) in &config.providers.openai_compatible {
        let in_use = oc::resolve_api_key(name, instance, lookup).map(|k| k.describe());
        rows.push((oc::key_spec(name, instance), in_use));
    }

    let mut lines = vec![
        "🔐 API keys (order: environment variable, OS keyring, config file)".to_string(),
        String::new(),
        format!("  {:<16} {:<12} key in use", "provider", "keyring"),
    ];
    let mut stored_any = false;
    for (spec, in_use) in rows {
        let stored = lookup
            .keyring(&spec.keyring_entry)
            .is_some_and(|v| !v.trim().is_empty());
        stored_any |= stored;
        lines.push(format!(
            "  {:<16} {:<12} {}",
            spec.provider,
            if stored { "stored" } else { "-" },
            in_use.unwrap_or_else(|| "none".to_string())
        ));
    }
    if crate::config::credentials::SystemLookup.keyring_enabled() {
        if !stored_any {
            lines.push(String::new());
            lines.push("💡 No API keys found in keyring. To store one:".to_string());
            lines.push("   crustly keyring set <provider>".to_string());
        }
    } else {
        lines.push(String::new());
        lines.push(format!(
            "ℹ️  Keyring lookups are off ({} is set).",
            crate::config::credentials::NO_KEYRING_ENV
        ));
    }
    lines
}

/// Resolve the configured Ollama host, falling back to the local default.
/// Used both by `crustly ollama <...>` and to point the TUI's Model
/// Download dialog (Ctrl+D) at the right instance.
fn ollama_host(config: &crate::config::Config) -> String {
    config
        .providers
        .ollama
        .as_ref()
        .map(|c| c.host.clone())
        .unwrap_or_else(|| "http://localhost:11434".to_string())
}

#[cfg(feature = "ollama")]
async fn cmd_ollama(config: &crate::config::Config, operation: OllamaCommands) -> Result<()> {
    use crate::llm::provider::ollama_models;

    let host = ollama_host(config);

    match operation {
        OllamaCommands::List => {
            println!("🦙 Models installed at {}\n", host);
            let models = ollama_models::list_models(&host).await?;

            if models.is_empty() {
                println!("  (none) - pull one with: crustly ollama pull <model>");
            } else {
                for m in models {
                    let size_gb = m.size_bytes as f64 / 1_073_741_824.0;
                    println!("  {:<30} {:>7.2} GB   {}", m.name, size_gb, m.modified_at);
                }
            }
            Ok(())
        }

        OllamaCommands::Pull { model } => {
            println!("🦙 Pulling '{}' from {}...\n", model, host);

            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
            let host_clone = host.clone();
            let model_clone = model.clone();
            let pull_task = tokio::spawn(async move {
                ollama_models::pull_model(&host_clone, &model_clone, tx).await
            });

            let mut last_status = String::new();
            while let Some(progress) = rx.recv().await {
                if progress.status != last_status {
                    println!("  {}", progress.status);
                    last_status = progress.status.clone();
                }
                if let Some(fraction) = progress.fraction() {
                    print!("\r  {:.0}%", fraction * 100.0);
                    use std::io::Write as _;
                    let _ = std::io::stdout().flush();
                }
            }
            println!();

            pull_task
                .await
                .context("Pull task panicked")?
                .with_context(|| format!("Failed to pull model '{}'", model))?;

            println!("✅ Pulled '{}'", model);
            Ok(())
        }

        OllamaCommands::Rm { model } => {
            ollama_models::delete_model(&host, &model).await?;
            println!("✅ Deleted '{}'", model);
            Ok(())
        }

        OllamaCommands::Show { model } => {
            let info = ollama_models::show_model(&host, &model).await?;
            println!("🦙 {}\n", model);
            println!("License:\n{}\n", info.license);
            println!("Parameters:\n{}\n", info.parameters);
            println!("Template:\n{}\n", info.template);
            println!("Capabilities: {}", info.capabilities.join(", "));
            Ok(())
        }

        OllamaCommands::Embed { model, text } => {
            let embeddings = ollama_models::generate_embeddings(&host, &model, vec![text]).await?;
            let embedding = embeddings
                .into_iter()
                .next()
                .context("Ollama returned no embedding vector")?;

            println!(
                "🦙 Embedding from '{}' ({} dimensions)\n",
                model,
                embedding.len()
            );
            let preview: Vec<String> = embedding
                .iter()
                .take(8)
                .map(|v| format!("{v:.4}"))
                .collect();
            println!("[{}, ...]", preview.join(", "));
            Ok(())
        }
    }
}

#[cfg(not(feature = "ollama"))]
async fn cmd_ollama(_config: &crate::config::Config, _operation: OllamaCommands) -> Result<()> {
    anyhow::bail!(
        "{FEATURE_NOT_COMPILED_ERROR_PREFIX} the 'ollama' feature. \
         Rebuild with `--features ollama` (or `all-llm`) to use `crustly ollama`."
    );
}

/// Resolve a user-supplied `model` argument (from `crustly llama-cpp rm`)
/// to a path: an absolute path or one containing a separator is used as-is,
/// otherwise it's treated as a filename inside `models_dir`.
#[cfg(feature = "gguf-management")]
fn resolve_llama_cpp_model_path(models_dir: &std::path::Path, model: &str) -> std::path::PathBuf {
    let candidate = std::path::Path::new(model);
    if candidate.is_absolute() || model.contains(std::path::MAIN_SEPARATOR) {
        candidate.to_path_buf()
    } else {
        models_dir.join(model)
    }
}

/// Whether downloading `source` goes on from an unfinished download. An error
/// when what is there comes from elsewhere: a part of each would make a file
/// that does not load.
#[cfg(feature = "gguf-management")]
fn resumes_a_part(models_dir: &std::path::Path, source: &str) -> Result<bool> {
    use crate::llm::provider::llama_cpp_models as models;
    let Some(name) = models::download_file_name(source) else {
        return Ok(false);
    };
    if models::partial_download(models_dir, &name).is_none() {
        return Ok(false);
    }
    let from = match models::part_comes_from(models_dir, &name, source) {
        Some(true) => return Ok(true),
        Some(false) => "from another address",
        None => "from an address that was not saved",
    };
    anyhow::bail!(
        "{name} is partly downloaded {from}. Delete {name}.part and {name}.part.json \
         in {} to start it again.",
        models_dir.display()
    )
}

#[cfg(feature = "gguf-management")]
async fn cmd_llama_cpp(config: &crate::config::Config, operation: LlamaCppCommands) -> Result<()> {
    use crate::llm::provider::llama_cpp_models;

    let models_dir = config.providers.llama_cpp_models_dir();

    match operation {
        LlamaCppCommands::List { json, best_fit } => {
            let extra_model_paths = config.providers.llama_cpp_extra_model_paths();
            let ollama_models_dir = config.providers.llama_cpp_ollama_models_dir();
            // `list_all_local_models` is a blocking synchronous scan
            // (directory reads + a GGUF header parse per file, internally
            // parallelized across its own OS threads via `std::thread::scope`)
            // - dispatched through `spawn_blocking` here for the same reason
            // `tui/llama_cpp_download.rs`'s `list_local` already does: it
            // must not run directly on a Tokio worker thread.
            let dir_for_scan = models_dir.clone();
            let mut models = tokio::task::spawn_blocking(move || {
                llama_cpp_models::list_all_local_models(
                    &dir_for_scan,
                    &extra_model_paths,
                    ollama_models_dir.as_deref(),
                )
            })
            .await
            .map_err(|e| anyhow::anyhow!("Model scan task panicked: {e}"))??;

            // Detection spawns subprocesses - only paid for when actually
            // asked for (`hardware_detect`'s own module doc), never as a
            // side effect of a plain `list`.
            let budget_bytes = if best_fit {
                crate::llm::provider::hardware_detect::detect_hardware().budget_bytes()
            } else {
                None
            };
            if best_fit {
                llama_cpp_models::sort_by_fit(&mut models, budget_bytes);
            }

            if json {
                let mut payload = LlamaCppListJson {
                    schema_version: LLAMA_CPP_LIST_JSON_SCHEMA_VERSION,
                    models: models.iter().map(LlamaCppModelJson::from).collect(),
                };
                if best_fit {
                    for (m, j) in models.iter().zip(payload.models.iter_mut()) {
                        j.fit = Some(
                            hardware_fit_label(llama_cpp_models::hardware_fit(
                                m.estimated_memory_bytes,
                                budget_bytes,
                            ))
                            .to_string(),
                        );
                    }
                }
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload)
                        .context("Failed to serialize model list as JSON")?
                );
                return Ok(());
            }

            println!("🦙 Local .gguf models\n");
            if models.is_empty() {
                println!("  (none) - pull one with: crustly llama-cpp pull <source>");
            } else {
                for m in models {
                    let size_gb = m.size_bytes as f64 / 1_073_741_824.0;
                    let quant = m.quantization_hint.as_deref().unwrap_or("unknown");
                    let mut name = m.display_name.clone().unwrap_or_else(|| {
                        m.path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default()
                    });
                    // A paired base model's projector is folded into this
                    // entry (its own row was removed by `pair_mmproj_files`);
                    // an unpaired projector keeps its own row, labeled so
                    // it's not just a mysteriously-named model.
                    if m.mmproj_path.is_some() {
                        name.push_str(" (+ mmproj)");
                    } else if m.is_mmproj {
                        name.push_str(" [mmproj]");
                    }
                    let memory = match m.estimated_memory_bytes {
                        Some(bytes) => {
                            let gb = bytes as f64 / 1_073_741_824.0;
                            if m.estimated_memory_includes_kv_cache {
                                format!("~{gb:.1} GB")
                            } else {
                                format!("~{gb:.1} GB (weights only)")
                            }
                        }
                        None => "-".to_string(),
                    };
                    print!(
                        "  {:<45} {:>7.2} GB   {:<10} {:<22} {}",
                        name, size_gb, quant, memory, m.modified_at
                    );
                    if best_fit {
                        let fit =
                            llama_cpp_models::hardware_fit(m.estimated_memory_bytes, budget_bytes);
                        match m.estimated_memory_context_length {
                            Some(ctx) => {
                                print!("   {} (ctx {ctx})", hardware_fit_label(fit))
                            }
                            None => print!("   {}", hardware_fit_label(fit)),
                        }
                    }
                    println!();
                }
                if best_fit && budget_bytes.is_none() {
                    println!(
                        "\n  (hardware detection found no usable GPU/RAM reading on this \
                         machine - every entry above is \"unknown\")"
                    );
                }
            }
            Ok(())
        }

        LlamaCppCommands::Pull { source } => {
            if resumes_a_part(&models_dir, &source)? {
                println!("Resuming an earlier download...\n");
            }
            println!("🦙 Resolving '{}'...\n", source);
            let (url, expected_sha256) = llama_cpp_models::resolve_download_source(&source).await?;
            if expected_sha256.is_none() {
                println!(
                    "⚠️  No integrity hash available for this download - the file will \
                     not be checksum-verified.\n"
                );
            }
            println!("Downloading {}...\n", url);

            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
            let (models_dir_clone, from) = (models_dir.clone(), source.clone());
            let pull_task = tokio::spawn(async move {
                let resolved = (url, expected_sha256);
                llama_cpp_models::fetch_resolved(&from, resolved, &models_dir_clone, tx).await
            });

            let mut last_pct: i64 = -1;
            while let Some(progress) = rx.recv().await {
                use std::io::Write as _;
                if let Some(fraction) = progress.fraction() {
                    let pct = (fraction * 100.0) as i64;
                    if pct != last_pct {
                        print!("\r  {pct}%");
                        let _ = std::io::stdout().flush();
                        last_pct = pct;
                    }
                } else {
                    print!("\r  {} bytes", progress.bytes_downloaded);
                    let _ = std::io::stdout().flush();
                }
            }
            println!();

            let path = pull_task
                .await
                .context("Download task panicked")?
                .with_context(|| format!("Failed to download '{}'", source))?;

            println!("✅ Downloaded to {}", path.display());
            Ok(())
        }

        LlamaCppCommands::Rm { name } => {
            let path = resolve_llama_cpp_model_path(&models_dir, &name);
            if !path.exists() {
                anyhow::bail!("{NO_SUCH_FILE_ERROR_PREFIX} {}", path.display());
            }

            let size_gb = std::fs::metadata(&path)
                .map(|m| m.len() as f64 / 1_073_741_824.0)
                .unwrap_or(0.0);
            print!("Delete '{}' ({:.2} GB)? [y/N] ", path.display(), size_gb);
            use std::io::Write as _;
            std::io::stdout().flush().ok();
            let mut answer = String::new();
            std::io::stdin().read_line(&mut answer).ok();
            if !answer.trim().eq_ignore_ascii_case("y") {
                println!("Cancelled.");
                return Ok(());
            }

            llama_cpp_models::delete_model(&path)?;
            println!("✅ Deleted '{}'", path.display());
            Ok(())
        }

        LlamaCppCommands::Doctor => {
            println!("🩺 crustly llama-cpp doctor\n");
            // `llama_cpp_doctor_findings` stays a plain sync fn (its own
            // unit tests call it directly, synchronously) - dispatched
            // through `spawn_blocking` at this one async call site instead,
            // for the same reason `List` above is: it scans `models_dir`
            // via `list_all_local_models`, the same blocking, internally-
            // multi-threaded call. A panic inside it degrades to a single
            // `Fail` finding rather than aborting `doctor` entirely,
            // matching this command's own "always exits 0, reports
            // findings rather than failing" contract.
            let config_for_scan = config.clone();
            let dir_for_scan = models_dir.clone();
            let findings = tokio::task::spawn_blocking(move || {
                llama_cpp_doctor_findings(&config_for_scan, &dir_for_scan)
            })
            .await
            .unwrap_or_else(|e| {
                vec![DoctorFinding {
                    status: DoctorStatus::Fail,
                    message: format!("doctor's diagnostic task panicked: {e}"),
                }]
            });
            let (mut ok, mut warn, mut fail) = (0, 0, 0);
            for f in &findings {
                match f.status {
                    DoctorStatus::Ok => ok += 1,
                    DoctorStatus::Warn => warn += 1,
                    DoctorStatus::Fail => fail += 1,
                }
                println!("  {} {}", f.status.icon(), f.message);
            }
            println!("\n{ok} ok, {warn} warning(s), {fail} failure(s)");
            // Always exits 0 - this reports findings, it doesn't fail like
            // `list`/`pull`/`rm` can (see the subcommand's own doc comment).
            Ok(())
        }
    }
}

/// A single `crustly llama-cpp doctor` finding's severity - not a hard
/// pass/fail gate, since `doctor` always exits 0 regardless (structured
/// findings for a human/agent to read, not a check the process itself
/// lives or dies by). Gated on `gguf-management`, same as `Doctor`'s real
/// implementation - the not-compiled-in stub never constructs one.
#[cfg(feature = "gguf-management")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DoctorStatus {
    Ok,
    Warn,
    Fail,
}

#[cfg(feature = "gguf-management")]
impl DoctorStatus {
    fn icon(self) -> &'static str {
        match self {
            Self::Ok => "✅",
            Self::Warn => "⚠️ ",
            Self::Fail => "❌",
        }
    }
}

#[cfg(feature = "gguf-management")]
#[derive(Debug, Clone, PartialEq, Eq)]
struct DoctorFinding {
    status: DoctorStatus,
    message: String,
}

/// Computes `doctor`'s findings - a pure function over `config`/
/// `models_dir` (plus the filesystem/disk they point at) so the checklist
/// logic is testable without going through the CLI dispatch machinery.
/// Every check degrades to a `Warn`, never panics or errors the whole
/// function, on anything it can't determine - same "honest unknown, not a
/// crash" posture the rest of this plan's phases already established.
#[cfg(feature = "gguf-management")]
fn llama_cpp_doctor_findings(
    config: &crate::config::Config,
    models_dir: &std::path::Path,
) -> Vec<DoctorFinding> {
    use crate::llm::provider::llama_cpp_models;

    let mut findings = vec![DoctorFinding {
        status: DoctorStatus::Ok,
        message: "gguf-management feature compiled in - list/pull/rm/doctor available".to_string(),
    }];

    if cfg!(feature = "llama-cpp") {
        findings.push(DoctorFinding {
            status: DoctorStatus::Ok,
            message: "llama-cpp feature compiled in - in-process inference available".to_string(),
        });
        let gpu_backend_compiled_in = cfg!(any(
            feature = "llama-cpp-cuda",
            feature = "llama-cpp-metal",
            feature = "llama-cpp-vulkan",
            feature = "llama-cpp-rocm",
            feature = "llama-cpp-opencl",
            feature = "llama-cpp-mkl",
        ));
        findings.push(if gpu_backend_compiled_in {
            DoctorFinding {
                status: DoctorStatus::Ok,
                message: "a GPU backend feature is compiled in".to_string(),
            }
        } else {
            DoctorFinding {
                status: DoctorStatus::Warn,
                message: "no GPU backend feature compiled in - n_gpu_layers > 0 in config \
                          will be a silent no-op (CPU only)"
                    .to_string(),
            }
        });
    } else {
        findings.push(DoctorFinding {
            status: DoctorStatus::Warn,
            message: "llama-cpp feature not compiled in - in-process inference unavailable; \
                      management (list/pull/rm) still works"
                .to_string(),
        });
    }

    if !models_dir.exists() {
        findings.push(DoctorFinding {
            status: DoctorStatus::Warn,
            message: format!(
                "models_dir does not exist yet: {} (created automatically on first `pull`)",
                models_dir.display()
            ),
        });
    } else if !models_dir.is_dir() {
        findings.push(DoctorFinding {
            status: DoctorStatus::Fail,
            message: format!(
                "models_dir exists but is not a directory: {}",
                models_dir.display()
            ),
        });
    } else {
        let probe = models_dir.join(".crustly-doctor-write-test");
        match std::fs::write(&probe, b"x") {
            Ok(()) => {
                let _ = std::fs::remove_file(&probe);
                findings.push(DoctorFinding {
                    status: DoctorStatus::Ok,
                    message: format!(
                        "models_dir exists and is writable: {}",
                        models_dir.display()
                    ),
                });
            }
            Err(e) => {
                findings.push(DoctorFinding {
                    status: DoctorStatus::Fail,
                    message: format!(
                        "models_dir exists but is not writable: {} ({e})",
                        models_dir.display()
                    ),
                });
            }
        }
    }

    findings.push(match llama_cpp_models::available_space_at(models_dir) {
        Some(bytes) => DoctorFinding {
            status: DoctorStatus::Ok,
            message: format!(
                "~{:.1} GB free at models_dir's filesystem",
                bytes as f64 / 1_073_741_824.0
            ),
        },
        None => DoctorFinding {
            status: DoctorStatus::Warn,
            message: "could not determine free disk space at models_dir".to_string(),
        },
    });

    for path in config.providers.llama_cpp_extra_model_paths() {
        findings.push(if path.exists() {
            DoctorFinding {
                status: DoctorStatus::Ok,
                message: format!("extra_model_paths entry exists: {}", path.display()),
            }
        } else {
            DoctorFinding {
                status: DoctorStatus::Warn,
                message: format!(
                    "extra_model_paths entry does not exist: {} (typo, or not mounted yet?)",
                    path.display()
                ),
            }
        });
    }

    if let Some(ollama_dir) = config.providers.llama_cpp_ollama_models_dir() {
        findings.push(if ollama_dir.join("manifests").exists() {
            DoctorFinding {
                status: DoctorStatus::Ok,
                message: format!(
                    "scan_ollama_models is on and a manifest tree was found: {}",
                    ollama_dir.display()
                ),
            }
        } else {
            DoctorFinding {
                status: DoctorStatus::Warn,
                message: format!(
                    "scan_ollama_models is on but no manifests found at: {} (has Ollama \
                     pulled anything, or is $OLLAMA_MODELS set correctly?)",
                    ollama_dir.display()
                ),
            }
        });
    }

    // Phase M11/M12: surface the detected hardware as text - this is the
    // natural home for that output (M9's own doc comment already called it
    // out), not a reason to duplicate detection logic here. Always `Ok` -
    // "CPU-only, RAM unknown" is a legitimate, non-fatal reading on a
    // machine/CI image with no vendor tools installed, same as every other
    // "unknown" this function already reports without failing.
    let hardware = crate::llm::provider::hardware_detect::detect_hardware();
    let hardware_message = match &hardware.gpu {
        Some(gpu) => {
            let name = gpu.name.as_deref().unwrap_or("unknown GPU");
            match gpu.vram_available_bytes() {
                Some(vram) => format!(
                    "detected GPU: {name} (~{:.1} GB VRAM available)",
                    vram as f64 / 1_073_741_824.0
                ),
                None => format!("detected GPU: {name} (VRAM unknown)"),
            }
        }
        None => "no GPU detected (or no supported vendor tool installed) - CPU-only".to_string(),
    };
    let ram_message = match hardware.system_ram_total_bytes {
        Some(bytes) => format!("system RAM: ~{:.1} GB", bytes as f64 / 1_073_741_824.0),
        None => "system RAM: unknown".to_string(),
    };
    findings.push(DoctorFinding {
        status: DoctorStatus::Ok,
        message: format!("{hardware_message}; {ram_message}"),
    });

    // Best-effort - a models scan failure here (e.g. models_dir genuinely
    // unreadable, already reported above) just means this bonus finding is
    // skipped, not that `doctor` itself fails.
    if let Ok(models) = llama_cpp_models::list_all_local_models(
        models_dir,
        &config.providers.llama_cpp_extra_model_paths(),
        config.providers.llama_cpp_ollama_models_dir().as_deref(),
    ) {
        if !models.is_empty() {
            let budget_bytes = hardware.budget_bytes();
            findings.push(
                match llama_cpp_models::best_fitting_model(&models, budget_bytes) {
                    Some(best) => {
                        let name = best.display_name.clone().unwrap_or_else(|| {
                            best.path
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default()
                        });
                        let gb = best.estimated_memory_bytes.unwrap_or(0) as f64 / 1_073_741_824.0;
                        DoctorFinding {
                            status: DoctorStatus::Ok,
                            message: format!(
                                "largest already-downloaded model this hardware can hold: \
                             {name} (~{gb:.1} GB estimated)"
                            ),
                        }
                    }
                    None if budget_bytes.is_some() => DoctorFinding {
                        status: DoctorStatus::Warn,
                        message: "no already-downloaded model comfortably fits this hardware's \
                              detected budget - consider a smaller quantization"
                            .to_string(),
                    },
                    None => DoctorFinding {
                        status: DoctorStatus::Warn,
                        message: "could not determine a hardware budget to compare downloaded \
                              models against"
                            .to_string(),
                    },
                },
            );
        }
    }

    findings
}

#[cfg(not(feature = "gguf-management"))]
async fn cmd_llama_cpp(
    _config: &crate::config::Config,
    _operation: LlamaCppCommands,
) -> Result<()> {
    anyhow::bail!(
        "{FEATURE_NOT_COMPILED_ERROR_PREFIX} the 'gguf-management' feature. \
         Rebuild with `--features gguf-management` to use `crustly llama-cpp`."
    );
}

/// FullAuto plan mode: no approval gates, runs to completion or max_iterations.
async fn cmd_autoplan(
    config: &crate::config::Config,
    goal: String,
    max_iterations: u32,
    trust_verification: bool,
) -> Result<u8> {
    use crate::plan::PlanModeState;

    println!("🤖 Crustly AutoPlan — FullAuto mode");
    println!("Goal: {}", goal);
    println!("Max iterations: {}", max_iterations);
    println!();

    let state = PlanModeState::FullAuto {
        goal: goal.clone(),
        iteration: 0,
        max_iterations,
    };

    // Launch the non-interactive agent runner with FullAuto state.
    // TODO: wire into AgentService once that layer supports session injection.
    // For now, fall back to the existing `run` path with auto-approve.
    let _ = state; // suppress unused warning until wired

    // Its own rules, whatever `[agent] default_mode` says.
    cmd_run(
        config,
        goal,
        &[],
        true,
        OutputFormat::Text,
        trust_verification,
        ChatMode::Code,
    )
    .await
}

/// Log management commands
async fn cmd_logs(operation: LogCommands) -> Result<()> {
    use crate::logging;
    use std::io::{BufRead, BufReader};

    let log_dir = std::env::current_dir()?.join(".crustly").join("logs");

    match operation {
        LogCommands::Status => {
            println!("📊 Crustly Logging Status\n");
            println!("Log directory: {}", log_dir.display());

            if log_dir.exists() {
                // Count log files and total size
                let mut file_count = 0;
                let mut total_size = 0u64;
                let mut newest_file: Option<std::path::PathBuf> = None;
                let mut newest_time = std::time::UNIX_EPOCH;

                for entry in std::fs::read_dir(&log_dir)? {
                    let entry = entry?;
                    let path = entry.path();
                    if path.extension().map(|e| e == "log").unwrap_or(false) {
                        file_count += 1;
                        if let Ok(metadata) = entry.metadata() {
                            total_size += metadata.len();
                            if let Ok(modified) = metadata.modified() {
                                if modified > newest_time {
                                    newest_time = modified;
                                    newest_file = Some(path);
                                }
                            }
                        }
                    }
                }

                println!("Status: ✅ Active");
                println!("Log files: {}", file_count);
                println!(
                    "Total size: {:.2} MB",
                    total_size as f64 / (1024.0 * 1024.0)
                );

                if let Some(newest) = newest_file {
                    println!("Latest log: {}", newest.display());
                }

                println!("\n💡 To enable debug logging, run with -d flag:");
                println!("   crustly -d");
            } else {
                println!("Status: ❌ No logs found");
                println!("\n💡 To enable debug logging, run with -d flag:");
                println!("   crustly -d");
                println!("\nThis will create log files in:");
                println!("   {}", log_dir.display());
            }

            Ok(())
        }

        LogCommands::View { lines } => {
            if let Some(log_path) = logging::get_log_path() {
                println!(
                    "📜 Viewing last {} lines of: {}\n",
                    lines,
                    log_path.display()
                );

                let file = std::fs::File::open(&log_path)?;
                let reader = BufReader::new(file);

                // Collect all lines then show last N
                let all_lines: Vec<String> = reader.lines().map_while(Result::ok).collect();
                let start = all_lines.len().saturating_sub(lines);

                for line in &all_lines[start..] {
                    println!("{}", line);
                }

                if all_lines.is_empty() {
                    println!("(empty log file)");
                }
            } else {
                println!("❌ No log files found.\n");
                println!("💡 Run Crustly with -d flag to enable debug logging:");
                println!("   crustly -d");
            }

            Ok(())
        }

        LogCommands::Clean { days } => {
            println!("🧹 Cleaning up log files older than {} days...\n", days);

            match logging::cleanup_old_logs(days) {
                Ok(removed) => {
                    if removed > 0 {
                        println!("✅ Removed {} old log file(s)", removed);
                    } else {
                        println!("✅ No old log files to remove");
                    }
                }
                Err(e) => {
                    println!("❌ Error cleaning logs: {}", e);
                }
            }

            Ok(())
        }

        LogCommands::Open => {
            if !log_dir.exists() {
                println!("❌ Log directory does not exist: {}", log_dir.display());
                println!("\n💡 Run Crustly with -d flag to enable debug logging:");
                println!("   crustly -d");
                return Ok(());
            }

            println!("📂 Opening log directory: {}", log_dir.display());

            #[cfg(target_os = "macos")]
            {
                std::process::Command::new("open")
                    .arg(&log_dir)
                    .spawn()
                    .context("Failed to open directory")?;
            }

            #[cfg(target_os = "linux")]
            {
                std::process::Command::new("xdg-open")
                    .arg(&log_dir)
                    .spawn()
                    .context("Failed to open directory")?;
            }

            #[cfg(target_os = "windows")]
            {
                std::process::Command::new("explorer")
                    .arg(&log_dir)
                    .spawn()
                    .context("Failed to open directory")?;
            }

            Ok(())
        }

        LogCommands::ShowCacheStats => {
            println!("📊 Prompt Cache Statistics\n");
            println!(
                "Session cache metrics are accumulated in AgentContext during a live session."
            );
            println!("Start a chat session with -d to see per-turn cache telemetry in the log.");
            println!(
                "\nLog location: {}",
                std::env::current_dir()?
                    .join(".crustly")
                    .join("logs")
                    .display()
            );
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_writes_a_file_that_loads_and_keeps_an_existing_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("crustly/config.toml");
        let message = init_file(&path, false).unwrap();
        assert!(message.contains(&path.display().to_string()), "{message}");
        let written = std::fs::read_to_string(&path).unwrap();
        toml::from_str::<crate::config::Config>(&written).unwrap();

        std::fs::write(&path, "# mine").unwrap();
        assert!(init_file(&path, false).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# mine");
        init_file(&path, true).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), written);
    }

    #[test]
    fn config_lists_the_files_read() {
        let mut config = crate::config::Config::default();
        assert!(config_file_lines(&config)[0].contains("none found"));
        config.origin.files = vec!["/a/config.toml".into(), "/b/crustly.toml".into()];
        let lines = config_file_lines(&config);
        assert_eq!(lines[1..], ["  - /a/config.toml", "  - /b/crustly.toml"]);
    }

    #[test]
    fn config_lists_every_provider_and_no_key() {
        let config: crate::config::Config = toml::from_str("").unwrap();
        assert_eq!(provider_lines(&config.providers), ["  none configured"]);

        let config: crate::config::Config = toml::from_str(
            r#"
            [providers]
            primary = "local"
            [providers.openai_compatible.local]
            endpoint = "http://127.0.0.1:8080/v1"
            default_model = "m1"
            [providers.openai]
            enabled = false
            api_key = "hidden"
            base_url = "http://user:hidden@localhost:1234/v1"
            [providers.gemini]
            enabled = true
            [providers.qwen]
            enabled = true
            default_model = "q"
            [providers.ollama]
            host = "http://localhost:11434"
            [providers.llama_cpp]
            model_path = "/m.gguf"
            "#,
        )
        .unwrap();
        let text = provider_lines(&config.providers).join("\n");
        for expected in [
            "  - local: m1 (primary)\n    Base URL: http://127.0.0.1:8080/v1/chat/completions\n    API Key: [NOT SET]",
            "  - openai: gpt-4 (disabled)\n    Base URL: http://localhost:1234/v1\n    API Key: [SET]",
            "  - gemini: default model",
            "  - qwen: q",
            "  - ollama: default model\n    Base URL: http://localhost:11434",
            "  - llama_cpp: local .gguf file",
        ] {
            assert!(text.contains(expected), "{expected}\n---\n{text}");
        }
        assert!(!text.contains("hidden"), "{text}");
    }

    #[test]
    fn test_cli_parse() {
        use clap::CommandFactory;
        Cli::command().debug_assert();
    }

    #[test]
    fn test_ollama_host_defaults_when_unconfigured() {
        let config = crate::config::Config::default();
        assert_eq!(ollama_host(&config), "http://localhost:11434");
    }

    #[test]
    fn test_ollama_host_uses_configured_value() {
        let mut config = crate::config::Config::default();
        config.providers.ollama = Some(crate::config::OllamaProviderConfig {
            enabled: true,
            host: "http://my-ollama-box:11434".to_string(),
            ..Default::default()
        });
        assert_eq!(ollama_host(&config), "http://my-ollama-box:11434");
    }

    /// AT-30: with no approved plan running, `auto_plan` asks for every tool
    /// that needs approval, as `interactive` does; `full_auto` asks for none.
    /// The names are the registered ones: a list of tool names once missed
    /// `execute_code` and PowerShell.
    #[test]
    fn auto_plan_alone_authorizes_nothing() {
        use crate::config::PlanExecMode;
        use crate::llm::agent::authorization::{
            classify, gate, ExecutionAuthorization, Gate, RunAuthority,
        };

        let registry = build_tool_registry(&with_bash(), None);
        let input = serde_json::json!({ "scope": "global", "path": "a", "content": "x" });
        let mut asking = Vec::new();
        for name in registry.list_tools() {
            let tool = registry.get(&name).unwrap();
            if !tool.requires_approval_for(&input) {
                continue;
            }
            let root = std::path::Path::new("/nowhere");
            let op = classify(
                &name,
                &input,
                &RunAuthority::Chat,
                root,
                &Default::default(),
            );
            let gate_in = |mode| {
                let auth = ExecutionAuthorization::resolve(&RunAuthority::Chat, &mode);
                gate(&auth, op, false)
            };
            assert_eq!(gate_in(PlanExecMode::Interactive), Gate::Ask, "{name}");
            assert_eq!(gate_in(PlanExecMode::AutoPlan), Gate::Ask, "{name}");
            assert_eq!(gate_in(PlanExecMode::FullAuto), Gate::Run, "{name}");
            asking.push(name);
        }
        for name in [
            "bash",
            "powershell",
            "write_file",
            "edit_file",
            "apply_patch",
            "notebook_edit",
            "execute_code",
            "http_request",
        ] {
            assert!(asking.iter().any(|n| n == name), "{name} in {asking:?}");
        }
    }

    /// The core profile exists to fit small local windows: its system prompt
    /// and tool schemas must stay a small part of an 8,192-token window, and
    /// well under what the full set costs.
    #[test]
    fn core_profile_fixed_overhead_fits_a_small_window() {
        use crate::config::ToolProfile;
        use crate::llm::agent::budget::ContextBudget;
        use crate::llm::agent::tool_profile::{ToolSelection, CORE_TOOLS};

        let all_tools = build_tool_registry(&with_bash(), None).get_tool_definitions();
        let selection = ToolSelection::resolve(ToolProfile::Core, &[], 8192);
        let core_tools: Vec<_> = all_tools
            .iter()
            .filter(|t| selection.exposes(&t.name))
            .cloned()
            .collect();
        assert_eq!(
            core_tools.len(),
            CORE_TOOLS.len(),
            "every core tool is registered"
        );

        let core = ContextBudget::measure(8192, Some(CORE_SYSTEM_PROMPT), &core_tools, 0, 1.0);
        let full = ContextBudget::measure(8192, Some(SYSTEM_PROMPT), &all_tools, 0, 1.0);
        println!(
            "fixed overhead: core {} (prompt {} + tools {}), full {} (prompt {} + tools {})",
            core.fixed_overhead(),
            core.system_prompt_tokens,
            core.tool_schema_tokens,
            full.fixed_overhead(),
            full.system_prompt_tokens,
            full.tool_schema_tokens
        );

        assert!(
            core.fixed_overhead() < 8192 / 2,
            "core overhead {} must leave at least half of an 8K window",
            core.fixed_overhead()
        );
        assert!(core.fixed_overhead() < full.fixed_overhead() / 2);
        assert!(!core.is_tight());
    }

    #[test]
    fn test_ollama_command_parses() {
        let cli = Cli::parse_from(["crustly", "ollama", "pull", "qwen2.5-coder:7b"]);
        match cli.command {
            Some(Commands::Ollama {
                operation: OllamaCommands::Pull { model },
            }) => assert_eq!(model, "qwen2.5-coder:7b"),
            other => panic!("expected Ollama Pull command, got {other:?}"),
        }
    }

    #[cfg(feature = "gguf-management")]
    #[test]
    fn pull_goes_on_only_from_a_part_of_the_same_address() {
        let dir = tempfile::tempdir().unwrap();
        let ask = |source: &str| {
            resumes_a_part(dir.path(), source).map_err(|e| {
                let said = e.to_string();
                assert!(said.contains("Delete m.gguf.part and"), "{said}");
                said
            })
        };
        let source = "https://a.example/m.gguf";
        assert_eq!(ask(source), Ok(false), "nothing is there");
        std::fs::write(dir.path().join("m.gguf.part"), "half").unwrap();
        assert!(ask(source).unwrap_err().contains("was not saved"));
        let record = format!(r#"{{"source": "{source}"}}"#);
        std::fs::write(dir.path().join("m.gguf.part.json"), record).unwrap();
        assert_eq!(ask(source), Ok(true));
        let other = ask("https://b.example/m.gguf").unwrap_err();
        assert!(other.contains("another address"), "{other}");
    }

    #[test]
    fn test_llama_cpp_command_parses() {
        let cli = Cli::parse_from([
            "crustly",
            "llama-cpp",
            "pull",
            "hf:TheBloke/Llama-2-7B-GGUF/llama-2-7b.Q4_K_M.gguf",
        ]);
        match cli.command {
            Some(Commands::LlamaCpp {
                operation: LlamaCppCommands::Pull { source },
            }) => assert_eq!(source, "hf:TheBloke/Llama-2-7B-GGUF/llama-2-7b.Q4_K_M.gguf"),
            other => panic!("expected LlamaCpp Pull command, got {other:?}"),
        }
    }

    #[test]
    fn test_llama_cpp_list_and_rm_parse() {
        let cli = Cli::parse_from(["crustly", "llama-cpp", "list"]);
        assert!(matches!(
            cli.command,
            Some(Commands::LlamaCpp {
                operation: LlamaCppCommands::List {
                    json: false,
                    best_fit: false
                }
            })
        ));

        let cli = Cli::parse_from(["crustly", "llama-cpp", "list", "--json"]);
        assert!(matches!(
            cli.command,
            Some(Commands::LlamaCpp {
                operation: LlamaCppCommands::List {
                    json: true,
                    best_fit: false
                }
            })
        ));

        let cli = Cli::parse_from(["crustly", "llama-cpp", "list", "--best-fit"]);
        assert!(matches!(
            cli.command,
            Some(Commands::LlamaCpp {
                operation: LlamaCppCommands::List {
                    json: false,
                    best_fit: true
                }
            })
        ));

        let cli = Cli::parse_from(["crustly", "llama-cpp", "list", "--json", "--best-fit"]);
        assert!(matches!(
            cli.command,
            Some(Commands::LlamaCpp {
                operation: LlamaCppCommands::List {
                    json: true,
                    best_fit: true
                }
            })
        ));

        let cli = Cli::parse_from(["crustly", "llama-cpp", "rm", "model.gguf"]);
        match cli.command {
            Some(Commands::LlamaCpp {
                operation: LlamaCppCommands::Rm { name },
            }) => assert_eq!(name, "model.gguf"),
            other => panic!("expected LlamaCpp Rm command, got {other:?}"),
        }

        // Regression test for the actual bug this rename fixed: a bare
        // positional value must resolve to `Rm.name`, not silently be
        // captured by the global `--model` flag (which shares its ident
        // with the *old* field name and confused clap's arg matching -
        // reproduced independently of this test file, confirmed against
        // the real built binary before this fix).
        let cli = Cli::parse_from(["crustly", "llama-cpp", "rm", "some-model.gguf"]);
        assert!(
            cli.model.is_none(),
            "the positional Rm argument must not be captured by the global --model flag"
        );

        let cli = Cli::parse_from(["crustly", "llama-cpp", "doctor"]);
        assert!(matches!(
            cli.command,
            Some(Commands::LlamaCpp {
                operation: LlamaCppCommands::Doctor
            })
        ));
    }

    #[cfg(feature = "gguf-management")]
    #[test]
    fn llama_cpp_list_json_round_trips_with_the_documented_schema() {
        let model = LlamaCppModelJson {
            path: std::path::PathBuf::from("/models/a.gguf"),
            display_name: Some("qwen2.5-coder:7b".to_string()),
            size_bytes: 4_294_967_296,
            modified_at: "2026-08-07T13:38:28Z".to_string(),
            architecture: Some("qwen2".to_string()),
            parameter_count: Some(7_000_000_000),
            quantization: Some("Q4_K_M".to_string()),
            context_length: Some(32768),
            has_chat_template: true,
            estimated_memory_bytes: Some(5_200_000_000),
            estimated_memory_includes_kv_cache: true,
            estimated_memory_context_length: Some(8_192),
            is_mmproj: false,
            mmproj_path: None,
            fit: None,
        };
        let payload = LlamaCppListJson {
            schema_version: LLAMA_CPP_LIST_JSON_SCHEMA_VERSION,
            models: vec![model],
        };

        let json = serde_json::to_value(&payload).expect("must serialize");
        assert_eq!(json["schema_version"], 1);
        assert_eq!(json["models"][0]["display_name"], "qwen2.5-coder:7b");
        assert_eq!(json["models"][0]["parameter_count"], 7_000_000_000_u64);
        assert_eq!(json["models"][0]["has_chat_template"], true);
        assert_eq!(json["models"][0]["is_mmproj"], false);
        assert!(json["models"][0]["mmproj_path"].is_null());
        assert_eq!(json["models"][0]["estimated_memory_context_length"], 8192);
        // `fit` is only present when `--best-fit` was passed - omitted
        // entirely (not even `null`) on a plain `list --json`, per its
        // `#[serde(skip_serializing_if = "Option::is_none")]`.
        assert!(!json["models"][0].as_object().unwrap().contains_key("fit"));
    }

    #[cfg(feature = "gguf-management")]
    #[test]
    fn llama_cpp_model_json_from_local_gguf_model_carries_every_field() {
        use crate::llm::provider::llama_cpp_models::LocalGgufModel;

        let model = LocalGgufModel {
            path: std::path::PathBuf::from("/models/a.gguf"),
            size_bytes: 100,
            modified_at: "now".to_string(),
            quantization_hint: Some("Q4_K_M".to_string()),
            architecture: Some("qwen2".to_string()),
            parameter_count: Some(7_000_000_000),
            context_length: Some(32768),
            has_chat_template: true,
            display_name: Some("nice-name".to_string()),
            estimated_memory_bytes: Some(5_000_000_000),
            estimated_memory_includes_kv_cache: true,
            estimated_memory_context_length: Some(8_192),
            is_mmproj: false,
            mmproj_path: None,
        };
        let json = LlamaCppModelJson::from(&model);
        assert_eq!(json.quantization.as_deref(), Some("Q4_K_M"));
        assert_eq!(json.display_name.as_deref(), Some("nice-name"));
        assert_eq!(json.parameter_count, Some(7_000_000_000));
        assert_eq!(json.estimated_memory_context_length, Some(8_192));
        assert_eq!(
            json.fit, None,
            "From<&LocalGgufModel> never sets `fit` - only --best-fit's own \
             handler does, after conversion"
        );
    }

    #[test]
    fn llama_cpp_exit_code_maps_each_known_message_prefix() {
        let cases: &[(&str, i32)] = &[
            ("No such file: /models/x.gguf", 10),
            ("Not enough disk space to download 'x.gguf': ...", 11),
            ("Checksum mismatch for x.gguf: ...", 12),
            ("Failed to start download from https://example.com", 13),
            ("Download failed for https://example.com", 13),
            (
                "This build of crustly was compiled without the 'gguf-management' feature.",
                14,
            ),
        ];
        for (msg, expected) in cases {
            let err = anyhow::anyhow!("{msg}");
            assert_eq!(llama_cpp_exit_code(&err), *expected, "for message: {msg}");
        }
    }

    #[test]
    fn llama_cpp_exit_code_checks_the_whole_chain_not_just_the_outermost_context() {
        // Mirrors how `Pull` actually wraps its errors: the outermost
        // context is always "Failed to download '...'", so the specific
        // cause (checksum mismatch, here) is a layer deeper.
        let root = anyhow::anyhow!("Checksum mismatch for model.gguf: expected a, got b.");
        let wrapped: anyhow::Error = Err::<(), _>(root)
            .context("Failed to download 'model.gguf'")
            .unwrap_err();
        assert_eq!(llama_cpp_exit_code(&wrapped), 12);
    }

    #[test]
    fn llama_cpp_exit_code_falls_back_to_one_for_an_unrecognized_error() {
        let err = anyhow::anyhow!("some entirely new failure mode nobody has seen before");
        assert_eq!(llama_cpp_exit_code(&err), 1);
    }

    #[cfg(feature = "gguf-management")]
    #[test]
    fn llama_cpp_doctor_findings_reports_a_writable_models_dir_as_ok() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let config = crate::config::Config::default();

        let findings = llama_cpp_doctor_findings(&config, tmp.path());

        let models_dir_finding = findings
            .iter()
            .find(|f| f.message.contains("models_dir exists and is writable"))
            .expect("must report the writable models_dir");
        assert_eq!(models_dir_finding.status, DoctorStatus::Ok);
        // The write-probe file must not be left behind.
        assert!(!tmp.path().join(".crustly-doctor-write-test").exists());
    }

    #[cfg(feature = "gguf-management")]
    #[test]
    fn llama_cpp_doctor_findings_warns_on_a_missing_models_dir() {
        let config = crate::config::Config::default();
        let missing = std::path::Path::new("/definitely/does/not/exist/crustly-doctor-test");

        let findings = llama_cpp_doctor_findings(&config, missing);

        let finding = findings
            .iter()
            .find(|f| f.message.contains("does not exist yet"))
            .expect("must report the missing models_dir");
        assert_eq!(finding.status, DoctorStatus::Warn);
    }

    #[cfg(feature = "gguf-management")]
    #[test]
    fn llama_cpp_doctor_findings_reports_extra_model_paths_existence() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let mut config = crate::config::Config::default();
        config.providers.llama_cpp = Some(crate::config::LlamaCppProviderConfig {
            extra_model_paths: vec![
                tmp.path().to_path_buf(),
                std::path::PathBuf::from("/definitely/does/not/exist/crustly-extra"),
            ],
            ..Default::default()
        });

        let findings = llama_cpp_doctor_findings(&config, tmp.path());

        assert!(findings.iter().any(|f| f.status == DoctorStatus::Ok
            && f.message.contains("extra_model_paths entry exists")));
        assert!(findings.iter().any(|f| f.status == DoctorStatus::Warn
            && f.message.contains("extra_model_paths entry does not exist")));
    }

    #[cfg(feature = "gguf-management")]
    #[test]
    fn llama_cpp_doctor_findings_says_nothing_about_ollama_when_not_opted_in() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let config = crate::config::Config::default(); // scan_ollama_models defaults false

        let findings = llama_cpp_doctor_findings(&config, tmp.path());

        assert!(
            !findings
                .iter()
                .any(|f| f.message.contains("scan_ollama_models")),
            "opting out of Ollama scanning should produce no finding about it at all"
        );
    }

    #[cfg(feature = "gguf-management")]
    #[test]
    fn llama_cpp_doctor_findings_reports_build_features() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let config = crate::config::Config::default();

        let findings = llama_cpp_doctor_findings(&config, tmp.path());

        assert!(findings.iter().any(
            |f| f.message.contains("gguf-management feature compiled in")
                && f.status == DoctorStatus::Ok
        ));
    }

    #[cfg(feature = "gguf-management")]
    #[test]
    fn llama_cpp_doctor_findings_always_reports_detected_hardware() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let config = crate::config::Config::default();

        let findings = llama_cpp_doctor_findings(&config, tmp.path());

        // This sandbox has no nvidia-smi/rocm-smi/vulkaninfo installed, so
        // this exercises the real "no vendor tool found" degrade-to-
        // CPU-only path end-to-end, not a mocked one - the same "missing
        // tool -> unknown, never fatal" contract `hardware_detect`'s own
        // tests establish in isolation.
        let hardware_finding = findings
            .iter()
            .find(|f| f.message.contains("system RAM"))
            .expect("must report a hardware finding");
        assert_eq!(hardware_finding.status, DoctorStatus::Ok);
        assert!(
            hardware_finding.message.contains("GPU"),
            "expected the GPU half of the hardware finding, got: {}",
            hardware_finding.message
        );
    }

    #[cfg(feature = "gguf-management")]
    #[test]
    fn llama_cpp_doctor_findings_skips_the_best_fit_finding_when_no_models_present() {
        let tmp = tempfile::tempdir().expect("tempdir"); // empty - no .gguf files
        let config = crate::config::Config::default();

        let findings = llama_cpp_doctor_findings(&config, tmp.path());

        assert!(
            !findings
                .iter()
                .any(|f| f.message.contains("already-downloaded model")),
            "no local models means no best-fit bonus finding at all, not a Warn about it"
        );
    }

    #[cfg(feature = "gguf-management")]
    #[test]
    fn hardware_fit_label_matches_the_documented_wording() {
        use crate::llm::provider::llama_cpp_models::HardwareFit;
        assert_eq!(hardware_fit_label(HardwareFit::Fits), "Fits");
        assert_eq!(hardware_fit_label(HardwareFit::Tight), "Tight");
        assert_eq!(hardware_fit_label(HardwareFit::WontFit), "Won't fit");
        assert_eq!(hardware_fit_label(HardwareFit::Unknown), "unknown");
    }

    #[cfg(feature = "gguf-management")]
    #[test]
    fn resolve_llama_cpp_model_path_treats_bare_names_as_relative_to_models_dir() {
        let dir = std::path::Path::new("/models");
        assert_eq!(
            resolve_llama_cpp_model_path(dir, "model.gguf"),
            std::path::PathBuf::from("/models/model.gguf")
        );
        assert_eq!(
            resolve_llama_cpp_model_path(dir, "/elsewhere/model.gguf"),
            std::path::PathBuf::from("/elsewhere/model.gguf")
        );
    }

    /// The default configuration of a system other than Windows.
    fn with_bash() -> crate::config::Config {
        let mut config = crate::config::Config::default();
        config.tools.shell = crate::config::ShellChoice::Bash;
        config
    }

    /// Where PowerShell is the shell, it is the only one, whatever name a
    /// model, a tool list or a rule uses.
    #[test]
    fn powershell_replaces_bash_everywhere() {
        use crate::llm::agent::tool_profile::{ToolSelection, CORE_TOOLS};

        let mut config = crate::config::Config::default();
        config.tools.shell = crate::config::ShellChoice::PowerShell;
        config.security.allow_bash = vec!["cargo".to_string()];
        let mut registry = build_tool_registry(&config, None);
        assert!(!registry.list_tools().contains(&"bash".to_string()));
        for name in ["bash", "Bash", "shell", "run_shell_command", "powershell"] {
            assert_eq!(registry.resolve_name(name), "powershell", "{name}");
        }

        for prompt in [SYSTEM_PROMPT, CORE_SYSTEM_PROMPT] {
            let prompt = prompt_for_shell(prompt, &config);
            assert!(prompt.contains("powershell") && !prompt.contains("bash"));
            assert!(prompt_for_shell(CORE_SYSTEM_PROMPT, &with_bash()).contains("bash"));
        }
        let core = ToolSelection::resolve(crate::config::ToolProfile::Core, &[], 8192)
            .with_powershell(registry.powershell_is_the_shell());
        let offered = registry.list_tools();
        let offered: Vec<_> = offered.iter().filter(|t| core.exposes(t)).collect();
        assert_eq!(offered.len(), CORE_TOOLS.len(), "{offered:?}");

        let root = std::path::Path::new(".");
        let test = serde_json::json!({ "command": "cargo test" });
        registry.set_policy(config.security.to_policy().into());
        assert!(registry.is_trusted("powershell", &test));
        assert!(registry.denial("powershell", &test, root).is_none());
        for denied in ["bash", "powershell"] {
            config.security.deny_tools = vec![denied.to_string()];
            registry.set_policy(config.security.to_policy().into());
            for called in ["bash", "powershell"] {
                assert!(registry.denial(called, &test, root).is_some(), "{denied}");
            }
        }

        // Next to bash, each has its own rule, as before.
        let mut both = build_tool_registry(&with_bash(), None);
        config.security.deny_tools = vec!["bash".to_string()];
        both.set_policy(config.security.to_policy().into());
        assert!(both.denial("bash", &test, root).is_some());
        assert!(both.denial("powershell", &test, root).is_none());
    }

    #[test]
    fn build_tool_registry_registers_every_built_in_tool() {
        let registry = build_tool_registry(&with_bash(), None);

        // One entry per Phase 1-4 tool registered in build_tool_registry.
        let map = usize::from(cfg!(feature = "repo-map"));
        assert_eq!(registry.count(), 25 + map);
        assert_eq!(registry.has_tool("repo_map"), map == 1);
        for name in [
            "read_file",
            "write_file",
            "edit_file",
            "apply_patch",
            "bash",
            "ls",
            "glob",
            "grep",
            "git_inspect",
            "read_diagnostics",
            "web_search",
            "execute_code",
            "notebook_edit",
            "parse_document",
            "task_manager",
            "session_context",
            "save_memory",
            "http_request",
            "plan",
            "web_fetch",
            "todo_write",
            "ask_user",
            "skill",
            "agent",
            "powershell",
        ] {
            assert!(registry.has_tool(name), "missing tool: {name}");
        }
    }

    /// AT-24 of docs/ask-code-modes.md.
    #[test]
    fn mode_is_for_the_chat_and_for_run_only() {
        let check = |args: &[&str]| {
            let cli = Cli::try_parse_from([&["crustly"], args].concat()).unwrap();
            check_mode_applies(cli.mode, cli.command.as_ref())
        };
        for args in [
            &["--mode", "ask"][..],
            &["--mode", "code", "chat"],
            &["run", "--mode", "ask", "why?"],
            &["auto-plan", "goal"],
            &["architect", "goal"],
        ] {
            assert!(check(args).is_ok(), "{args:?}");
        }
        for args in [
            &["auto-plan", "--mode", "ask", "goal"][..],
            &["--mode", "ask", "auto-plan", "goal"],
            &["architect", "--mode", "code", "goal"],
        ] {
            assert!(check(args).is_err(), "{args:?}");
        }
        assert!(Cli::try_parse_from(["crustly", "--mode", "plan"]).is_err());
    }

    #[tokio::test]
    async fn connect_configured_mcp_servers_returns_empty_status_with_no_servers() {
        let config = crate::config::Config::default();
        let mut registry = build_tool_registry(&crate::config::Config::default(), None);

        let status = connect_configured_mcp_servers(&mut registry, &config).await;

        assert!(status.is_empty());
    }

    #[tokio::test]
    async fn connect_configured_mcp_servers_records_failure_for_unreachable_server() {
        let mut config = crate::config::Config::default();
        config.mcp.servers.push(crate::config::McpServerConfig {
            name: "broken".to_string(),
            command: "definitely-not-a-real-binary".to_string(),
            args: vec![],
            expose: crate::config::McpExpose::Always,
            read_only_tools: vec![],
        });
        let mut registry = build_tool_registry(&crate::config::Config::default(), None);

        let status = connect_configured_mcp_servers(&mut registry, &config).await;

        assert_eq!(status.len(), 1);
        assert_eq!(status[0].server.name, "broken");
        assert!(!status[0].connected);
        assert!(status[0].error.is_some());
    }

    /// AC-15: a local main provider with a cloud fallback is announced; a
    /// local fallback or a cloud main provider is not.
    /// `crustly keyring list` shows where each key comes from, never any
    /// part of it.
    #[test]
    fn keyring_list_never_prints_a_key() {
        use crate::config::credentials::tests::FakeLookup;
        let env_key = format!("{}-{}", "envkey", "abcdefgh12345678");
        let ring_key = format!("{}-{}", "ringkey", "abcdefgh87654321");
        let strata_key = format!("{}-{}", "strata", "abcdefgh00001111");
        let lookup = FakeLookup::default()
            .with_env("OPENAI_API_KEY", &env_key)
            .with_keyring("anthropic_api_key", &ring_key)
            .with_keyring("strata_api_key", &strata_key);
        let mut config: crate::config::Config = toml::from_str(
            "[providers.openai_compatible.strata]\nendpoint = \"http://127.0.0.1:8080\"\n",
        )
        .unwrap();
        crate::config::Config::resolve_provider_api_keys(&mut config, &lookup);

        let report = keyring_report(&config, &lookup).join("\n");
        for k in [&env_key, &ring_key, &strata_key] {
            assert!(!report.contains(k.as_str()), "{report}");
            // Not even the masked tail the old listing showed.
            assert!(!report.contains(&k[k.len() - 4..]), "{report}");
        }
        assert!(
            report.contains("environment variable OPENAI_API_KEY"),
            "{report}"
        );
        assert!(
            report.contains("OS keyring entry anthropic_api_key"),
            "{report}"
        );
        assert!(
            report.contains("OS keyring entry strata_api_key"),
            "{report}"
        );
        let gemini = report.lines().find(|l| l.contains("gemini")).unwrap();
        assert!(gemini.ends_with("none"), "{gemini}");
    }

    #[test]
    fn a_cloud_fallback_of_a_local_provider_is_announced() {
        use crate::llm::provider::OpenAIProvider;
        let local = OpenAIProvider::local("http://127.0.0.1:8080/v1/chat/completions".into());
        let other_local =
            OpenAIProvider::local("http://192.168.1.5:1234/v1/chat/completions".into());
        let cloud = OpenAIProvider::new(format!("{}-{}", "cloud", "key-3333"));

        let warning = local_fallback_warning(&local, &cloud).expect("a warning");
        assert!(warning.contains("is sent to"), "{warning}");
        assert!(local_fallback_warning(&local, &other_local).is_none());
        assert!(local_fallback_warning(&cloud, &local).is_none());
    }
}

#[cfg(test)]
mod memory_cli_tests {
    use super::*;

    #[test]
    fn scope_flags_accept_three_values_and_refuse_others() {
        assert!(parse_scope("all").is_ok());
        assert!(parse_scope("global").is_ok());
        assert!(parse_scope("project").is_ok());
        assert!(parse_scope("everywhere").is_err());
    }

    #[test]
    fn display_path_drops_the_windows_verbatim_prefix() {
        assert_eq!(
            display_path(std::path::Path::new(r"\\?\C:\work\repo")),
            r"C:\work\repo"
        );
        assert_eq!(
            display_path(std::path::Path::new("/home/me/repo")),
            "/home/me/repo"
        );
    }

    #[test]
    fn memory_lines_show_a_short_id_scope_category_and_text() {
        use crate::memory::model::{
            Memory, MemoryCategory, MemoryScope, MemorySource, MemoryStatus,
        };
        let memory = Memory {
            id: uuid::Uuid::parse_str("3f2a9c1e-0000-4000-8000-000000000000").unwrap(),
            scope: MemoryScope::Global,
            category: MemoryCategory::Preference,
            content: "Prefers tabs".to_string(),
            source: MemorySource::User,
            importance: 3,
            status: MemoryStatus::Active,
            superseded_by: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
            last_recalled_at: None,
            recall_count: 0,
            expires_at: None,
        };
        let line = memory_line(&memory);
        assert!(line.starts_with("3f2a9c1e  global"), "{line}");
        assert!(line.ends_with("Prefers tabs"), "{line}");
    }

    /// `reject` deletes without asking, so it refuses a memory that is not
    /// waiting for review.
    #[tokio::test]
    async fn reject_refuses_a_memory_that_is_not_pending() {
        use crate::db::repository::memory::InsertMemory;
        use crate::memory::model::{
            MemoryCategory, MemoryScope, MemorySource, MemoryStatus, NewMemory, SaveOutcome,
        };
        let dir = tempfile::tempdir().unwrap();
        let mut config = crate::config::Config::default();
        config.database.path = dir.path().join("crustly.db");
        let db = crate::db::Database::connect(&config.database.path)
            .await
            .unwrap();
        db.run_migrations().await.unwrap();
        let store = crate::memory::MemoryStore::new(
            db.pool().clone(),
            crate::config::MemoryConfig::default(),
        );
        let SaveOutcome::Created(active) = store
            .save(NewMemory {
                content: "Prefers tabs".into(),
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
            panic!("saved");
        };
        let pending = uuid::Uuid::new_v4();
        crate::db::repository::MemoryRepository::new(db.pool().clone())
            .insert(
                &InsertMemory {
                    id: pending,
                    scope: MemoryScope::Global,
                    category: MemoryCategory::Preference,
                    content: "Prefers spaces".into(),
                    content_hash: format!("pending-{pending}"),
                    source: MemorySource::Extracted,
                    importance: 3,
                    status: MemoryStatus::Pending,
                    session_id: None,
                    expires_at: None,
                    now: chrono::Utc::now(),
                },
                "extractor",
            )
            .await
            .unwrap();

        let refused = cmd_memory(
            &config,
            MemoryCommands::Reject {
                id: active.to_string(),
            },
        )
        .await;
        assert!(refused.is_err());
        assert!(store.get(active).await.unwrap().is_some(), "not deleted");

        cmd_memory(
            &config,
            MemoryCommands::Reject {
                id: pending.to_string(),
            },
        )
        .await
        .unwrap();
        assert!(store.get(pending).await.unwrap().is_none());
    }

    /// `memory status` reports the recall mode and extraction as configured,
    /// not fixed values.
    #[test]
    fn memory_status_reports_semantic_recall_and_extraction_when_on() {
        use crate::memory::model::{
            Memory, MemoryCategory, MemoryScope, MemorySource, MemoryStatus,
        };
        let project = crate::memory::project::ProjectIdentity {
            id: "a".repeat(64),
            root: std::path::PathBuf::from("/work/p"),
            name: "p".into(),
            remote_url: None,
        };
        let memory = |source, status| Memory {
            id: uuid::Uuid::new_v4(),
            scope: MemoryScope::Project("a".repeat(64)),
            category: MemoryCategory::Fact,
            content: "x".into(),
            source,
            importance: 3,
            status,
            superseded_by: None,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
            last_recalled_at: None,
            recall_count: 0,
            expires_at: None,
        };
        let memories = vec![
            memory(MemorySource::Extracted, MemoryStatus::Active),
            memory(MemorySource::Extracted, MemoryStatus::Pending),
            memory(MemorySource::User, MemoryStatus::Archived),
        ];

        let off = crate::config::Config::default();
        let text = memory_status_lines(&off, &project, &memories, None).join("\n");
        assert!(text.contains("Recall:            keyword,"), "{text}");
        assert!(text.contains("Extraction:        off"), "{text}");
        assert!(text.contains("(1 superseded or archived)"), "{text}");

        let mut on = crate::config::Config::default();
        on.memory.extraction.enabled = true;
        on.memory.extraction.review = true;
        let embedding = Some(("nomic-embed-text".to_string(), 1, 1));
        let text = memory_status_lines(&on, &project, &memories, embedding).join("\n");
        assert!(text.contains("keyword and semantic"), "{text}");
        assert!(
            text.contains("Extraction:        on, every 6 user messages"),
            "{text}"
        );
        assert!(text.contains("review on"), "{text}");
        assert!(
            text.contains("2 extracted in the last 30 days, 1 waiting for review"),
            "{text}"
        );
    }
}
