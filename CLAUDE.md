# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

Crustly is a terminal AI coding assistant written in Rust (MSRV 1.101, edition 2021; CI builds on stable), focused on performance, low resource use and local models. It began as a Rust reimplementation of Crush and now follows its own direction: do not aim for parity. Tokio, a Ratatui/Crossterm TUI, and SQLite through sqlx (WAL mode).

LLM providers live in `src/llm/provider/` and are chosen by `factory::create_provider` from the config: Anthropic, OpenAI, Gemini (also serves Gemma), Azure, Qwen, native Ollama (`ollama` feature), and llama.cpp in-process (`llama-cpp` feature, ADR 0005). Named OpenAI-compatible endpoints (`[providers.openai_compatible.<name>]`, e.g. Strata; `[providers] primary` picks the main provider by name) are served by `OpenAIProvider` in strict mode (`openai_compatible.rs`, `sse.rs`, ADR 0007, `docs/guides/STRATA_GUIDE.md`); `crustly openai-compatible list|doctor|metrics` diagnose them (`capability.rs`, `runtime_metrics.rs`: reported only, never on the request path). AWS Bedrock exists only as a config entry and an `aws-bedrock` feature; there is no Bedrock provider implementation.

## Commands

```bash
cargo build                         # default features include gguf-management
cargo run                           # interactive TUI
cargo run -- -d                     # debug logging to .crustly/logs/ (silent otherwise)
cargo run -- run "What is Rust?"    # one-shot, non-interactive
cargo run -- init                   # write a default config
cargo run -- db init | db stats
cargo run -- project init --dry-run --no-llm   # project profile; also `project map|status|clean`
cargo run -- memory status          # long-term memory; `memory --help` lists the rest
```

### Tests and checks (what CI runs)

CI tests with `--features openai,aws-bedrock,ollama,llama-cpp,llama-cpp-llguidance,profiling` (Windows CI: `ollama`). The `llama-cpp*` features compile vendored llama.cpp and need cmake plus a C++ toolchain; without them, use the rest:

```bash
F=openai,aws-bedrock,ollama,profiling
cargo test --features $F                                  # full suite (slow: several minutes)
cargo test --features $F --test memory_semantic_test      # one integration test file
cargo test --features $F --lib -- memory::recall          # unit tests of one module
cargo test --features $F --test memory_code_knowledge_test -- --ignored   # ignored tests
cargo clippy --lib --bins --tests --features $F -- -D warnings            # CI's clippy
cargo fmt --all -- --check
cargo bench --bench memory_recall                         # criterion; also `database`, `parallel_tool_dispatch`
```

- Never use `--all-features` (CONTRIBUTING.md still suggests it): it also enables the llama.cpp GPU backends (`llama-cpp-cuda`, `-metal`, `-vulkan`, `-rocm`, `-opencl`, `-mkl`), each of which needs its GPU SDK.
- Code in `src/llm/provider/llama_cpp*.rs` only compiles with `llama-cpp`. Keep pure logic in ungated modules (e.g. `provider/prompt_cache.rs`) so it is tested without cmake.
- Ignored tests need external services: a running Ollama with a tool-capable model (provider tests), `CRUSTLY_BENCH_OLLAMA_URL`/`CRUSTLY_BENCH_MODEL` (embedding benchmark in `tests/memory_benchmark_test.rs`), `CRUSTLY_TEST_OKF_MCP` (path to a real okf-mcp), `CRUSTLY_TEST_STRATA_ENDPOINT` (a running Strata for `tests/strata_real_test.rs`, RS-01…RS-14, run with `--test-threads=1`, and `tests/strata_agentic_test.rs`, the AC-08 report, `CRUSTLY_TEST_STRATA_RUNS`), `CRUSTLY_TEST_VISION_PROVIDERS` (names of configured providers whose model must read a picture, `vision_probe.rs`).

## Architecture

### One request, end to end

1. The TUI (`src/tui/app.rs` holds state and key handling; `render/` draws, one module per zone and per screen; `runner.rs` owns the terminal loop) or `crustly run` (`src/cli/mod.rs`, which also builds the services from config) calls `AgentService` (`src/llm/agent/service.rs`).
2. `service/run.rs` (`AgentRun`) runs rounds: call the model, consult the `RoundMiddleware` chain (`middleware.rs`: limits, loop guards), run the requested tools in `service/tool_round.rs` (approval gate, independent calls in parallel via `join_all`), feed the results back. A request that changed files ends with the project's checks (`service/gate.rs`).
3. Before each call, `budget.rs` measures the fixed cost (system prompt plus tool schemas, tiktoken `cl100k`, calibrated from the provider's counts) against the window; `compaction.rs` frees room in three tiers: elide old tool output, replace images of earlier messages by notes, then drop older messages (keeping the last 10) behind a summary and a `CompactionRecord`.
4. `tool_profile.rs` decides which tool schemas a request carries: `[tools] profile = core | full | auto` (auto is full from 32k-token windows), plus `[[mcp.servers]] expose` per MCP server.
5. `[fallback]` names a provider that takes the round when the main one errors or overflows; `[router]` sends a prompt to a fast/balanced/powerful model by its wording (`tui/prompt_analyzer.rs`).
6. Sub-agents: the `agent` tool runs a child `AgentService` (`service/subagents.rs`) with a profile (`profiles.rs`, `[subagents.profiles]`).

Each provider converts `ContentBlock`s to its own wire format (`openai.rs`, `ollama.rs`, `qwen.rs`, `gemini.rs`, `anthropic.rs`). A new block kind, or a new combination (text sent alongside tool results was once dropped by three of them), must be handled in every converter. OpenAI-style message content is a string, or a list only when there is an image (`provider/chat_content.rs`): some servers accept nothing else.

### Images

`docs/guides/IMAGES_GUIDE.md`, ADR 0013. `src/attachments/` checks and copies an image into `attachments/` next to the database; the conversation holds an `AttachmentRef`, never the bytes. Before each model call `llm/agent/images.rs` decides (`plan_images`: `[privacy] allow_images`, whether the model reads images, limits), then puts the bytes into the request, not the context (`resolve_images`). A converter that meets an unresolved reference returns an error. A model reads images according to `Provider::vision` (a `Cap`); the user's answer to "does it?" is kept in memory under a `VisionKey`. New entry points pass images in `RequestOptions::attachments`. TUI: `tui/attachments.rs`; `/visual-debug`: `llm/agent/visual.rs`, restricted through `RequestOptions` (`read_only`, `allowed_tools`), not by its prompt. No decoding or encoding on the UI thread.

### Memory

- **Files:** `llm/agent/project_memory.rs` puts the project's notes (`AGENTS.md`, `CLAUDE.md`, `CRUSTLY.md`, `.crustly/memory.md`) into the system prompt within a budget, and appends to `.crustly/progress.md`.
- **Long-term memory** (`src/memory/`; design in `docs/improve-memory.md`, ADR 0006): `MemoryStore` (`memory/mod.rs`) is the API. `save` applies the write rules (validation, secret scan, de-duplication by content hash, reinforcement, `replaces`); `recall` builds a per-request block (FTS5 bm25, plus embedding similarity when `[memory.embeddings]` is set; budget `min(recall_max_tokens, window / 16)`) that is sent with the message and never stored in the conversation. Around it: `semantic.rs`/`embed.rs` (embeddings and their background worker), `extraction.rs` (learning memories from conversations, off by default), `consolidate.rs`, `paths.rs` (path-scoped memories appended to tool results), `anchors.rs`/`code_knowledge.rs` (memories anchored to code through okf-mcp from okf-rs 0.8.0 or newer, optional), `transfer.rs` (export/import). SQL is in `src/db/repository/memory.rs`.
- Memory must never fail a request: on the request path, memory errors are logged and the request carries on without it.
- Entry points: the `save_memory`, `search_memory` and `forget_memory` tools, `crustly memory ...`, and the TUI commands `/remember`, `/forget`, `/memory`, `/memories`.

### Project profile and repo map

`src/project/` (design in `docs/project-intelligence.md`, ADR 0009) must not use `crate::llm::provider` (`scripts/check-project-layering.sh`, which also checks `src/git/`); the only model call, component descriptions, is in `llm/agent/project_annotator.rs`.

- **`/init`** (`cli/project.rs`, `tui/project.rs`): `init::prepare` lists files (`inventory.rs`), reads manifests, task files and workflows (`manifest/`, `workflow.rs`, `discovery.rs`) and gives a `Plan` to review; `Plan::commit` writes `.crustly/project.json` (`profile.rs`) and a hashed block in `AGENTS.md` (`block.rs`) atomically with backups (`write.rs`). `check.rs` is `--check`.
- **Repo map** (feature `repo-map`, default): `symbols/` extracts definitions and references with tree-sitter, `index.rs` caches them in `.crustly/cache/`, `map/` ranks and renders within a token budget. Used by `/map`, the `repo_map` tool and, when `[repo_map] in_prompt` is set, `service/base_map.rs`, which freezes the text for the session so the prompt prefix stays cached.
- Repository text (READMEs, names, values) is untrusted: it goes through `text_filter.rs` before any prompt or `AGENTS.md`. Output must be deterministic.

### Other subsystems

- **Plan mode:** the domain model is in `src/plan/` at the crate root, not under `tui/`, to avoid circular dependencies (ADR 0004). `[plan_mode] mode` sets what asks: Interactive, AutoPlan or FullAuto.
- **Authorization:** every tool call passes `gate` in `llm/agent/authorization.rs`, with the run's `RunAuthority` (chat, approved plan, approved proposal). Never decide approvals elsewhere, and never read a scope back from a file or the database.
- **Architect / Editor** (`docs/architect-editor.md`, ADR 0010): `llm/agent/proposal.rs` (validation, hash, `ApprovedProposal`), `llm/agent/architect.rs` (`Workflow`), `tools/submit_proposal.rs`; entry points `tui/architect.rs` and `cli/architect.rs`. A proposal is a `PlanDocument` with `architect` set; it is never written to the project directory.
- **Ask / Code** (`docs/ask-code-modes.md`, ADR 0014): `RequestOptions::mode`, with prompt and commands in `llm/agent/chat_mode.rs`, the TUI part in `tui/chat_mode.rs`, and `--from-chat`'s brief in `llm/agent/handoff.rs`. A read-only request (Ask, Plan view, architect, read-only sub-agents) runs only calls whose tool returns true from `Tool::is_read_only` (default false; `ToolRegistry::read_only_refusal`, checked in the tool round and in `execute`), and never a shell or the network.
- **Git** (`src/git/`, `docs/git-checkpoints.md`, ADR 0012): `GitService` is the entry point. Checkpoints are private refs `refs/crustly/<id>/…`; `llm/agent/edit_set/recorder.rs` records what each call wrote, and undo and commits use only that, never a diff, to say what is Crustly's. Read the repository through `git2`; only `git/exec.rs` starts `git`, for the final commit. `git/policy.rs` classes git operations; a destructive one needs its own confirmation (`service/git_gate.rs`), in every mode. The `crustly` binary stands in for `git` in the agent's processes (`git/wrapper.rs`, first thing in `main`). `src/git/` must not use `crate::llm::provider`: the message is asked for in `llm/agent/commit.rs`. A new shell-like tool must pass `ToolExecutionContext.env_vars` to its processes. Commands: `tui/git.rs`, `cli/git.rs`.
- **Verification** (`docs/verification-engine.md`, ADR 0011): `src/verification/` runs a project's checks (`.crustly/verification.toml`) and must not use `crate::llm`, `crate::tui` or `crate::db`. `llm/agent/service/gate.rs` connects it to requests: `Verifier` (per session: trust, last report) and `RunGate` (per request: edit set, corrections, verdict). Entry points `cli/verify.rs`, `tui/verify.rs`. Only a person gives trust; the verdict is never taken from a model.
- **Shell:** `[tools] shell` (auto: PowerShell on Windows, `bash` elsewhere). When it is PowerShell, `bash` is not registered and every list, alias or rule that names `bash` means `powershell` (`ToolRegistry::powershell_is_the_shell`, `ToolSelection::with_powershell`, `prompt_for_shell`).
- **Security:** `src/llm/tools/sandbox.rs` (path boundaries, symlink and `..` escapes, `security.allow_bash`, composable `AndPolicy`), `ssrf_guard.rs` (private and loopback targets refused by `web_fetch` and `http`), and the approval callback (`build_approval_callback` in `cli/mod.rs`).
- **Approvals in the TUI:** `tui/approvals.rs`, a queue shown over any screen, not an `AppMode` (ADR 0015). The keys and `/` commands are the table in `tui/keymap.rs`, from which the help and the status bar are made; colours come from `tui/theme.rs` only (a test refuses `Color::` in `render/`); `tui/layout.rs` gives the zones for a terminal size. `tui/transcript.rs` holds the live reply (from `AgentEvent`s, `llm/agent/service/events.rs`: every `ToolStarted` has one `ToolFinished`) and the scroll anchor; `tui/session_log.rs` what the drawer shows of a session; `tui/queue.rs` the messages typed during a reply; `tui/menu.rs` the `/` and `@` menus; `tui/settings.rs` the Settings screen, which writes the user config through `config/ui.rs`; `tui/models.rs` the Models screen (a tab for Ollama, one for llama.cpp) and the downloads, which belong to the application and not to the screen; `tui/mcp.rs` the `/mcp` screen. A model or the tools change only while no answer runs (`App::is_idle`). Text of messages, files and commands is drawn through `Theme::verbatim`: `[ui] ascii` rewrites every other symbol in `Theme::finish`. `render/` reads `App` only, no file or query (a test checks).
- **MCP:** `src/mcp/client.rs`, JSON-RPC over stdio; `[[mcp.servers]]` tools are registered as `mcp__<server>__<tool>`. Never show or log the arguments of a server: one can be a token.

## Database and migrations

- Migrations in `migrations/` are embedded at compile time and run at startup (`Database::run_migrations`). sqlx checks a SHA-384 checksum of each applied file, so never edit a migration that has shipped: add a new one. `.gitattributes` keeps them LF, and `run_migrations` accepts a checksum recorded with the other line endings.
- Tables: `sessions`, `messages`, `plans`, `plan_tasks`, `files`, `compaction_records`, `tool_executions`, `attachments` (images of messages; the files are in `attachments/`, deleted after their rows); memory: `memories` (FTS5 index `memories_fts`), `memory_events` (audit trail, no content), `memory_projects`, `memory_embeddings`, `memory_extraction_state`, `memory_paths`, `memory_sources`, `memory_anchors`; git: `git_checkpoints`, `git_changes`, `git_operations`. `episodic_memories` and `codebase_index` are legacy and unused.
- Writes that can meet `SQLITE_BUSY` under concurrency go through the `retry_db_*` helpers (`src/db/retry.rs`).

## Configuration

Layers merged key by key, lowest first: defaults, the user config (`~/.config/crustly/config.toml`; `%APPDATA%\crustly\config.toml` on Windows; `crustly.toml` in the same directory is read when there is no `config.toml`; always go through `Config::system_config_path`), the project's `.crustly/config.toml` (cwd or an ancestor), `./crustly.toml`, environment variables. API keys, for every provider: environment variable, then OS keyring entry `<provider>_api_key`, then `api_key` in the config (`config/credentials.rs`, ADR 0008); never log a key. `config.toml.example` documents the keys. Bad memory settings fall back to defaults (`MemoryConfig::sanitized`) instead of stopping startup.

## Conventions

- **Adding a tool:** implement `Tool` (`src/llm/tools/trait.rs`; `requires_approval_for` and `approval_preview` make approval depend on the input; `is_read_only` lets it run in read-only requests), register it in `registry.rs`, and list it under its phase comment in `tools/mod.rs`. Every schema is sent with every request, which matters on small local windows: only `CORE_TOOLS` in `tool_profile.rs` are offered on the core profile.
- **Errors:** `anyhow::Result` in application code, `thiserror` for typed errors; log with `tracing`.
- **No secret-shaped literals** (API-key-like strings) in source or tests: GitHub push protection rejects the push. Build such fixtures at runtime.
- **Generated knowledge:** a post-commit hook (`.githooks/`, installed by `scripts/setup-graphify-hooks.sh`) commits a refresh of `docs/graph/` after commits that touch `*.rs` or `Cargo.*`, so an extra commit appears; `GRAPHIFY_SKIP_HOOK=1` skips it. `okf-rs generate` rewrites most of `knowledge/` (each file records the generator version): commit it on its own.
- **HTTP clients** start from `utils::http::build(|b| …)` or `client()`, never `reqwest::Client::builder()` or `new()`, which fail when the system's root certificates cannot be read.
- **TLS** is rustls everywhere (`reqwest`'s `rustls` feature; `sqlx` has none): a dependency that brings `native-tls` or `openssl-sys` back breaks the Linux binaries, which `scripts/release/check-linux-binary.sh` checks.
- **Releases** (`.github/workflows/release.yml`, `docs/development/RELEASING.md`): draft first, published once the three archives (Linux x86_64 and arm64, Windows) are tested. macOS is in neither CI nor the releases: its users compile from source. The Linux binaries are linked by `cargo-zigbuild` for glibc 2.28. `scripts/release/smoke_test.py <binary>` sends a prompt to a mock server.
- Architecture checks: `scripts/validate-architecture.sh`, `check-architecture-drift.sh`, `analyze-module-coupling.sh`.

<!-- okf-rs:begin -->
@AGENTS.md
<!-- okf-rs:end -->
