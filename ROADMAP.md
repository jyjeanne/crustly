# Crustly Roadmap

**Current Version:** 0.6.1 — December 2026
**Author:** Jeremy JEANNE

**Related strategy docs:** [`docs/plans/differentiation-strategy.md`](./docs/plans/differentiation-strategy.md) (competitive positioning — depth over breadth), [`docs/guides/SECURITY_MODEL.md`](./docs/guides/SECURITY_MODEL.md) (permission engine, compared to OpenCode's), [`docs/plans/gguf-support.md`](./docs/plans/gguf-support.md) (direct GGUF loading evaluation, conditional Go/No-Go), [`docs/plans/gguf-management.md`](./docs/plans/gguf-management.md) (GGUF model-management improvement plan, informed by a `llamastash` feature analysis — full design/rationale for the v0.5.3 milestone below)

---

## Completed Milestones

### v0.1 — Foundation
- Ratatui TUI with streaming chat, plan mode, tool approval dialogs
- Anthropic provider with streaming, tool use, and cost tracking
- SQLite persistence (sessions, messages, plans)
- Phase 1 tools: `read_file`, `write_file`, `edit_file`, `bash`, `ls`, `glob`, `grep`

### v0.2 — Multi-Provider & Advanced Tools
- OpenAI provider (GPT-4, GPT-3.5, OpenAI-compatible endpoints)
- Local LLM support via LM Studio and Ollama
- AWS Bedrock provider (`--features aws-bedrock`)
- Phase 2 tools: `web_search`, `execute_code`, `notebook_edit`, `parse_document`
- OS keyring integration for secure API key storage

### v0.3 — Workflow & Intelligence
- Phase 3 tools: `plan`, `task`, `context`, `http_request`
- Smart model routing (keyword-based tier selection, no API call)
- Parallel tool dispatch via `join_all` (≥40% faster on concurrent reads)
- Tool result caching with TTL for read-only tools
- Provider failover (auto-retry on secondary provider on rate-limit / timeout)
- Sandbox & permission policy (path boundary enforcement, bash allowlist, `AndPolicy`)
- Episodic memory (past session summaries injected into new context)
- Context compaction at 80% window capacity

### v0.4 — Claw Code Parity & Reasoning
- Reasoning / thinking display (Anthropic extended thinking, DeepSeek-R1, QwQ-32B via `<think>` tags)
- Codebase index with file watcher (`notify` crate, symbol index, FTS search). Never wired up; removed in v0.6.0
- MCP tool server integration (`[[mcp.servers]]` config, auto-registered at startup)
- Phase 4 tools: `web_fetch`, `todo_write`, `ask_user`, `skill`, `agent`, `powershell`
- `SubAgentLauncher` trait — decoupled sub-agent spawning with recursion guard

### v0.4.2 — Native Ollama Integration
- Native Ollama provider (`--features ollama`, built on [`ollama-rs`](https://github.com/pepperoni21/ollama-rs)) talking directly to `/api/chat`, alongside the existing OpenAI-compatible route
- Runtime performance metrics — tokens/sec, model load time, warm/cold-start — surfaced in the TUI header and under each reply; provider identity badge in the header for every configured provider
- `Ctrl+D` **Model Download dialog** — pick or type a model, pull with a live progress bar, cancel with `Esc`, without leaving the TUI
- Model management CLI: `crustly ollama list|pull|rm|show|embed`
- `keep_alive` / `num_ctx` control; `OLLAMA_HOST`/`OLLAMA_MODEL` env vars
- See [`docs/plans/ollama-integration.md`](./docs/plans/ollama-integration.md) for the full design and implementation status

### v0.5 — Gemini Provider & Claude Code / Qwen Compatibility
- Native Google Gemini provider (streaming, function calling, vision, extended thinking, structured output) — also serves Gemma 3/4 through the same API
- `apply_patch` tool: Codex-compatible multi-file patch support (22nd built-in tool)
- Tool name alias layer plus `file_path`/`directory`/`shell` argument compatibility for Claude Code and Qwen-trained models
- `grep` regex-by-default, `.gitignore`-aware `grep`/`glob`, hardened Qwen Hermes tool-call parsing
- Prior-read enforcement for `edit_file`/`write_file`/`apply_patch`
- Bug fixes: macOS symlinked-root path boundary check, `pulldown-cmark` 0.13 markdown renderer compatibility
- Completed `ratatui` 0.28 → 0.30 upgrade, migrating off unmaintained `tui-textarea`

### v0.5.2 — Local-Model Reliability & Per-Model Tuning
Hardening pass from end-to-end agentic testing against local Ollama models (qwen2.5-coder, gemma4, ornith):

- **Per-model Ollama settings** — `[providers.ollama.models."<name>"]` blocks for sampling (`temperature`/`top_p`/`top_k`), `num_ctx`, and `keep_alive`, with field-by-field fallback to the provider-level values. The per-model `num_ctx` is coupled to `context_window`, so the window compaction budgets against and the window Ollama allocates can never drift. One shared construction path is used at startup and by the `Ctrl+W` model switch
- **Approval semantics overhaul** — `security.allow_bash` is a no-prompt shortcut, not a wall: non-allowlisted commands and shell-operator chains (`mkdir x && cd x && cargo init`) reach the approval prompt (full command shown verbatim) and the user's approval runs them; operator commands are never auto-trusted, and Plan/read-only mode still rejects them
- **Reasoning-only answer fallback** — models that answer entirely in the thinking channel no longer produce blank messages: the reasoning is shown with a clear notice (display-only, never fed back into model context)
- **Fenced-JSON tool-call recovery** — tool calls printed as ```json blocks inside prose (qwen retry pattern) are recovered and executed; strict offered-tool/explicit-arguments matching, bare inline JSON is never executed
- **`--model` CLI flag** — one-shot default-model override for any command
- **Fixed:** the "Message not found" crash that broke every `crustly run` (sqlx-sqlite doesn't auto-commit `INSERT ... RETURNING` on a WAL pool — message creation now commits an explicit transaction); the tool-loop detector falsely aborting distinct path-based calls (wrong input key in the signature); `Ctrl+W` rebuilding a bare provider that dropped the entire `[providers.ollama]` config; TUI timestamps rendered in UTC instead of local time; `Ctrl+K` deleting messages out from under an in-flight response; raw-JSON model-not-found errors replaced with actionable guidance; chat input text rendering underlined (textarea cursor-line default style)

### v0.5.3 — In-Process llama.cpp Provider
The GGUF-loading backlog item below shipped: `providers.llama_cpp` loads a
`.gguf` file directly into the Crustly process via `llama-cpp-2`, no Ollama
daemon or server of any kind. Delivered across 10 phases plus a follow-up
grammar-constrained tool-calling phase — see
[`docs/plans/llama-cpp-integration.md`](./docs/plans/llama-cpp-integration.md) §0.0
for the phase-by-phase record.

- Worker-thread architecture (one dedicated OS thread per provider instance,
  per [ADR 0005](docs/architecture/decisions/0005-llama-cpp-in-process-worker-thread.md)),
  non-streaming and streaming completion, sampling/context/chat-template
  parity with the other providers
- Tool calling via the shared `tool_call_recovery` module (same mechanism
  native Ollama falls back to), optionally upgraded to a syntax guarantee
  via grammar-constrained decoding (`--features llama-cpp-llguidance`,
  `llguidance`/`toktrie`) — a mid-stream sampler swap wired directly into
  the decode loop, hardened through two rounds of code review (false-positive
  hijack trigger, sampler-state loss on swap, an O(n²) trigger-scan
  regression)
- Six optional GPU backend features (`llama-cpp-cuda`/`-metal`/`-vulkan`/`-rocm`/`-opencl`/`-mkl`)
- Local model management: `Ctrl+G` TUI dialog and `crustly llama-cpp list|pull|rm` CLI,
  `hf:org/repo/file.gguf` shorthand downloads with SHA-256 verification
- Idle-unload (`providers.llama_cpp.idle_unload_secs`)
- Full guide (`docs/guides/LLAMA_CPP_GUIDE.md`) and README coverage

**Still open:** end-to-end verification against a real `.gguf` model and
live terminal session — this sandbox has never had one available. The
design/safety reasoning (documented in the plan's §0.0 Phase 4b entry) is
judged sound enough to ship unverified, but a real run is the next step for
whoever has a model and terminal to try it against.

### v0.5.3 — GGUF Model Management
**Full design/rationale:** [`docs/plans/gguf-management.md`](./docs/plans/gguf-management.md)
— informed by a feature analysis of [`llamastash`](https://github.com/llamastash/llamastash),
scoped to what's portable without adopting its daemon/launcher/proxy architecture (Crustly
already runs inference in-process, see the in-process llama.cpp entry above). Follows the same
point-release pattern as v0.4.2 (Native Ollama Integration) and v0.5.2 (Local-Model
Reliability): focused follow-up hardening on a subsystem that just shipped, ahead of v0.6's
unrelated stability/DX work. Items below are ordered by the plan's own priority (§4 gap
analysis), not by phase number — highest-value/most-blocking first. Six execution milestones
(DP1–DP6, ~29 dev-days total) map onto the groupings below; see the plan's §8 for file-level
tasks and acceptance criteria per item.

**Foundation — unblocks everything else below (DP1):**
- [x] **Decouple GGUF file management from the `llama-cpp` build feature** — `list`/`pull`/`rm`
  no longer require the cmake/C++ toolchain; new `gguf-management` feature carries just the
  management code (plus `sha2`), joins both `default` and `all-llm`, and `llama-cpp` depends
  on it so nothing regressed. Also decoupled the TUI Ctrl+G dialog's list/download/delete and
  the Model Info panel's quantization hint, which the source plan hadn't originally scoped in
  but turned out to need the same fix. Verified: zero `llama-cpp-2`/`-sys-2` in the dependency
  tree under `--features gguf-management`; 834/834 tests pass there, 851/851 under
  `--features llama-cpp`, 883/883 under `all-llm` — no regressions
- [x] **Pure-Rust GGUF header metadata parser** (`src/llm/provider/gguf_metadata.rs`, zero new
  dependencies) — real architecture/parameter-count/quantization (layered: precise
  `general.file_type` → coarser tensor-type mode → filename guess as last resort)/context-length/
  chat-template-presence, wired into `LocalGgufModel` and its TUI mirror. Hardened: every declared
  string/array length validated against a cap before any allocation, a 256 MiB cumulative budget
  backstops the per-value caps, any structural problem returns `None` for the whole file rather
  than a panic or partial/corrupt result. 13 new tests, 847/847 total under `gguf-management`

**Core management (DP2–DP4):**
- [x] **Memory/VRAM footprint estimate** (`gguf_metadata::estimate_memory_bytes`) — weights + KV-cache
  term when the header has enough attention geometry, weights-only (explicitly labeled) otherwise;
  shown in `crustly llama-cpp list` as `"~4.9 GB"`/`"~4.9 GB (weights only)"`, advisory only
- [x] **Multi-source discovery** — `providers.llama_cpp.extra_model_paths` (extra scanned
  directories) and `scan_ollama_models` (reads Ollama's manifest tree —
  `<dir>/manifests/{host}/{namespace}/{model}/{tag}` — verified against Ollama's own source rather
  than assumed, resolving each manifest's model-weights layer to its blob and a real `name:tag`
  display name, not a raw blob-store scan). HuggingFace/LM Studio well-known-cache auto-scan
  explicitly deferred (both need a properly bounded recursive walker a flat scan can't provide —
  see `docs/plans/gguf-management.md` M3's scope note)
- [x] **Deduplication** — canonical-path collapsing (symlinks, and two Ollama manifest tags sharing
  one blob — names combine rather than one being dropped) and split-GGUF
  (`-00001-of-00005.gguf`) unification with summed size, handling a partial/incomplete group
  honestly
- [x] **`mmproj` pairing** — vision/audio projector files (detected via the header's
  `clip.has_vision_encoder`/`clip.has_audio_encoder`, verified against llama.cpp's own source;
  filename fallback only when the header can't be read) shown attached to their base model
  (`"model.gguf (+ mmproj)"`) via a conservative exact-core-name match within one directory —
  ambiguous or cross-directory candidates are left standalone (`"[mmproj]"`) rather than guessed
- [x] **Download hardening** — disk-space precheck (new `sysinfo` dependency — the one new Cargo
  dependency across M0–M6, no stable stdlib API exists for free-space queries), `@revision`
  pinning on the `hf:org/repo/file.gguf@revision` shorthand, and `Range`-header resume (checksum
  verification correctly covers the whole file across a resume, not just the newly-streamed part)
- [x] **Agent-facing `--json` CLI contract** — `crustly llama-cpp list --json` (versioned
  `schema_version`, dedicated DTO decoupled from the internal `LocalGgufModel`) and documented exit
  codes (10 no such file, 11 disk space, 12 checksum, 13 network, 14 feature not compiled in) on
  `list`/`pull`/`rm`, scoped to `llama-cpp` subcommands only — reuses Crustly's own existing error
  *messages* as the taxonomy rather than inventing new numeric meanings
- [x] **TUI enhancements** — Ctrl+G dialog shows `display_name`/architecture/parameter-count/native
  context/memory-estimate/mmproj pairing (previously showed the raw filename even for
  Ollama-sourced/merged entries — fixed as part of this pass); Ctrl+O panel adds native
  context-length and chat-template-present rows (its quantization row already used the
  header-parsed value as of M1)

**Hardware-aware local model selection (DP6 — new since the plan's Update 3):**
- [x] **Hardware detection & display** — best-effort GPU vendor/VRAM + system RAM probe
  (`nvidia-smi`/`rocm-smi`/`system_profiler`/`vulkaninfo`, subprocess-based, no SDK linkage;
  each spawn/parse split so the parse half is unit-tested against captured sample output),
  surfaced in `doctor` and a new host-info row on the Ctrl+G dialog (fetched once per TUI
  session, cached process-wide in a `OnceLock`); display/advisory only, never auto-mutates
  `providers.llama_cpp` config, including a real Windows AMD/Intel GPU probe via the Win32
  DXGI API (`windows` crate, Windows-only target dependency) — cross-compile verified
  (`cargo check`/`build --target x86_64-pc-windows-gnu`, producing a real linked PE32+
  binary) since no Windows machine is available in this development environment to run it
  against actual hardware/drivers; degrades cleanly to CPU-only if that's ever wrong. Its two
  pure logic pieces (PCI vendor ID → vendor, UTF-16 description trimming) are unit-tested on
  Linux directly. NVIDIA-on-Windows goes through the ordinary `nvidia-smi` subprocess path
- [x] **Local hardware-fit filtering** — `Fits`/`Tight`/`Won't fit` labels (plus the context
  length the estimate used, shown alongside) and a `crustly llama-cpp list --best-fit` sort
  over models already on disk, using the memory estimate above against detected hardware;
  same labels shown as a per-row tag in the Ctrl+G dialog. `doctor` gained a finding naming
  the largest already-downloaded model the detected hardware can hold. Explicitly not a
  HuggingFace catalog search

**Diagnostics (DP5, lowest priority — cheap once the above exists):**
- [x] **`crustly llama-cpp doctor`** — structured diagnostics (build feature/GPU backend, `models_dir`
  existence/writability, disk space, `extra_model_paths`/`scan_ollama_models` sanity, and now
  the detected-hardware + largest-fitting-model lines from the two items above), always exits
  0 regardless of findings

**Deferred — tracked in Backlog below, not this milestone:** catalog-based, benchmark-ranked
`recommend` for models not yet downloaded (needs an external CI-maintained benchmark dataset;
disproportionate maintenance burden for now — see the plan's §3 item 5 and Phase M10).

### v0.5.3 — Native `/review` and `/spec` Skills
Closed a gap where the `skill` tool (Phase 4) could load a `SKILL.md` file
but nothing actually routed a typed `/<name>` slash command to it — and
shipped two built-in skills on top of the fix.

- **Generic slash-command → skill routing** — `try_handle_slash_command`
  now resolves any unmatched `/<name>` through the same lookup order
  `SkillTool` uses (project `.crustly/skills/`, `.claude/skills/`,
  user-global, then a built-in fallback tier) before falling through to a
  plain chat message. Runs off `spawn_blocking` since it does filesystem
  walks, matching `SkillTool::execute`'s existing pattern — a fix applied
  after `/code-review` caught the first version blocking the TUI's
  draw/handle-key loop on every submitted `/word`
- **Built-in skill fallback tier** — a small set of skills ship compiled
  into the binary via `include_str!`, so they work in any project with
  zero setup; always overridable by a project/user file of the same name.
  `list_skills()` surfaces them the same way it does file-based skills,
  deduplicating against any shadowing override
- **`/review`** — multi-pass automated code review of the current diff, a
  PR, a branch, or a path: independent correctness/guideline-compliance/
  security passes dispatched in parallel via the `agent` tool, then a
  second, skeptical pass filters findings by confidence before anything
  is reported. Optional `--comment` (posts a summary via `gh`) and
  `--fix` (applies surviving findings via `edit_file`/`apply_patch`)
- **`/spec`** — native Specification-Driven Development workflow
  (`specify → plan → tasks → implement → analyze`), writing to
  `specs/<NNN>-<slug>/`. Studied from the author's own external
  [rustyspec](https://github.com/jyjeanne/rustyspec) and
  [solidspec](https://github.com/jyjeanne/solidspec) projects and modeled
  on solidspec's `spec-driven` schema — documented there as the
  polyvalent default among its 7 workflow schemas (`minimal`,
  `spec-driven`, `security-first`, `tdd-driven`, `intent-driven`,
  `apex-driven`, `intent-apex`). Unlike those tools, which are separate
  CLIs and must hand off `implement` to an external agent's CLI, Crustly's
  `implement` phase runs natively in-session via its own
  `task_manager`/`write_file`/`edit_file`/`bash` tools, checking off
  `tasks.md` as it builds. Includes a constitution gate (simplicity /
  anti-abstraction / integration-first) during `plan`
- Content of both skills is original — written fresh for Crustly's own
  tool names and architecture, not ported from any external source

### v0.5.3 — A Harness for Local Models
Fourteen changes to make long agent tasks fit, survive and stay correct
on a local model's small context window, drawn from the
[agentic harness engineering](https://www.decodingai.com/p/agentic-harness-engineering)
article and a comparison with Mistral's Vibe. Shipped in three commits, by
priority:

- **P0 — fit the window** (`bde8509`): context budget shown in the TUI
  header, Model Info and `crustly run`, corrected from the provider's own
  token counts; a `[tools]` profile that sends the 7 core tools below
  32,768 tokens (fixed cost per request from 7,607 to 2,769 tokens on an
  8,192 window); compaction wired in, eliding old tool output before
  summarizing, with compact-and-retry on overflow; AutoPlan approval gaps
  closed (`execute_code`, `powershell`, capability-based checks, aliases
  resolved before the check, cached reads checked against policy)
- **P1 — fast and correct** (`ebe2596`): the agent loop split into
  `AgentRun`, a round executor and middleware; `Esc` cancellation and
  `[agent]` round/time/token limits that end with a partial answer;
  verification before the final answer after file edits; tool-call
  summaries stored with each answer, project notes in the system prompt,
  `.crustly/progress.md`; schema checks on tool arguments; llama.cpp KV
  prefix reuse and batched prefill, which also fixed two crashes (every
  request after the first, and prompts over 2,048 tokens)
- **P2 — multi-agent** (`9ea38cf`): a sub-agent manager whose sub-agents
  report back to the parent, run in the background on request, share the
  main approval prompt, and run one at a time by default; built-in
  `explorer`, `implementer`, `reviewer` and `general` profiles; `[router]`
  model tiers switched on; a `[fallback]` provider for the rest of a
  request when the main one fails or overflows

**Still open:** the llama.cpp changes compile in CI but have not run
against a real `.gguf` model, and the gains are not measured yet (see the
local-model benchmark item under v0.7).

### v0.5.3 — A Faster, Friendlier Terminal UI
- Pasting at full speed on Windows: input read on its own thread with no
  per-event delay, and keys that arrive together read as one paste, so a
  pasted line break no longer sends the message half-written
- One long-lived clipboard handle; copy and paste confirmations in the
  status bar; `Ctrl+Z`/`Ctrl+Shift+Z` undo and redo in the input (closes
  Phase 2 of [`docs/plans/tui-ergonomics.md`](./docs/plans/tui-ergonomics.md))
- Rendered messages cached, and scrolling counted in wrapped rows so the
  end of a long reply stays on screen
- An animated Ferris on the welcome screen and while the model thinks,
  with the request's elapsed time
- `Ctrl+C` cancels or clears first and quits on a second press; the input
  box grows with its text; the help screen scrolls

### v0.6.0 — A New Terminal Interface, Ask & Code, Verified Changes, Git Undo & Long-Term Memory
- Terminal interface redesigned: approval queue, tool rows, drawer, `/` and `@` menus, message queue, settings,
  Models screen with background downloads ([`docs/tui-redesign.md`](./docs/tui-redesign.md))
- Ask and Code modes (ADR 0014), Architect / Editor (ADR 0010)
- The project's checks run after each change, and give the verdict (ADR 0011)
- Git checkpoints, undo and commits; destructive git commands always ask (ADR 0012)
- Images and `/visual-debug` (ADR 0013)
- Project guide (`/init`) and repo map (`/map`) (ADR 0009)
- Long-term memory across sessions and repositories: keyword and optional semantic recall, path-scoped and
  code-anchored memories, optional extraction from conversations (ADR 0006, [`docs/improve-memory.md`](./docs/improve-memory.md))
- Named OpenAI-compatible endpoints with strict requests, a doctor and runtime metrics (ADR 0007,
  [`docs/guides/STRATA_GUIDE.md`](./docs/guides/STRATA_GUIDE.md))
- One lookup order for API keys: environment variable, OS keyring, config file (ADR 0008)
- Requests that leave no room for an answer free context, fall back or stop before being sent
- Local models stream as they write; long replies are no longer cut at a fixed deadline
- Claimed edits are checked against the tools that ran

### v0.6.1 — Your Configuration File Is Read, Portable Linux Binaries & Ollama on Windows
- `crustly.toml` in the user configuration directory is read when there is no `config.toml`, and unknown
  settings are reported ([#154](https://github.com/jyjeanne/crustly/issues/154))
- `crustly config` lists the files read and every configured provider
- Linux binaries for glibc 2.28 without OpenSSL, the native Ollama provider in the Windows binary, and
  rustls for every HTTPS connection
- Releases are published only once the three archives are built and tested, with checksums and build provenance
  ([`docs/development/RELEASING.md`](./docs/development/RELEASING.md))
- No more macOS binaries, nor macOS in CI: Crustly is compiled from source there

---

## Upcoming Milestones

### v0.6.x — Stability & Developer Experience
**Target:** Q4 2026

**Competitive positioning (from `docs/plans/differentiation-strategy.md`)** — the study
concluded Crustly should compete on depth (resource efficiency, permission-model rigor,
auditability) rather than chasing OpenCode's breadth (75+ providers, plugin ecosystem,
multi-frontend client/server). The two cheapest, highest-confidence items from its roadmap
are done; the rest are tracked here as they get picked up:

- [x] **Security model documentation** — `docs/guides/SECURITY_MODEL.md` documents the
  `PermissionPolicy` engine (`Allow`/`Trusted`/`Deny`, composable `AndPolicy`/`OrPolicy`, path
  boundary enforcement with symlink/Windows-verbatim-prefix handling, bash allowlist hardened
  against shell-operator-chaining bypass), every claim tied to file/line and verified against
  the test suite (`cargo test --lib llm::tools::sandbox`, 22/22 passing). Compares directly to
  OpenCode's documented "no sandbox, no rule engine, no hooks" permission model
- [x] **Resource-footprint benchmark tooling** — `scripts/benchmark-vs-opencode.sh` measures
  cold-start time, peak RSS, and binary size reproducibly against OpenCode on the same machine
  (`benchmarks/README.md` for methodology and ground rules: real numbers only, publish
  unfavorable results too)
- [ ] **Publish first real crustly-vs-opencode benchmark report** — run the script above on a
  machine with both tools installed and commit the resulting report under `benchmarks/results/`
  (not yet done from this environment — OpenCode isn't installed here, so no comparative numbers
  have been fabricated)
- [ ] **Plan Mode audit export** — `crustly plan export --session <id>`, turning the existing
  persisted `PlanDocument`/`plan_tasks` model (ADR 0004) into a reviewable audit report; see
  `docs/plans/differentiation-strategy.md` §3.4
- [ ] **"Zero-daemon" positioning in user-facing docs** — README/onboarding language stating
  plainly that Crustly never starts a background server or opens a local port, unlike
  OpenCode's Hono HTTP/SSE server (see `docs/plans/differentiation-strategy.md` §3.2)
- [ ] **Integration test suite** — full chat/tool/approval flows with a mock provider (no live API calls required)
- [x] **CI/CD pipeline** — GitHub Actions (`.github/workflows/ci.yml`): `cargo test` (Linux/Windows on stable Rust),
  `cargo clippy -D warnings`, `cargo fmt --check`, and release `cargo build` on every PR; `cargo tarpaulin` coverage runs on demand (`coverage.yml`).
  `cargo audit` is not yet wired in
- [x] **Fixed the CI feature matrix** — `--all-features` was unconditionally enabling the six GPU backend features
  added for llama.cpp (`llama-cpp-cuda`/`-metal`/`-vulkan`/`-rocm`/`-opencl`/`-mkl`), each needing a GPU SDK the
  GitHub-hosted runners don't have (`cmake` failed with "CUDA Toolkit not found"), breaking Clippy/Build/Coverage
  and one Test matrix leg. Replaced with an explicit `CI_FEATURES` list covering only what a plain C/C++ toolchain
  builds. `.github/workflows/release.yml` now uses the same kind of explicit list (`UNIX_FEATURES`), and builds
  aarch64 Linux natively on `ubuntu-24.04-arm` instead of cross-compiling. The CI target cache is keyed on the
  runner image, so a stale llama.cpp CMake tree from an older image can no longer break a build
- [ ] **More in the settings screen** — provider, API keys (masked), tool toggles, approval timeout. `/settings` (v0.6.0) has the interface, mode at start, tool profile and memory
- [ ] **Session search & export** — fuzzy search sessions by content; export to Markdown or JSON
- [ ] **Git state in the header** — dirty/clean state and count of uncommitted changes, next to the branch (shown since v0.6.0)
- [ ] **Approval memory** — "always allow this tool for this session" option; configurable per-tool whitelist

### v0.7 — Performance & Robustness
**Target:** Q1 2027

- [ ] **Benchmark suite** — `cargo bench` targets for DB operations, syntax highlighting, and TUI rendering
- [ ] **Local-model harness benchmark** — time prefill with llama.cpp KV prefix reuse, and run the same few
  tasks on a local model at 8,192 tokens with the old and new harness, to see which of the changes pay off
- [ ] **Run the llama.cpp provider against a real model** — a multi-round tool-calling task on a `.gguf`
  model, covering KV prefix reuse, batched prefill and grammar-constrained tool calls
- [ ] **Message pagination** — virtual list rendering so large sessions (1000+ messages) don't degrade TUI performance
- [ ] **Lazy syntax highlighting** — cache rendered blocks; skip re-highlighting unchanged content
- [ ] **Crash recovery** — write a recovery manifest on panic; offer to restore the interrupted session on next launch
- [ ] **Structured error dialog** — TUI overlay showing full error with copy-to-clipboard; all errors written to `.crustly/logs/`
- [ ] **Rate-limit countdown** — show remaining backoff time in the status bar when a provider returns 429

### v0.8 — LSP & Code Intelligence
**Target:** Q2 2027

- [ ] **LSP client** — wire up `tower-lsp` for symbol definitions, references, and diagnostics
- [ ] **Diagnostics injection** — include active compiler errors in the agent context automatically
- [ ] **Jump-to-definition** — open file at symbol location from TUI (launches `$EDITOR`)
- [ ] **Hover information** — surface type signatures and docs in a side panel
- [ ] **Multi-language support** — Rust, TypeScript, Python, Go language servers

### v0.9 — Plugin System
**Target:** Q3 2027

- [ ] **Plugin API design** — stable ABI for custom tools and providers
- [ ] **WASM runtime** — sandboxed plugin execution via `wasmtime`
- [ ] **Plugin discovery** — scan `.crustly/plugins/` and `~/.config/crustly/plugins/`
- [ ] **Plugin SDK** — separate `crustly-plugin-sdk` crate with examples
- [ ] **Example plugins** — `git-tool`, `docker-tool`, `jira-tool`

### v1.0 — Production Release
**Target:** Q4 2027

- [ ] All v0.6.x–v0.9 milestones complete and stable
- [ ] External security audit (API key handling, tool sandbox, path traversal)
- [ ] Cross-platform validation (Linux Ubuntu/Arch, macOS Intel/Apple Silicon, Windows 11)
- [ ] Package manager distribution (Homebrew, AUR, Scoop, Chocolatey)
- [ ] Full user documentation (mdBook with tutorials and API reference)
- [ ] Semantic versioning with automated releases via `cargo-release`

---

## Backlog (Post-1.0)

| Item | Notes |
|------|-------|
| RAG / vector store | Semantic search over the codebase. The old codebase index was removed (it was never wired up); code structure is planned to come from an okf-rs bundle (`docs/improve-memory.md` §23). Raw embedding generation is already available via the native Ollama provider (`crustly ollama embed`) — no retrieval layer wired up yet |
| Multi-pane TUI | Chat + file preview split; tabs for multiple conversations |
| Web interface | Optional `crustly serve` command exposing a browser UI |
| Multi-user / team | Shared sessions, role-based approval, audit log export |
| Telemetry (opt-in) | Anonymous usage stats; cost analytics charts in TUI |
| Azure OpenAI provider | Azure-specific auth and endpoint routing |
| `crustly run` pipelines | Chain multiple prompts with conditional logic in a YAML file |
| Catalog-based, benchmark-ranked GGUF recommend | Rank models *not yet downloaded* against a benchmark dataset (llamastash's `recommend`, minus the VRAM-fit-only subset already covered by v0.5.3's hardware-aware local selection). Needs an external, CI-refreshed benchmark pipeline — deferred until a concrete need shows up; see `docs/plans/gguf-management.md` Phase M10 |
| Runtime-verify Windows AMD/Intel GPU detection (DXGI) on real hardware | `hardware_detect::detect_windows_dxgi` (v0.5.3 M11) is implemented against the real Win32 DXGI API and cross-compile verified (`cargo check`/`build --target x86_64-pc-windows-gnu`, produces a real linked Windows binary), but has never run against actual Windows hardware/drivers — this project's development environment has no Windows machine. If it misbehaves on a real machine (wrong adapter picked, vendor ID mismatch, description string garbled), that's the first thing to check; the two pure logic pieces are unit-tested but the live `CreateDXGIFactory1`/`EnumAdapters1`/`GetDesc1` call chain itself isn't |

---

## Guiding Principles

1. **Terminal-first** — never require a browser or GUI; every feature must work over SSH.
2. **Privacy by default** — local LLM support is a first-class citizen, not an afterthought.
3. **Explicit approval** — dangerous operations always pause for user confirmation; no silent side effects.
4. **Measurable before optimised** — add benchmarks before claiming performance improvements.
5. **Security before features** — path traversal, injection, and API key hygiene are non-negotiable pre-conditions for 1.0.
6. **Depth over breadth** — compete on resource efficiency, permission-model rigor, and
   auditability rather than chasing provider count, plugin ecosystems, or multi-frontend
   surface area; see `docs/plans/differentiation-strategy.md` for the reasoning and the
   explicit list of what this project deliberately does not chase.
