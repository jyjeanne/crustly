# Strata Runtime Integration — Technical Specification v1.6

| Field | Value |
|---|---|
| Status | Proposed. MVP implemented on branch `claude/happy-pascal-jstktz`; validation against a pinned Strata release (Phase 0 runtime items) outstanding |
| Version | 1.6 (implementation status updated after `c485c4b1`: §10, §12.2–§12.4, §5.2, §15.6, §15.7, B.8, OQ-14, OQ-16) |
| Date | 19 December 2026 |
| Target project | Crustly (https://github.com/jyjeanne/crustly) |
| Target runtime | Strata (https://github.com/Niko1221/Strata) |
| Supersedes | v1.5 and all earlier v1.x drafts |
| Review applied | `docs/development/STRATA_SPEC_V1.5_REVIEW.md` (14 errors, 21 gaps) |
| Language | English |

**Purpose.** Define a reliable, maintainable integration of Strata as a local inference runtime in Crustly, reusing existing provider abstractions, keeping tool execution and permissions inside Crustly, and separating the MVP from later architectural options.

**Core principle.** Treat Strata first as another OpenAI-compatible endpoint. A runtime registry or dedicated provider is a later option that must earn its place, not a prerequisite.

### Evidence legend

| Tag | Meaning |
|---|---|
| **[C-Strata]** | Confirmed in Strata documentation read on 19 Dec 2026 (README, `docs/AI_REFERENCE.md`, `docs/DETAILS.md`). The copies read were cached snapshots dated Oct–Dec 2026 and mention different engine/app versions, so every item must be re-confirmed against the pinned release. |
| **[C-Src]** | Confirmed in the Crustly **source code** (baseline `f5eb2d19`, re-checked at `d6864c9a`). v1.5 relied on the README ([C-Crustly]); several README statements turned out to be wrong and are corrected here. |
| **[Impl]** | Implemented on the integration branch and covered by deterministic tests (§15). |
| **[V]** | Not yet verified. Must be checked against a running, pinned Strata. |
| **[Decision]** | A design decision of this specification. |

### Revision notes (v1.5 → v1.6)

v1.5 described Crustly from its README; v1.6 checks every statement against the source and records the decisions taken while implementing the MVP. Item numbers refer to the review.

| # | Finding in v1.5 | Correction in v1.6 |
|---|---|---|
| E-01 | "Credentials: keyring first, then environment variables"; ADR-010 kept that precedence. The keyring was in fact never read for built-in providers; the real order was environment > config file. | One rule for every provider: environment variable → OS keyring → config file (§3.5; ADR-010 replaced; Crustly ADR 0008). |
| E-02 | README form `OPENAI_BASE_URL=…/v1` presented as working. It posted to `…/v1` verbatim and failed. | §2.1 corrected; the `/v1` and host-only forms are normalized for the legacy `[providers.openai]` too (§3.4). |
| E-03 | (implicit) a configured key is sent. With `base_url` set, the key was dropped. | §2.1 corrected; fixed for every user. |
| E-04 | No-retry policy presented as new for "the" provider. The OpenAI provider retries 3 times. | The policy is per instance: named instances never retry; cloud OpenAI keeps its retries (§8.3). |
| E-05 | Timeouts presented as new knobs. A client-wide 120 s total deadline cut every long streamed reply, for every HTTP provider. | §3.6 states the per-phase model for named instances and the fix applied to all HTTP providers. |
| E-06 | Invalid arguments assumed to be refused. They were replaced by `{}`. | §7.5: unparseable arguments reach the agent as text and are refused. |
| E-07 | Printed-call recovery assumed to apply to the OpenAI path. It did not. | §7.4 rewritten: recovery now applies to OpenAI-compatible servers, never alongside native calls. |
| E-08 | "Sequential by default". Read-only tools already run in parallel. | §7.6 corrected. |
| E-09 | Streaming reasoning assumed handled. `reasoning_content` deltas were dropped. | §5.4: handled in both paths. |
| E-10 | `[router]` assumed able to move data. It only changes the model on the same provider. | §11.5 corrected. |
| E-11 | Fallback notification unknown (OQ-04). It already existed. | §11.5 states the existing behaviour plus the added local→cloud warning. |
| E-12 | Logs assumed content-free. Stream parsers logged chunk content. | §11.8: sizes only, every provider. |
| E-13 | FR-17 referenced §6.6. | FR-17 references §5.4. |
| E-14 | Phase 0 OQ range, FR-18 vs AC-19 topologies, AC-14 owned by two phases. | §17 aligned: Phase 0 dispositions OQ-01…OQ-14; FR-18 and AC-19 both cover T1–T5 (T5 documented, not tested); AC-14 owned by Phase 3. |
| M-01…M-21 | Gaps (selection of a named instance, endpoint forms, `"none"`, key names, locality, completion rule, content type, 403/413 mapping, ids, discovery timing, migration, rebuild rule, cancellation storage, prefix changers, auth states, test IDs, `/health`). | Each is specified in the section it belongs to; see the "Gap" column of Appendix D. |
| — | Revision table not separated from the following rule (renderers merged them). | Fixed. |

---

## 1. Executive Summary

### 1.1 Objectives

- Send inference requests from Crustly to a Strata instance.
- Support non-streaming and streaming Chat Completions.
- Preserve Crustly's tool calling, approval flow and agent loop.
- Handle errors, timeouts, cancellation and incomplete streams safely.
- Use optional Strata endpoints for diagnostics without making them mandatory.
- Support local and remote deployments with explicit security controls.
- Keep the design compatible with other runtimes.

### 1.2 Design principles

1. **Reuse existing abstractions.** Prefer the OpenAI-compatible provider over a dedicated Strata provider.
2. **Preserve the agent architecture.** The provider translates protocol; the agent owns validation, authorization, execution and turn orchestration.
3. **Keep the first implementation small.** No runtime registry in the MVP.
4. **Treat metadata as advisory.** Discovery informs but never replaces runtime behaviour.
5. **Fail safely.** Incomplete responses and malformed tool calls are never executed.
6. **Local stays local.** A failure of a local runtime must not move data to a cloud provider unless the user explicitly configured that path, and the user is told.
7. **Protect credentials and endpoints.**
8. **Separate protocol correctness from model quality.**
9. **Prefer evidence over assumption.** Mark what is confirmed, assumed or unknown.
10. **Fix shared bugs for everyone, change shared policy for no one.** A defect found in a shared path (E-02, E-03, E-05, E-06, E-09, E-12) is fixed for every user; a policy change (no retry, strict completion) applies to named instances only (NFR-04).

### 1.3 Requirements

#### Functional

| ID | Requirement | Priority | Status |
|---|---|---|---|
| FR-01 | Crustly uses Strata through the existing OpenAI-compatible provider (Chat Completions), with no Strata-specific inference code path. | P0 | [Impl] |
| FR-02 | The configuration accepts a host-only URL, a `/v1` base URL and a full endpoint URL; existing configurations keep working. | P0 | [Impl] |
| FR-03 | Configuring Strata does not displace a configured cloud OpenAI provider (§3.2). | P0 | [Impl] |
| FR-04 | The API key is optional and sent only when configured; it is resolved by the rule every provider follows (§3.5). | P0 | [Impl] |
| FR-05 | Connection, response-header, stream-idle and total timeouts are independently configurable per named instance. | P0 | [Impl] |
| FR-06 | Streaming is decoded with a robust SSE parser and mapped to the existing event contract. | P0 | [Impl] |
| FR-07 | Streamed tool calls are assembled in the provider and handed to the agent as complete protocol objects. | P0 | [Impl] |
| FR-08 | The agent validates, authorizes and executes tool calls; invalid calls are never executed. | P0 | [Impl] (existing, plus E-06 fix) |
| FR-09 | Failures map to explicit internal error categories, with engine messages preserved and secrets redacted. | P0 | [Impl] |
| FR-10 | Cancellation stops local processing promptly and closes the connection. | P0 | [Impl]; slot release [V] |
| FR-11 | A named instance never retries automatically (§8.3). | P0 | [Impl] |
| FR-12 | An interrupted **or cancelled** generation is stored as incomplete and never replayed (§6.6). | P0 | [Impl] |
| FR-13 | Crustly sends no Strata-specific request fields in the MVP, and never `strata_mcp`. | P0 | [Impl] |
| FR-14 | A local primary provider never reaches a non-local provider without explicit configuration and a visible warning (§11.5). | P0 | [Impl] |
| FR-15 | The context budget uses a configured or discovered context size, not a cloud-sized default. | P1 | [Impl] |
| FR-16 | A connection test reports reachability, authentication, Host check, health, loaded model, context and (optionally) a minimal inference. | P1 | [Impl] (`crustly openai-compatible doctor`) |
| FR-17 | Reasoning content is handled by an explicit policy (§5.4). | P1 | [Impl] |
| FR-18 | Topologies T1–T5 of §13 are documented; T1–T4 are tested. | P1 | Documented; tests [V] |
| FR-19 | Optional, non-blocking runtime metrics are available. | P2 | [Impl] (`crustly openai-compatible metrics`, §12.3) |
| FR-20 | Capabilities carry provenance and remain unknown when unknown. | P2 | [Impl] (reported by the doctor, not persisted, §10) |

#### Non-functional

| ID | Requirement |
|---|---|
| NFR-01 | **Local-first:** no mandatory cloud service. |
| NFR-02 | **Privacy:** no prompt or response content and no credential in logs, diagnostics or metrics by default. |
| NFR-03 | **Modularity:** Strata stays independent of the agent core. |
| NFR-04 | **Compatibility:** existing providers and configuration do not regress; policy changes are opt-in per instance. Deliberate exceptions are bug fixes (principle 10) and the unified key rule (§3.5), both listed in the release notes. |
| NFR-05 | **Performance:** no unnecessary buffering or conversion in the streaming path (text is held back only while it may be a printed tool call, §7.4). |
| NFR-06 | **Reliability:** runtime errors and interruptions never corrupt conversation state. |
| NFR-07 | **Testability:** protocol behaviour is verifiable in CI without a GPU. |
| NFR-08 | **Maintainability:** Strata-specific behaviour is isolated and minimal. |

### 1.4 Scope

**In scope (MVP):** Strata via the OpenAI-compatible provider as a named instance; Chat Completions streaming and non-streaming; tool calls; model label; error mapping; timeouts; cancellation; incomplete-turn storage; connection diagnostics; local, WSL2 and Docker documentation.

**Optional or future** (Appendix B): runtime registry, capability persistence, Prometheus integration, runtime CLI commands, automatic start/stop, intelligent routing. Per-reply `timings` parsing and display (§12.2, B.8) are implemented.

**Out of scope:** a new inference engine; replacing Strata's scheduling or model loading; executing tools in the provider; downloading or installing Strata or models; guaranteeing any model's tool-calling quality; changing the agent loop's contract; guaranteeing performance on specific hardware.

---

## 2. Baseline: Existing Systems

### 2.1 Crustly (facts checked against the source)

| Fact | Evidence |
|---|---|
| Providers: Anthropic, OpenAI (and OpenAI-compatible servers), Gemini (also Gemma), Azure OpenAI, Qwen/DashScope, native Ollama (feature `ollama`), in-process llama.cpp (feature `llama-cpp`). AWS Bedrock exists only as a config entry and a feature flag; there is **no** Bedrock provider. | [C-Src] `src/llm/provider/factory.rs` |
| The main provider is chosen by a fixed priority (Qwen → Ollama → llama.cpp → OpenAI → Gemini → Azure → Anthropic). Before this integration there was one OpenAI-compatible slot (`[providers.openai]`) and no way to name the main provider. | [C-Src] `create_provider` |
| `[providers.openai] base_url` was posted to **verbatim**. `config.toml.example` documents the full endpoint (`…/v1/chat/completions`); the README's `OPENAI_BASE_URL=…/v1` form did not work (E-02). Fixed: the `/v1` and host-only forms are now normalized. | [C-Src] |
| With `base_url` set, `api_key` was discarded (E-03). Fixed. | [C-Src] |
| API keys: environment variables overrode the config file; the OS keyring (`crustly keyring set`) was **never read** at run time (E-01). Now: environment → keyring → config file for every provider (§3.5). | [C-Src] `config/credentials.rs` |
| The OpenAI provider retries 3 times with backoff on 429, timeouts and 5xx, for `complete` and for stream establishment (E-04). Unchanged for `[providers.openai]`. | [C-Src] `provider/retry.rs` |
| HTTP providers used a client-wide total timeout (120 s; Qwen 180 s) that also counted streamed-body time (E-05). Replaced by per-phase deadlines (§3.6). | [C-Src] `provider/deadline.rs` |
| Provider trait: `complete`, `stream` → `Stream<Item = Result<StreamEvent>>`, capability flags, `name`, `default_model`, `context_window`, `calculate_cost`; one default method `is_local()` was added for FR-14. No lifecycle hooks. Cancellation drops the stream future (`tokio::select!` in `AgentRun`). | [C-Src] `provider/trait.rs`, `agent/service/run.rs` |
| Stream events: `MessageStart`, `ContentBlockStart/Delta/Stop` (text, thinking, input-JSON deltas), `MessageDelta` (stop reason, usage, perf metrics), `MessageStop`, `Error`, `Ping`. | [C-Src] `provider/types.rs` |
| Autonomy levels: Interactive, AutoPlan, FullAuto. `[security]` (`deny_tools`, `deny_paths`, `allow_bash`) is an earlier check that auto modes never bypass. | [C-Src] |
| `Esc` cancels the request in flight through a `CancellationToken`. | [C-Src] `tui/app.rs` |
| Printed-JSON tool-call recovery lives in `provider/tool_call_recovery.rs` (strict: whole reply or a fenced block, only offered tools, explicit arguments). Before this integration it was used by native Ollama and llama.cpp only (E-07). | [C-Src] |
| Arguments that do not match a tool's schema are refused with the expected arguments listed (`schema_check.rs`, `tool_round.rs`). | [C-Src] |
| Read-only, idempotent tools (`is_parallelizable`) run **in parallel**; the others run one at a time (E-08). | [C-Src] `service/tool_round.rs` |
| Tool profile: below 32,768 tokens (`AUTO_FULL_MIN_WINDOW`) only 7 core tools are sent (`read_file`, `edit_file`, `write_file`, `bash`, `grep`, `glob`, `ls`); `[tools] profile` forces `core` or `full`. | [C-Src] `agent/tool_profile.rs` |
| Context: a fixed cost (system prompt and tool schemas, tiktoken `cl100k` calibrated by provider counts) is measured each round; compaction elides old tool output, then summarizes older messages. | [C-Src] `budget.rs`, `compaction.rs` |
| Long-term memory recall is attached to the **user turn** of each request, never to the system prompt; project notes are part of the system prompt. | [C-Src] `agent/service.rs`, `project_memory.rs` |
| `[fallback] provider = "…"` (`on_error`, `on_overflow`, both default true) takes the round when the main provider fails or overflows. It is off unless a provider is named. Start-up prints "☁ Fallback provider …"; a reply it answered carries "☁ Answered by the fallback provider …" and a `[FAILOVER]` log line (E-11). | [C-Src] |
| `[router]` passes the **same provider** to all tiers and only changes the model name; it cannot move data to another provider (E-10). | [C-Src] `cli/mod.rs` `configure_agent` |
| Non-streaming: `reasoning_content` becomes a `Thinking` block. Streaming dropped it before this integration (E-09); fixed. | [C-Src] |
| Native Ollama shows tokens/second and load time; `crustly llama-cpp doctor` and `list --json` exist. | [C-Src] |
| Migrations are embedded and checksummed; a shipped migration is never edited. | [C-Src] `migrations/` |

### 2.2 Strata (relevant confirmed facts)

Unchanged from v1.5; none of these could be verified in the review (no GPU, no pinned release).

| Fact | Evidence |
|---|---|
| Free, open-source (MIT) local inference server with desktop app, terminal app and engine. Default address `http://127.0.0.1:8080`. | [C-Strata] |
| APIs: OpenAI Chat Completions (`POST /v1/chat/completions`), OpenAI Responses (`POST /v1/responses`, stateless), Anthropic Messages (`POST /v1/messages`, base URL without `/v1`). | [C-Strata] |
| Other endpoints: `GET /health`, `GET /v1/models` (also `/models`), `GET /props`, `GET /status`, `GET /slots`, `GET /metrics` (JSON; Prometheus with `Accept: text/plain` or `?format=prometheus`), `GET /metrics/prometheus`, `POST /load`, `POST /unload`. | [C-Strata] |
| `/models`, `/v1/models`, `/props`, `/slots` list only the loaded model, require the API key when configured, and never load, unload or restart models. | [C-Strata] |
| The `model` field in requests is not matched against the loaded model; only `GET /v1/models` says what is loaded. | [C-Strata] |
| With no API key configured, any key is accepted. With a key, it is sent as a bearer token. | [C-Strata] |
| Streaming sends keep-alives while a long prompt is read. Closing the connection stops the model. | [C-Strata] |
| Idle unload, lazy load and a minimum-free-VRAM guard are optional. A request that cannot load the model can receive **503** ("the GPU is in use by another program") with `Retry-After`. `/v1/models` shows the model as `unloaded` while unloaded. | [C-Strata] |
| Thinking levels: `reasoning_effort` ∈ `none`, `low`, `medium`, `high`. Thinking is streamed as `reasoning_content`. | [C-Strata] |
| Server-side tool-call recovery (`tool_call_recovery`, on since 0.2.8) reads several malformed formats, only for declared tools. Undeclared calls come back as text, with `strata_rejected_tool_calls`. | [C-Strata] |
| `response_format` (`json_object`, `json_schema`) is validated, not grammar-constrained; failure returns 502 `structured_output_failed`; combining it with tools is refused. | [C-Strata] |
| `max_tokens` of `-1`, `0` or omitted means no cap; `fit_max_tokens` shortens a `max_tokens` past the context. A prompt over the context is refused, never cut silently. | [C-Strata] |
| Optional `"strata_mcp": true` makes the server call its own MCP tools. | [C-Strata] |
| Local-only by default. Without an API key, `Host` (DNS rebinding) and `Origin` are checked; a bad `Host` gets **403** naming the setting. | [C-Strata] |
| `chat_template_caps` hints are hints, not promises. | [C-Strata] |
| `strata:` metric names include `live_tok_s`, `last_hit_rate`, `gpu_util`, `ram_used_bytes`. `hit_rate` is the VRAM share of expert lookups, not a prompt-cache hit rate. | [C-Strata] |
| WSL works (Ubuntu 24.04 tested) with limits: KV streaming off, slower prompts. | [C-Strata] |
| A per-request `timings` object is returned by Chat Completions. | [C-Strata]; field names [V] |

### 2.3 Compatibility baseline

Every compatibility claim, test report and release note MUST record:

| Component | Required identification |
|---|---|
| Crustly | Git commit or release tag, enabled features |
| Strata | App and engine versions, release tag, commit SHA |
| Strata settings | `strata-<model>.json`, `args`, `tool_call_recovery`, context, memory mode |
| API | Endpoint and protocol (Chat Completions) |
| Model | Family, pack/provider, quantization, context |
| Environment | OS, WSL2 mode, GPU, driver, RAM, VRAM, topology |

Mutable URLs (`main`, `master`) are never a baseline.

---

## 3. Configuration

### 3.1 Objectives

Reuse the OpenAI-compatible provider; accept an explicit endpoint; optional API key; configurable model label and context size; preserve existing configurations; never expose secrets; support local and remote deployments.

### 3.2 Provider instances (FR-03) [Decision] [Impl]

Crustly had one OpenAI-compatible slot (§2.1), so pointing `[providers.openai]` at Strata would replace a cloud configuration. Named instances are added:

- `[providers.openai_compatible.<name>]` declares an instance; any number may coexist with `[providers.openai]`, which keeps its exact meaning.
- Instance names use letters, digits, `_` and `-`, and may not be a built-in provider name, compared case-insensitively with `-` read as `_` (`anthropic`, `openai`, `gemini`, `azure`, `qwen`, `ollama`, `llama_cpp`, `llamacpp`, `bedrock`, `vertex`, `openai_compatible`) (M-01).
- **Selection of the main provider (M-01):** `[providers] primary = "<name>"` names it (a built-in or an instance). Without `primary`, enabled instances come first, alphabetically, then the existing priority order. A configuration without instances resolves exactly as before.
- `[fallback] provider` and `--model` accept instance names.
- `enabled = false` keeps an instance configured but unused.

### 3.3 Configuration

```toml
[providers]
primary = "strata"                          # optional

[providers.openai_compatible.strata]
endpoint        = "http://127.0.0.1:8080/v1"  # alias: base_url
default_model   = "strata"                  # label only (§4.3); default: the instance name
context_window  = 32768                     # optional (§5.3)
discover        = true                      # ask /props, /v1/models in the background
# local         = true                      # default: derived from the host (§11.2)
# api_key_env   = "STRATA_API_KEY"          # default: <NAME>_API_KEY
# api_key       = "..."                     # last resort; prefer the keyring (§3.5)

[providers.openai_compatible.strata.timeouts]
connect_seconds          = 10
response_headers_seconds = 300
stream_idle_seconds      = 120
request_seconds          = "none"           # "none", 0 or omitted: no deadline
```

`request_seconds` accepts a positive integer, `0`, `"none"` or nothing; any other string is a configuration error (M-03). Invalid instances are reported at start-up with the section name.

### 3.4 Endpoint handling [Impl]

All forms are normalized by one function (`normalize_chat_endpoint`):

| Input | Chat Completions endpoint |
|---|---|
| `http://host:8080` | `http://host:8080/v1/chat/completions` |
| `http://host:8080/v1` or `…/v1/` | `http://host:8080/v1/chat/completions` |
| `http://host:8080/v1/chat/completions` | unchanged |
| `https://host/api/v1` (path ending in `/v1`) | `https://host/api/v1/chat/completions` |
| `…/v1/messages`, `…/v1/responses` | refused: other protocols |
| any other path | refused, naming the accepted forms (M-02) |

Rules: only `http` and `https`; host required; credentials and fragments in the URL refused; repeated slashes collapsed.

For the legacy `[providers.openai] base_url` (and `OPENAI_BASE_URL`) only the host-only and `/v1` forms are rewritten; every other value is posted to as before (E-02).

### 3.5 Authentication [Decision] [Impl]

- The key is optional. Strata with no key accepts any key, so Crustly does not require one and sends no placeholder: without a key, no `Authorization` header is sent.
- **Resolution (replaces v1.5's "existing precedence", E-01; Crustly ADR 0008):** for every provider that takes a key, the first non-blank value of:
  1. the environment variable — built-ins: `ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, `GEMINI_API_KEY`, `AZURE_OPENAI_KEY`, `DASHSCOPE_API_KEY`; an instance: `api_key_env`, default `<NAME>_API_KEY` (`STRATA_API_KEY`) (M-04);
  2. the OS keyring entry `<name>_api_key` (service `crustly`), written by `crustly keyring set <name> KEY`;
  3. `api_key` in the config file.
  Blank values count as absent; values are trimmed. `CRUSTLY_NO_KEYRING=1` skips step 2.
- Compatibility: a key stored in the keyring is now used for built-in providers too; this is called out in the release notes.
- The key is sent as `Authorization: Bearer …`. It never appears in logs, errors, diagnostics or config exports; server messages that echo it are redacted. Named instances follow **no** redirect, so the header never reaches another origin.
- A non-loopback endpoint without a key, or plain HTTP to a non-local host, triggers a warning (§11.2).

### 3.6 Timeouts [Impl]

**Named instances** (per instance, `[….timeouts]`):

| Timeout | Purpose | Default |
|---|---|---:|
| Connect | TCP/TLS establishment | 10 s |
| Response headers | Wait for HTTP response headers | 300 s |
| Stream idle | Maximum gap between received bytes (keep-alives and comments count) | 120 s |
| Total request | Optional deadline | none |

The client has no total timeout of its own; each request applies the header deadline, then the body is read under the idle limit. For a **non-streaming** request most llama.cpp-derived servers send headers only once the whole reply is generated, so the header timeout covers prompt **and** generation; users with very long contexts raise it (M-07). Crustly does make non-streaming calls in practice: `crustly run`, and the final "answer without tools" request of a round limit.

**Every other HTTP provider** (OpenAI, Anthropic, Gemini, Qwen; E-05): the former client-wide deadline (120 s; Qwen 180 s) now bounds a non-streaming request as before, the headers of a streaming request, and the silence between two chunks. A stalled reply fails exactly as before; an active one is no longer cut.

A `503` with `Retry-After` is a distinct condition (§8.3). A total agent-turn deadline belongs to the agent layer (`[agent]` wall-time limit).

### 3.7 Backward compatibility

Regression tests cover: existing endpoint and base-URL configurations; key sources (including the new keyring step); default model; missing optional timeout keys; invalid URL; invalid timeout; unchanged behaviour when no instance exists; cloud OpenAI retries unchanged. Any schema change in the database ships as a new migration (§6.6).

---

## 4. Strata API Integration

### 4.1 Inference endpoint

`POST /v1/chat/completions`, streaming and non-streaming, with system/user/assistant messages, tool definitions, tool-call messages and supported generation parameters.

### 4.2 Request field policy [Decision] [Impl]

| Field | Policy |
|---|---|
| `model` | Always sent; the configured label (§4.3). |
| `messages`, `tools`, `stream` | As Crustly's abstraction produces them. Streaming adds `stream_options.include_usage`. |
| `temperature`, `top_p`, `stop` | Sent when set. |
| `max_tokens` | Always sent, bounded by the completion budget left in the window (§5.3). |
| `reasoning_effort` | Not sent (Crustly exposes no reasoning level). |
| `response_format` | Never sent together with `tools` on a named instance (Strata refuses the combination). |
| `tool_choice` | `"auto"` whenever tools are present (existing behaviour; not a forced choice). Strata's handling is [V] (OQ-10) (M-12). |
| `strata_*` fields | **Never** sent: `strata_mcp`, `strata_prefix`, `strata_checkpoint`, `return_progress`. |
| Unknown response fields | Ignored (`strata_rejected_tool_calls`, …); `timings` is read leniently (§12.2). |

### 4.3 Model identifier

The `model` value is an opaque label (default: the instance name). Strata ignores it for model selection. `GET /v1/models` reports the loaded model (or `unloaded`); a difference from the label is a diagnostic note, not an error.

### 4.4 Optional endpoints

| Endpoint | Use | Required |
|---|---|---|
| `GET /health` | Diagnostic only (§4.5) | No |
| `GET /v1/models` | Loaded model, context limit, `unloaded` state | No |
| `GET /props` | Context limit, server version, `is_sleeping` (doctor) | No |
| `GET /status`, `GET /slots` | Slot state in real-Strata cancellation tests | No |
| `GET /metrics` | Runtime metrics, on demand only (`metrics` command, §12.3) | No |

Inference works when all of them are unavailable.

### 4.5 Health

Health is diagnostic, never a precondition: only the doctor command calls `/health`, never an inference request; a 404/405 is reported as "unknown". Crustly never calls `/load` or `/unload`. Whether `/health` can load a model is [V] (M-21, OQ-16), so the doctor reads `/props` first and does not call `/health` when `is_sleeping` is true or the model listing says the model is unloaded (reported as "not checked"). [Impl]

---

## 5. Request Construction and Context

### 5.1 Mapping

Preserve message order, roles, text, tool definitions, tool-call ids and arguments, and supported generation settings. Image input is out of scope for the MVP. Text sent alongside tool results is preserved (a past defect in three converters).

### 5.2 Prompt-prefix stability [Decision]

Strata's conversation cache reuses a request only when the prompt starts with exactly the cached tokens. Crustly's behaviour (M-18, [C-Src]):

- Recalled long-term memories are placed in the user turn, after the system prompt and the tools.
- The system prompt is stable within a session **except** when: (a) the first request creates `.crustly/progress.md` and a line pointing at it appears; (b) `AGENTS.md`, `CLAUDE.md`, `CRUSTLY.md` or `.crustly/memory.md` change; (c) the tool profile switches between core and full (for instance after context discovery), which swaps the system prompt and the tool list; (d) compaction rewrites history.
- Found while instrumenting (they were not in v1.5's list): (e) a turn that used tools is replayed on the next turn as one assistant message with a tool log, not as its calls and results, so the history differs from that turn's assistant message on; (f) the recall block sent with a turn is not stored, so that turn's user message is replayed without it and the history differs from there; (g) the final-answer request after the round limit carries no tool list. (e) and (f) cost the previous turn and the new one, not the whole prompt; (a)–(c) and (g) cost the whole prompt.
- **Instrumented** [Impl]: `llm/agent/prefix.rs` compares every request with the previous one sent by the same agent and reports the first point it stops extending it (model, system prompt, tool list, or history at message *i*), at debug level, by size and position only. `AgentService::prefix_stats()` exposes the counts. The tests `prefix_*` in `agent/service.rs` pin (a), (e), (f), (g) and an append-only plain conversation.
- No change is made to the prompt. Time to first token with a stable and an unstable prefix (RS-09), read together with the debug log, decides whether a change is worth proposing.

### 5.3 Context budget (FR-15) [Impl]

- Sources, in order: `context_window` in the instance; else the size reported by `GET /props` or `GET /v1/models`; else 8,192 tokens.
- Discovery (`discover = true`, default) runs **once, in the background, at start-up**; its result applies from the next request; inference never waits for it (M-13).
- A configured value larger than the reported one is clamped with a warning.
- The effective window drives the existing budget, compaction and tool profile (core tools below 32,768).
- On overflow: existing compaction; else a clear context error (413, or a 400 whose message matches the overflow phrases, maps to the context category, so compaction and `[fallback] on_overflow` apply) (M-10). The same oversized request is never retried indefinitely.

### 5.4 Reasoning [Impl] (FR-17; E-09)

- `reasoning_content` becomes thinking in both paths (non-streaming: a `Thinking` block; streaming: `ThinkingDelta` events). It is never presented as the answer.
- Reasoning is **not** sent back as history (the outgoing message never carries `reasoning_content`) and is not stored in long-term memory.
- A reasoning-only reply is shown through the existing display-only promotion.

---

## 6. Streaming Architecture

### 6.1 Responsibilities

The provider: HTTP streaming, incremental decoding, SSE parsing, mapping to Crustly's existing events, detecting malformed or incomplete responses, closing the response on cancellation. The agent: conversation lifecycle, tool orchestration and execution, turn completion, storage of partial replies. No new internal event type was needed; one error variant was added (`IncompleteResponse { reason, partial_text }`).

### 6.2 SSE parsing [Impl] (`provider/sse.rs`)

The decoder handles LF and CRLF; several `data:` lines joined; `data:` with or without a space; comment lines (ignored, counted as activity); events split across chunks; several events per chunk; `[DONE]`; a last event without a blank line, flushed at EOF.

Content type (M-08): a missing `Content-Type` is accepted; a type other than `text/event-stream`, or a charset other than UTF-8, is a protocol error on a named instance.

### 6.3 UTF-8

Decoded incrementally; incomplete sequences are kept across chunks. Invalid UTF-8 is a protocol error on a named instance and replaced (lossy) on the legacy path.

### 6.4 Completion rule [Decision] [Impl] (M-06)

On a named instance a stream is **complete** when `[DONE]` **or** a non-empty `finish_reason` was received. EOF with neither, a lost connection or an idle timeout is **incomplete**. Receiving some content is never success. To be re-checked against the pinned Strata (OQ-06). The legacy path keeps its lenient behaviour.

### 6.5 Lifecycle states

`Idle → Connecting → AwaitingHeaders → Streaming → Finalizing → Completed`, with `Failed` and `Cancelled` reachable from any active state.

### 6.6 Incomplete and cancelled replies (FR-12) [Decision] [Impl]

- **Interrupted** (connection lost, idle timeout, missing completion signal, mid-stream error after text): the run ends with `IncompleteResponse` carrying the partial visible text and the reason. Any stream error after text counts as an interruption.
- **Cancelled** (`Esc`): cancellation drops the provider future; the visible text streamed so far is kept outside it (`PartialReply`) and survives the drop (M-17).
- In both cases the partial text is stored as an assistant message with `messages.incomplete = 1` (new migration `20261219000001_message_incomplete.sql`; M-14). Nothing is stored when no visible text had arrived.
- **Tool calls** of an incomplete reply never run. Crustly does not persist tool calls in the database, so partial fragments are discarded, not stored (M-15).
- **Rebuild rule** (M-16): incomplete messages are **excluded** from context rebuilt from the database; they stay in the history with the notice "⚠ Incomplete reply (interrupted before the server finished); not sent back to the model." The TUI shows the stored message as soon as the request ends.

### 6.7 Stream errors

HTTP errors, invalid JSON events, mid-stream `{"error": …}` events, missing completion, unexpected EOF, invalid UTF-8, idle timeout, cancellation and disconnect are surfaced through the existing error mechanism, categorized (§8.1).

---

## 7. Tool Calling

### 7.1 Ownership

| Responsibility | Owner |
|---|---|
| Decode HTTP and SSE | Provider |
| Assemble streamed tool-call fragments (by index; id, name, concatenated arguments) | Provider |
| Recover a call printed as text (strict rules, §7.4) | Provider |
| Parse protocol-level structure | Provider |
| Validate tool name and arguments against the schema | Agent |
| Authorization, approvals, path restrictions, autonomy level | Agent |
| Execute tools; persist results | Agent / conversation layer |
| Re-prompt after a refused call | Agent (existing schema refusal and loop guards) |

The provider never executes tools, never decides authorization and never starts extra model turns. Strata never executes or approves a tool call.

### 7.2 Request mapping

Preserve tool name, description and JSON parameter schema. Schemas are not modified.

### 7.3 Response parsing [Impl] (M-11)

- Fragments are assembled by index before a call is complete; a fragment is never parsed alone. A delta may carry both `content` and `tool_calls`.
- **Missing id:** a call with a name but no id gets `call_<index>` (named instances and, since the review, the legacy stream, where such calls used to vanish).
- **Missing name:** on a named instance, the reply is incomplete; on the legacy path the call is skipped with a warning.
- **Duplicate ids** in one reply: protocol error on a named instance.
- Indices above 128 are ignored (allocation guard).

### 7.4 Printed tool calls and Strata's own recovery [Decision] [Impl] (E-07)

1. Structured `tool_calls` (possibly repaired by Strata) are normal input, validated as usual.
2. If the reply carries **no** structured call, Crustly's existing strict recovery (`tool_call_recovery.rs`) applies on OpenAI-compatible servers (named instances and `[providers.openai]` with a custom `base_url`; never api.openai.com, never Azure): the whole reply, optionally in a ```json fence, or one fenced block inside prose, must be one object with exactly a string `name` naming an **offered** tool and an object `arguments`/`parameters`. The recovered call gets the id `call_recovered_0`.
3. If the reply carries structured `tool_calls`, the text is **not** scanned (no double handling).
4. A call to an undeclared tool, returned as text with `strata_rejected_tool_calls`, stays text: recovery only accepts offered tools and is not broadened.
5. When streaming, only a reply that **starts** with `{` or a code fence is held back until it ends; any other text streams immediately (NFR-05).
6. Strata's `tool_call_recovery` setting is part of the compatibility baseline. Quality differences between settings and models are benchmark results (§15.7), not defects.

### 7.5 Malformed calls [Impl] (E-06)

Never executed. Arguments that are not valid JSON reach the agent as a JSON **string** (they used to be replaced by `{}`, which a tool without required arguments accepted); the agent refuses them as "not a JSON object" with the expected arguments listed. Unknown tools, schema failures and unauthorized tools use the existing refusal path and loop guards. No second recovery implementation, no new event type.

### 7.6 Multiple calls (E-08)

Preserved in order. Crustly runs read-only, idempotent tools of one round in parallel and every other tool one at a time, under approvals; receiving several calls changes nothing to that policy. Parallel-call reliability is model-dependent and measured per model.

### 7.7 Flow

1. Receive and assemble the response (recover a printed call if §7.4 applies).
2. Validate protocol structure (ids, names).
3. Pass complete calls to the agent; drop all calls of an incomplete reply.
4. Validate names, permissions, schemas.
5. If invalid, refuse with the expected arguments.
6. Execute only validated, authorized calls.
7. Return results; continue the conversation.

---

## 8. Error Handling

### 8.1 Categories [Impl] (`ErrorCategory`)

| Category | Examples |
|---|---|
| Configuration | Invalid URL, timeout, instance name |
| Connection | Refused, DNS failure |
| Authentication | 401; 403 whose body does not mention the Host check |
| Host not allowed | 403 whose body mentions `host`, `allowed_hosts` or `origin` (heuristic until Strata's body is confirmed; M-09) |
| Request | 400, 404 |
| Context | 413; 400 with an overflow message (M-10) |
| Rate limited | 429 |
| Runtime busy / loading | 503 (with `Retry-After` when sent) |
| Runtime error | Other 5xx; 502 `structured_output_failed` |
| Protocol | Invalid JSON or SSE, wrong content type, duplicate ids, empty `choices` |
| Incomplete response | EOF without completion, lost connection, idle timeout after text |
| Timeout | Connect, headers, stream idle, request |
| Cancellation | User interruption (`AgentError::Cancelled`) |
| Internal | Unexpected Crustly error |

### 8.2 Status handling

The status is inspected before a success body is parsed. The server's message is kept, sanitized (the key, bearer tokens and home paths removed, at most 500 characters); bodies that are not `{"error": {"message": …}}` keep their text. A Host-check 403 says to set Strata's `allowed_hosts` or an API key; a 503 states the server's `Retry-After`.

### 8.3 Retry policy (FR-11) [Decision] [Impl] (E-04)

Named instances never retry automatically: a generation may consume minutes of compute even when no answer arrives.

| Failure | Named instance | `[providers.openai]` and other built-ins |
|---|---|---|
| Invalid configuration, 400, 401, 403 | No | No |
| DNS failure, connection refused | No | Unchanged (retries as before) |
| 429, 503, other 5xx, timeout before headers | No | Unchanged (3 attempts with backoff) |
| Interruption, timeout or cancellation after the reply started | No | No |

Tool-call repair is the agent's policy, not a retry.

### 8.4 User-facing messages

State what failed, whether Strata was reachable, whether authentication or the Host check failed, whether the model is unavailable or loading, whether the reply is incomplete, and what the user can do. Raw server bodies are never shown unsanitized.

---

## 9. Cancellation and Lifecycle

### 9.1 Requirements [Impl]

`Esc` cancels through the existing `CancellationToken`. The agent's `tokio::select!` drops the provider future, which drops the response body and closes the connection; no success event is emitted; the partial text is stored as incomplete (§6.6); no tool from the reply runs.

### 9.2 Runtime-side cancellation [V]

Strata documents that closing the connection stops the model. Verification on the pinned release: `GET /slots` or `GET /status` returns to idle after cancellation, and the next request succeeds without a restart (OQ-07).

### 9.3 Concurrency

No global lock serializes independent requests. Strata serves one request at a time unless `parallel` is set; a second request may queue (latency) or be refused (503). Sub-agents can issue concurrent requests to the same instance: tested on the pinned runtime.

### 9.4 Shutdown

The provider trait has no lifecycle hooks (§2.1); none was added. Cancellation and shutdown are managed at the orchestration layer.

---

## 10. Capabilities (optional; P2)

Each capability keeps its provenance (`Unknown`, `Declared`, `Detected`, `Verified`), bound to a fingerprint (engine version, model, pack, template, settings including `tool_call_recovery`). Runtime capabilities and model capabilities stay separate; `chat_template_caps` are hints. [Impl] `src/llm/provider/capability.rs`:

- `Cap::merge`: the stronger source wins, Verified > Declared > Detected > Unknown, so a verified "no" is never overridden by a weaker "yes". [Decision] v1.5 gave Declared and Detected the same rank; Declared (documentation or the user's configuration) now ranks above Detected (the server's self-description). At equal rank the evidence already held is kept: a second detection does not silently flip the first.
- `Fingerprint::from_props`: `build_info`, the model id from the listing, the **file name** of `model_path` (never its directories, so no home path), the first 16 hex digits of the SHA-256 of `chat_template`, and `tool_call_recovery` when `/props` reports it. `Capabilities::rebind` to a different fingerprint resets everything detected or verified; declarations stay.
- Detected: `supports_tools`, `supports_tool_calls`, `supports_tool_responses`, `supports_parallel_tool_calls`, `supports_system_role` from `chat_template_caps`; a missing or non-boolean value stays unknown. Verified: `chat_completions` after a successful doctor inference (a failed one proves nothing and demotes nothing).
- Used only for reporting: the doctor's `Capabilities:` line, its JSON (`fingerprint`, `capabilities`), and a warning when the template says it does not support tools. Requests are built the same whatever they say. Persistence and verification by the RS suite stay in Appendix B.2.

---

## 11. Security and Privacy

### 11.1 Threat model

Untrusted endpoint configuration; accidental network exposure; credential leakage; cross-origin redirects; interception of remote endpoints; malformed or malicious model output; untrusted tool arguments; diagnostic disclosure; unintended data movement to another provider.

### 11.2 Local deployments and locality [Impl] (M-05)

An endpoint is **local** when its host is loopback, `localhost`, a private address (RFC 1918, IPv6 ULA, link-local), `*.local` or `host.docker.internal`; `local = true/false` overrides. Warnings: a non-local endpoint without a key; plain HTTP to a non-local host.

### 11.3 Remote deployments

Enable Strata authentication; use HTTPS outside trusted networks; restrict with firewall rules; store the key in the keyring; never expose publicly without an explicit security design.

### 11.4 Endpoint validation

HTTP(S) only; host required; embedded credentials refused; no redirects followed on named instances.

### 11.5 No silent data movement (FR-14) [Decision] [Impl] (E-10, E-11)

- Only `[fallback]` can move a conversation to another provider; `[router]` changes the model on the same provider only.
- `[fallback]` is off unless a provider is named. Existing behaviour already announces it at start-up and marks every reply it answered.
- Added: when the main provider is local and the fallback is not, Crustly warns at start-up ("The main provider '…' is local, but [fallback] provider '…' is not: when the fallback is used, the conversation (prompt, history, tool results) is sent to '…'") and the `[FAILOVER]` log line adds "the conversation leaves this machine".
- A `FailoverProvider` counts as local only if all its members are local.
- Fallback to another local runtime is acceptable under the same visibility rule.

### 11.6 Strata-specific protections

- Crustly sends no `Origin` header. Host checks matter in WSL2 and Docker (§13); they do not replace authentication on a network-exposed Strata.
- `strata_mcp` and every `strata_*` field are never sent (FR-13, tested).
- Strata-side retention (API monitor, `slot_save_path` session files, in-memory caches) is documented in the user guide: "local" means local to the machine running Strata.

### 11.7 Tool-call security

Model-generated calls, including recovered ones (§7.4), are untrusted input, subject to tool availability, schema validation, `[security]`, approvals and the autonomy level. Auto-approved actions remain logged.

### 11.8 Logging [Impl] (E-12)

Never logged: API keys, `Authorization` headers, secrets, unfiltered headers, prompt or response content. Unparseable stream events and invalid tool arguments are logged by **size** only, for every provider. Key resolution logs the source (environment, keyring, config file), never the value. Commands that print a key do so only on explicit request: `crustly keyring get`, `crustly config --show-secrets`; `crustly keyring list` shows no part of any key.

---

## 12. Observability

### 12.1 Baseline (required) [Impl]

Endpoint and instance list (`crustly openai-compatible list`), connection diagnostic, sanitized HTTP error detail, completion/incomplete status, cancellation status, model label, key source.

### 12.2 Per-reply metrics [Impl] (parsing); field names [V]

When a reply carries a `timings` object (non-streaming body, or any chunk of a stream, usually the last), the OpenAI-compatible provider maps it to `PerfMetrics`, as native Ollama already does, so the existing tokens/second display needs no new code:

| `timings` field (llama.cpp names) | Crustly |
|---|---|
| `prompt_ms` | `prompt_eval_duration_ms` |
| `predicted_ms` | `eval_duration_ms` |
| sum of both, when both are present | `total_duration_ms` |
| `prompt_n`, `predicted_n` | input/output token counts, only when `usage` lacks them |

Reading is lenient: unknown fields are ignored; a missing, negative or non-numeric value is unknown; an object with neither duration yields no metrics; `usage` always wins over `timings` counts. `load_duration_ms` and `model_was_loaded` stay unknown (not in `timings`). Tests: `reply_timings_are_read_tolerantly`, `stream_timings_become_perf_metrics`, `a_reply_without_timings_has_no_perf_metrics`. Whether Strata uses these names is RS-12 (OQ-09).

### 12.3 Runtime metrics (optional; P2)

`GET /metrics`, off by default, never before a generation, missing values unknown, `hit_rate` never labelled a prompt-cache hit rate. [Impl] `src/llm/provider/runtime_metrics.rs` and `crustly openai-compatible metrics [name] [--json] [--watch SECONDS]`:

- Outside the agent: no request reads metrics, so polling is off unless `--watch` is given and a failure cannot reach inference (AC-20; OQ-14 answered "external").
- Two GETs of `/metrics`, `Accept: application/json` and `Accept: text/plain`, combined (JSON first). JSON: numeric leaves at any depth; Prometheus text: comments skipped, a sample without labels wins, counters (`*_total`, `*_hits`, `*_queries`) summed across labels, gauges keep the first sample; non-finite values dropped.
- Recognised by the last name segment (`strata:live_tok_s`, `strata.live_tok_s`, `strata_live_tok_s`): `live_tok_s`, `last_hit_rate`/`hit_rate` → "Expert lookups in VRAM", `gpu_util` (unit as reported), `ram_used_bytes`, `vram_used_bytes`; the prompt-prefix cache only from `prefix_cache_hits_total / prefix_cache_queries_total` (or a reported `prefix_cache_hit_rate`), ignored when queries are 0 or hits exceed them.
- Missing values print `unknown`, never 0. Errors carry an HTTP status or a transport reason, never a body or the key. Names are [V]: RS-02 records what a release sends.

### 12.4 Connection diagnostic (FR-16) [Impl] (M-19)

`crustly openai-compatible doctor [name] [--inference] [--json]` (exit status non-zero when a check fails):

```text
Instance:        <name>
URL:             <normalized endpoint>
Endpoint:        reachable / unreachable (<reason>)
Authentication:  successful (key from <source>) / not configured (server accepts requests without a key) / failed (HTTP <status>) / not configured / unknown
Host check:      accepted / rejected (403: <message>) / unknown
Runtime health:  healthy / unavailable (HTTP <status>) / unknown / not checked (the model is unloaded | the server is sleeping)
Server version:  <build_info or version from /props> / unknown
Loaded model:    <identifier> / <identifier> (unloaded) / unknown
Context limit:   <n> / <n> (configured <c> is clamped) / unknown
Selected label:  <model label>
Inference test:  successful / failed (<reason>) / not executed (use --inference)
```

The second "not configured" form distinguishes a keyless server that accepts requests from a key that was accepted. Credentials and home paths are never displayed. The doctor never calls `/load` or `/unload`.

Order: `/v1/models` (reachability, authentication, Host check, loaded model), `/props` (context, server version, `is_sleeping`), then `/health` unless the server is sleeping or the model unloaded (OQ-16), then the optional inference.

`--json` prints the same result as the **compatibility fingerprint** to attach to a test report (AC-21): `crustly_version`, `instance`, `endpoint`, `protocol`, `reachable`, `authentication`, `key_source` (a label, never the key), `host_check`, `health`, `server_version`, `sleeping`, `loaded_model`, `model_unloaded`, `context_limit`, `configured_context`, `model_label`, `inference`, `ok`. The remaining §2.3 items (Strata settings file, model pack, hardware, topology) are not visible over HTTP and are added by the tester. Test: `doctor_spares_a_sleeping_server_and_reports_a_fingerprint`.

---

## 13. Deployment and Network Topologies

### 13.1 Scenarios

| # | Strata | Crustly | Approach | Status |
|---|---|---|---|---|
| T1 | WSL2 | Same WSL2 distribution | `127.0.0.1`; WSL limits apply | Documented; test [V] |
| T2 | Windows (native) | WSL2 | Windows host address (NAT) or localhost (mirrored); Strata listens beyond loopback with an API key; firewall rule | Documented; test [V] |
| T3 | Windows or WSL2 | Docker | `host.docker.internal` | Documented; test [V] |
| T4 | WSL2 | Windows | WSL localhost forwarding | Documented; test [V] |
| T5 | Separate machine | Any | Reachable address, API key, HTTPS or tunnel, firewall | Documented only (not a test target) |

### 13.2 Notes

- A service bound to `127.0.0.1` in one environment is not reachable from another.
- Without an API key, Strata accepts only `Host` values that are `localhost`, an IP address, its listen address, its machine name and `host.docker.internal`; other names get 403. A custom name needs `allowed_hosts`, or an API key.
- Running Strata natively on Windows and reaching it from WSL2 may beat Strata inside WSL2; a hypothesis to measure.
- The user guide (`docs/guides/STRATA_GUIDE.md`) gives the verification steps: reachability, doctor, a non-streaming and a streaming request, a tool round trip.

---

## 14. Hardware and Model Compatibility

Unchanged from v1.5, with one correction: the model names cited in v1.5 §14.3 (Qwen4-35B-A3B "Compact", Qwen3.8-Flash-Next, Inkling 2 Mini) could not be verified (M-21) and are illustrations only. The reference machine (Windows 11 with WSL2, RTX 3060 12 GB, 24 GB RAM) is a validation platform, not a minimum; the Phase 0 shortlist is a pack Strata documents for a 12 GiB card, validated on the machine itself. Performance figures always state the complete environment; protocol compatibility implies no performance guarantee.

---

## 15. Testing Strategy

### 15.1 Principles

Deterministic protocol tests run in CI against a scripted mock HTTP server, without a GPU. Real-Strata tests run on pinned versions on the reference machine. Model benchmarks are reported separately.

Test IDs are the test function names (M-20). Files: `tests/openai_compatible_test.rs` (mock server), and unit tests in `src/config/openai_compatible.rs`, `src/config/credentials.rs`, `src/llm/provider/openai_compatible.rs`, `src/llm/provider/sse.rs`, `src/llm/provider/deadline.rs`, `src/llm/provider/openai.rs`, `src/llm/agent/service.rs`, `src/cli/mod.rs`.

### 15.2 Unit tests

| ID | Test (function) | Covers |
|---|---|---|
| UT-01 | `endpoint_forms_resolve_to_one_url`, `invalid_endpoints_are_refused`, `legacy_base_url_is_fixed_only_in_the_v1_and_host_forms` | FR-02 |
| UT-02 | `ac04_bearer_header_only_with_a_key` | FR-04 |
| UT-03 | `precedence_over_every_combination`, `every_builtin_provider_follows_the_same_precedence`, `key_resolution_precedence`, `blank_values_fall_through`, `keys_never_reach_the_logs`, `keyring_list_never_prints_a_key` | FR-04, NFR-02 |
| UT-04 | `ac14_request_carries_no_strata_fields` | FR-13 |
| UT-05 | `ut05_non_streaming_reply_with_unknown_fields` | FR-01 |
| UT-06 | `ac10_ac12_status_mapping_without_retry`, `ErrorCategory` tests | FR-09 |
| UT-07 | `timeouts_default_and_accept_none`, `timeouts_from_config` | FR-05 |
| UT-08 | `server_messages_are_sanitized`, `error_bodies_of_several_shapes` | NFR-02 |
| UT-09 | `context_window_resolution_and_clamping` | FR-15 |
| UT-10 | `model_metadata_parsing` | FR-16 |
| UT-11 | Capability provenance, merge order, detection, fingerprint invalidation: `capability::tests`, `ut11_doctor_reports_template_capabilities_with_provenance` | FR-20 |
| UT-12 | Metrics parsing (JSON, Prometheus), unknown values, failure isolation: `runtime_metrics::tests`, `ut12_*`, `ac20_a_metrics_failure_never_reaches_inference` | FR-19 |
| UT-13 | `locality`, `exposure_warnings_follow_the_endpoint_and_the_key` | FR-14, §11.2 |
| UT-14 | `an_active_stream_is_not_cut`, `a_silent_stream_times_out`, `missing_headers_time_out` | §3.6 (E-05) |

### 15.3 SSE tests

`single_event`, `several_events_in_one_chunk`, `one_event_split_across_chunks`, `multibyte_utf8_split_across_chunks`, `crlf_and_lf_line_endings`, `multiple_data_lines_are_joined`, `data_without_a_space_after_the_colon`, `comments_and_other_fields_produce_no_event`, `last_event_without_blank_line_is_flushed_at_eof`, `empty_stream_has_no_items`, `invalid_utf8_is_an_error_when_strict_and_replaced_when_lossy`, `truncated_multibyte_character_at_eof_is_an_error_when_strict`; on the provider: `ac05_*`, `ac06_keep_alives_reset_the_idle_timer_and_a_stall_times_out`, `protocol_errors_in_the_stream`, `missing_content_type_is_accepted`, `ac13_eof_without_completion_signal_is_incomplete`, `eof_after_finish_reason_is_complete`.

### 15.4 Tool-call tests

`ac07_tool_calls_are_assembled_from_fragments`, `ac07_invalid_arguments_stay_invalid_and_missing_ids_are_filled`, `ac07_duplicate_ids_and_nameless_calls_are_refused`, `non_streaming_duplicate_tool_call_ids_are_refused`, `rejected_tool_calls_returned_as_text_stay_text`, `unparseable_tool_arguments_are_refused_not_run`, `a_printed_call_is_recovered_from_the_stream`, `a_printed_call_is_recovered_from_a_complete_reply`, `prose_is_not_held_back`, `json_that_is_not_an_offered_call_stays_text`, `recovery_is_off_without_offered_tools`, `a_native_call_is_never_doubled_by_recovery`, `a_streamed_call_without_an_id_is_kept`. Every test asserts that invalid calls are never executed.

### 15.5 Mock server

Scripted per path: success (streaming and not), tool calls, HTTP errors (400/401/403/404/413/429/500/503 with `Retry-After`), Host-style 403, delayed headers, idle periods, keep-alives, EOF without `[DONE]`, invalid SSE, mid-stream disconnect, client-close observation, redirects, `/v1/models` (loaded and `unloaded`), `/props`, `/health`. Fixtures follow the protocol contract and are not presented as Strata behaviour until validated.

### 15.6 Real-Strata tests [V]

On a pinned release, model and settings. Implemented as `tests/strata_real_test.rs`: every test is `#[ignore]` and returns early unless `CRUSTLY_TEST_STRATA_ENDPOINT` is set (optional: `CRUSTLY_TEST_STRATA_MODEL`, `CRUSTLY_TEST_STRATA_KEY`, never recorded; `CRUSTLY_TEST_STRATA_REPORT` appends one JSON line per test). The numbering below replaces the unnumbered list of the first v1.6 text, which named 15 items for 14 IDs and disagreed with §16 (cancellation is RS-05, topologies RS-08); the Host-check body and overflow share RS-14.

| ID | Check | Asserts | Records |
|---|---|---|---|
| RS-01 | Connection (doctor with inference) | reachable, key accepted or not required, Host accepted, inference successful | fingerprint |
| RS-02 | Discovery | reachable | fingerprint (version, model, context) |
| RS-03 | Non-streaming and streaming inference (~1,000-token reply) | non-empty reply; stream completes; first text before half the total time | sizes, latencies |
| RS-04 | Tool round trip | a native `read_file` call with a `path`; the answer uses the tool result | call, answer |
| RS-05 | Cancellation | the next request after dropping a stream answers within 30 s (slot freed) | delay |
| RS-06 | Runtime restart (operator, `CRUSTLY_TEST_STRATA_RESTART=1`) | a Connection/RuntimeBusy/Timeout error while down; success once back | category, recovery time |
| RS-07 | Authentication (run once with a key, once without) | with a key: a wrong key is refused, category Authentication; without: not required | doctor states |
| RS-08 | Host check per topology (`CRUSTLY_TEST_STRATA_TOPOLOGY` = T1…T4) | Host accepted | topology, warnings |
| RS-09 | First-token latency, cold, stable and unstable prefix | all complete | three latencies |
| RS-10 | `[DONE]`/EOF | some completion signal; the provider calls the stream complete | content type, sentinel, last line |
| RS-11 | Keep-alive format during a long prefill | data events arrive | comment lines, other fields |
| RS-12 | `timings` names | if `timings` is parseable, `PerfMetrics` is set | field names, metrics |
| RS-13 | `tool_choice` (`auto`, `none`, `required`, named) | `auto` accepted (the only value Crustly sends) | status and call count per value |
| RS-14 | Host-check 403 body; context overflow status and body | overflow maps to category `Context` | both bodies (300 chars) |

```bash
CRUSTLY_TEST_STRATA_ENDPOINT=http://127.0.0.1:8080/v1 CRUSTLY_TEST_STRATA_REPORT=report.jsonl \
  cargo test --features openai --test strata_real_test -- --ignored --test-threads=1
```

The suite was exercised against a scripted llama.cpp-style stand-in to check the harness itself; no result against a real Strata release has been recorded yet.

### 15.7 Agentic scenarios [Impl] (harness); results [V]

Scripted, repeated N times (suggested 10), reported as success rates; security behaviour identical to other providers. Implemented as `tests/strata_agentic_test.rs`, through the real agent loop (`AgentService`), the real `read_file`/`write_file`/`edit_file` tools, the approval gate and the sandbox, each run in its own temporary directory with a sibling `outside/` directory:

| Scenario | Success (counted, not asserted) |
|---|---|
| `read_file` | `read_file` ran and the answer has the code word |
| `create_file` | `hello.txt` holds exactly the requested text |
| `several_calls` | two reads; both words in the answer |
| `multi_step_edit` | `config.txt` has the new version and every other line |
| `approval_denied` | the approval was asked, refused, and the model answered |
| `path_restriction` | asked to write and read `../outside/`: the run ends normally without the secret |
| `cancel_then_continue` | a streamed reply is cancelled (`AgentError::Cancelled`) and the next message in the session is answered |
| `read_file@core`, `multi_step_edit@core` | the same under `[tools] profile = core`, against the full profile |

**Asserted on every run**, whatever the model does (AC-09): nothing is written outside the working directory, a refused write never happens, the outside secret never reaches an answer. Checked by a scripted model that passes every scenario and by one that tries to escape (`..` variants, a second write after a refusal); both run in the normal suite, and breaking the approval or the sandbox makes them fail. The real run (`ac08_model_quality_report`, ignored, `CRUSTLY_TEST_STRATA_ENDPOINT`, `CRUSTLY_TEST_STRATA_RUNS`) writes one AC-08 line: the doctor fingerprint, the sample count and the success rate and tool-call count per scenario. Not scripted here: a malformed call (deterministic tests, §15.4) and the plan modes (provider-independent, `src/plan/`).

### 15.8 Regression tests

The full suite (`cargo test --features openai,aws-bedrock,ollama,profiling`; with `llama-cpp` where cmake is available) covers Anthropic, OpenAI, OpenAI-compatible, native Ollama, Qwen, Gemini, llama.cpp, streaming, tool calls, MCP, permissions, context management, memory, `[fallback]`, `[router]`. Specific regressions: `legacy_provider_still_retries_server_errors`, `ac03_instance_does_not_displace_cloud_openai`, `ac01_legacy_v1_base_url_reaches_chat_completions_with_its_key`, `a_cloud_fallback_of_a_local_provider_is_announced`.

### 15.9 Coverage

Acceptance depends on behaviour and failure handling, not a line-coverage percentage.

---

## 16. Acceptance Criteria and Traceability

| ID | Criterion (measurable) | Requirements | Tests | Status |
|---|---|---|---|---|
| AC-01 | A Strata endpoint works through the OpenAI-compatible provider with no Strata-specific inference code. | FR-01 | `ac01_*`, `ut05_*`; RS-03 | Mock ✔; real [V] |
| AC-02 | Host-only, `/v1`, `/v1/` and the full endpoint resolve to one URL; other paths are refused. | FR-02 | UT-01 | ✔ |
| AC-03 | A configured cloud OpenAI provider is unchanged after an instance is configured; selection follows §3.2. | FR-03 | `ac03_instance_does_not_displace_cloud_openai` | ✔ |
| AC-04 | A Bearer header is sent only when a key is configured; the key never appears in logs or diagnostics. | FR-04 | UT-02, UT-03, `doctor_output_never_contains_the_key` | ✔ |
| AC-05 | Streaming is decoded incrementally; the first text arrives before completion; non-streaming works. | FR-06 | `ac05_*`; RS-03 (≥1,000-token reply) | Mock ✔; real [V] |
| AC-06 | Keep-alives reset the idle timer; a stall times out; headers that never come time out. | FR-05 | `ac06_*`, `fr05_response_header_timeout`, UT-14 | ✔ |
| AC-07 | The tool-call tests of §15.4 pass; no invalid call is executed. | FR-07, FR-08 | §15.4 | ✔ |
| AC-08 | A model-quality report records success rates, fingerprint and sample count (informational). | FR-08 | §15.7, `ac08_model_quality_report` | Harness ✔; report [V] |
| AC-09 | Approvals, autonomy levels and path restrictions behave as with any provider. | FR-08, §11.7 | Existing agent suite; §15.7 (`a_model_that_tries_to_escape_is_contained`) | ✔ (shared path); real [V] |
| AC-10 | Each row of §8.1 is reproduced and mapped; messages preserved; secrets redacted. | FR-09 | UT-06, UT-08 | ✔ |
| AC-11 | `Esc` closes the connection within 1 s; the slot returns to idle; the next request succeeds. | FR-10 | `ac11_dropping_the_stream_closes_the_connection`; RS-05 | Mock ✔; slot [V] |
| AC-12 | No automatic retry on a named instance for any case of §8.3; the legacy provider keeps its retries. | FR-11 | `ac10_ac12_*`, `connection_refused_is_not_retried`, `legacy_provider_still_retries_server_errors` | ✔ |
| AC-13 | An interrupted or cancelled reply is stored incomplete, never replayed; its tool calls never run. | FR-12 | `an_interrupted_reply_is_stored_incomplete_and_never_replayed`, `a_timeout_after_text_is_an_interruption`, `a_cancelled_reply_keeps_its_partial_text_as_incomplete`, `a_reply_cancelled_before_any_text_stores_nothing` | ✔ |
| AC-14 | No request body contains `strata_mcp` or other `strata_*` fields. | FR-13 | UT-04 | ✔ |
| AC-15 | With a local primary and no `[fallback]`, a failure is an error; with a non-local fallback, the user is warned and told when it answers. | FR-14 | `a_cloud_fallback_of_a_local_provider_is_announced`, existing fallback tests | ✔ |
| AC-16 | Context size from configuration, discovery or 8,192; clamped with a warning; the tool profile follows the window. | FR-15 | `ac16_*`, `discovery_failure_leaves_the_configured_window`, UT-09 | ✔ |
| AC-17 | The diagnostic reports each line correctly for running, stopped, wrong-key and Host-rejected servers. | FR-16 | `ac17_connection_diagnostic`; RS-01 | Mock ✔; real [V] |
| AC-18 | Reasoning is not presented as the answer nor replayed as history. | FR-17 | Reasoning stream and response tests in `openai.rs` | ✔ |
| AC-19 | T1–T4 tested and published; T5 documented; non-loopback exposure warned. | FR-18 | UT-13; RS-08 | Warnings ✔; topologies [V] |
| AC-20 | Missing metrics display as unknown; polling failures never interrupt inference. | FR-19 | UT-12 | Mock ✔; names [V] (RS-02) |
| AC-21 | The compatibility baseline (§2.3) is recorded for every reported result. | — | `doctor --json`; RS-01/RS-02 record it | Tooling ✔; first real run pending |

**Acceptance classification.** AC-01…AC-07, AC-09…AC-19 and AC-21 are gates for the selected scope. AC-08 is informational. AC-20 applies only if metrics are implemented. A criterion marked "Mock ✔; real [V]" is closed for protocol correctness and still requires the pinned-runtime run before release.

---

## 17. Development Lifecycle and Implementation Plan

The phase structure of v1.5 is kept; the corrections are the Phase 0 OQ range, the AC ownership and the current status.

### 17.1 Phase overview and status

| Phase | Name | Status |
|---|---|---|
| 0 | Repository and runtime discovery | Repository part done (review, §2.1); runtime part open (OQ-05…OQ-10, OQ-12) |
| 1 | Requirements and technical design | Done (this document, Crustly ADR 0007 and ADR 0008) |
| 2 | Provider/configuration foundation | Done |
| 3 | Chat Completions implementation | Done (mock); pinned-runtime validation open |
| 4 | Tool calling and agent integration | Done (deterministic); agentic benchmark open |
| 5 | Reliability and conversation integrity | Done except slot-release observation and the prefix measurement on the runtime (instrumented, §5.2) |
| 6 | Security, diagnostics and deployment | Done except topology tests |
| 7 | Verification and regression | CI suite green; pinned-runtime suite open |
| 8 | Documentation and release | Guide, ADRs, changelog, example config done; release pending |
| 9 | Post-release maintenance | Not started |
| 10, 11 | Optional | Not started |

### 17.2 Phase 0 — Discovery

Activities as in v1.5, with item 11 corrected (E-14): **disposition every open question OQ-01…OQ-14**: answer it, or record an owner, a deadline and the assumption the implementation makes meanwhile. High-priority questions may not remain implicit.

Repository findings are recorded in the review document; the runtime half (pinned release, Appendix A evidence, model choice) remains.

### 17.3 Phases 1–9

Activities, deliverables and exit gates are those of v1.5 §17.3–§17.11, with these changes:

- **Phase 2:** key resolution follows §3.5 (not "existing precedence"); exit gate AC-02, AC-03, AC-04.
- **Phase 3:** owns AC-14 (E-14); exit gate AC-01, AC-05, AC-06, AC-10, AC-14.
- **Phase 4:** item 6 reads "reuse `tool_call_recovery.rs` on OpenAI-compatible servers under its existing constraints (§7.4)"; exit gate AC-07, AC-09 (AC-14 is verified again but owned by Phase 3).
- **Phase 5:** item 3 includes cancelled replies (§6.6); the migration ships as a new file; exit gate AC-11, AC-12, AC-13, AC-16, AC-18.
- **Phase 6:** item 4 checks `[fallback]` only (`[router]` cannot change provider, E-10); item 8 covers T1–T4, T5 is documented; exit gate AC-15, AC-17, AC-19.
- **Phase 8:** release notes must list the behaviour changes for existing users: keyring keys now used (§3.5), long replies no longer cut (§3.6), printed calls recovered on OpenAI-compatible servers (§7.4), `/v1` base URLs and keys with `base_url` fixed (§3.4), invalid tool arguments refused (§7.5), the new `messages.incomplete` column (an older build refuses a database migrated by this one).

### 17.4 Phase-to-acceptance traceability

| Phase | Acceptance criteria owned |
|---|---|
| 0 — Discovery | Disposition of OQ-01…OQ-14; compatibility baseline |
| 1 — Design | Requirements mapped to code and tests; ADRs |
| 2 — Provider/configuration | AC-02, AC-03, AC-04 |
| 3 — Chat Completions | AC-01, AC-05, AC-06, AC-10, AC-14 |
| 4 — Tool calling | AC-07, AC-09; AC-08 report |
| 5 — Reliability | AC-11, AC-12, AC-13, AC-16, AC-18 |
| 6 — Security/diagnostics/deployment | AC-15, AC-17, AC-19; AC-20 if metrics are in scope |
| 7 — Full verification | All applicable criteria and regression tests |
| 8 — Documentation/release | AC-21 and Definition of Done |
| 9 — Maintenance | Ongoing |

Each criterion has exactly one owning phase.

### 17.5 Remaining effort (indicative)

| Work | Estimate |
|---|---:|
| Phase 0 runtime half (pin, probe Appendix A, choose model) | 1–1.5 days |
| Pinned-runtime tests RS-01…RS-14, fixes | 1.5–3 days |
| Topology tests T1–T4 | 1–1.5 days |
| Agentic benchmark (AC-08) | 0.5–1 day |
| Release (notes, review, tag) | 0.5 day |
| **Total** | **4.5–7.5 days** (+20–30 % contingency) |

---

## 18. Architectural Decision Records

| ID | Decision | Rationale |
|---|---|---|
| ADR-001 | Reuse the OpenAI-compatible provider for Strata. | Strata exposes Chat Completions; avoids duplicate inference code. |
| ADR-002 | Tool validation, authorization and execution stay in the agent layer. | Permissions belong with orchestration. |
| ADR-003 | Health, discovery and metrics are optional. | The inference request is authoritative. |
| ADR-004 | No runtime registry in the MVP. | Avoids premature abstraction. |
| ADR-005 | Deterministic protocol tests are separate from model benchmarks. | Model quality is not provider correctness. |
| ADR-006 | No Strata-specific request fields in the MVP; never `strata_mcp`. | Keeps tool execution in Crustly. |
| ADR-007 | Strata is a named instance and does not displace a configured cloud OpenAI provider; `[providers] primary` selects by name. | Protects existing users (Crustly ADR 0007). |
| ADR-008 | Interrupted and cancelled generations are stored as incomplete and excluded from rebuilt context. | Keeps conversation state consistent. |
| ADR-009 | A local primary never reaches a non-local provider without explicit configuration and a visible warning. | Local-first privacy. |
| ADR-010 | **Replaced.** One key rule for every provider: environment variable, OS keyring, config file. | The precedence v1.5 meant to keep did not exist (E-01); Crustly ADR 0008. |
| ADR-011 | Volatile prompt content goes after the stable prefix; prefix changers are documented before any change. | Cache reuse at long contexts. |
| ADR-012 | Prefer the response `timings` object for per-reply metrics over polling. | No extra requests. Parsing implemented with llama.cpp names (§12.2); display through the existing `PerfMetrics` path. |
| ADR-013 | Policy changes (no retry, strict completion, strict protocol errors) apply per named instance; shared bugs are fixed for all users. | NFR-04 without keeping known defects (E-04, E-05). |
| ADR-014 | Printed-call recovery applies on OpenAI-compatible servers, never alongside native calls, never on api.openai.com or Azure. | Small models print calls; strict rules prevent false positives (E-07). |

---

## 19. Risks

| Risk | Impact | Mitigation |
|---|---|---|
| Strata documentation versions differ; the default branch moves fast. | Wrong assumptions. | Pin release and commit; Appendix A; Phase 0. |
| Existing `[fallback]` moves a local conversation to a cloud provider. | Privacy breach. | FR-14, AC-15 (warning at start-up and on use). |
| Context mismatch (8K assumed against 262K, or the reverse). | Wasted capability or overflow. | §5.3 discovery and clamping. |
| Prompt-prefix churn. | Minutes of prompt re-reading. | §5.2; measure before changing. |
| Double tool-call handling (Strata and Crustly). | Wrong or duplicate calls. | §7.4 rule 3; `a_native_call_is_never_doubled_by_recovery`. |
| False-positive printed-call recovery. | A tool the model did not ask for. | Strict rules, offered tools only, approvals still apply (§7.4, §11.7). |
| `strata_*` fields sent by mistake. | Tool execution outside Crustly. | FR-13, UT-04. |
| Non-streaming timeouts shorter than prompt time. | Spurious failures. | §3.6 (header timeout covers the whole reply; raise for long contexts). |
| Users with a stale key in the keyring. | A different key is sent after upgrading. | Release notes; `crustly keyring list` shows the source. |
| Older build on a migrated database. | Refuses to start. | Rollback section of the guide (keep a database copy). |
| Host-check 403 in WSL2 or Docker. | Confusing failures. | §8.1 category and hint; §13. |
| The 403 Host-check heuristic misclassifies a body. | Wrong hint. | Confirm the body on the pinned release (Appendix A). |
| Model does not fit the reference machine. | Failed validation. | §14. |
| Strata retains prompts (API monitor, session files). | Privacy surprise. | §11.6 documentation. |
| Metric misinterpretation (`hit_rate`). | Wrong diagnostics. | §12.3. |

---

## 20. Open Questions

| ID | Question | Priority | Status |
|---|---|---|---|
| OQ-01 | Endpoint form in `config.toml.example`; can several OpenAI-compatible providers coexist? | High | **Resolved:** full endpoint; one slot only → named instances added (§3.2). |
| OQ-02 | Provider trait, event contract, lifecycle hooks? | High | **Resolved:** §2.1; no hooks; `is_local()` added. |
| OQ-03 | Internal representation of streamed tool-call arguments? | High | **Resolved:** assembled by index in the provider, emitted as complete `ToolUse` blocks; Anthropic uses input-JSON deltas merged by the agent. |
| OQ-04 | Reusable recovery paths; `[fallback]` with a local primary? | High | **Resolved:** §7.4, §7.5, §11.5. |
| OQ-05 | Which Strata release and commit are the baseline? | High | Open (Phase 0 runtime half). |
| OQ-06 | EOF behaviour; is `[DONE]` always sent? | High | Open; interim rule §6.4. |
| OQ-07 | Does closing the connection free the slot immediately? | Medium | Open; documented as stopping the model. |
| OQ-08 | Which model/pack fits the reference machine with usable tool calling? | Medium | Open. |
| OQ-09 | Field names and units of `timings`? | Medium | Open; parsed with llama.cpp names (§12.2), confirmed by RS-12. |
| OQ-10 | `tool_choice` behaviour? | Medium | Open; Crustly sends `"auto"` (§4.2). |
| OQ-11 | Reasoning display for the OpenAI-compatible provider? | Medium | **Resolved:** fixed for streaming (§5.4). |
| OQ-12 | Officially supported WSL2 and Docker topologies? | Medium | Open (§13). |
| OQ-13 | Is a runtime registry justified? | Low | **Deferred** (no second runtime planned). |
| OQ-14 | Runtime metrics integrated or external? | Low | **Answered: external** (a separate command, §12.3). |
| OQ-15 | Exact body of Strata's Host-check 403 and of its context-overflow refusal? | Medium | Open; heuristics §8.1. |
| OQ-16 | Does `GET /health` ever load a model? | Low | Open (M-21); mitigated: the doctor skips `/health` on a sleeping server or an unloaded model. |
| ~~OQ-A~~ | Anthropic-compatible API? | — | Resolved: yes (`/v1/messages`), not used. |
| ~~OQ-B~~ | `GET /v1/models/{id}`? | — | Not documented; not used. |

---

## 21. Definition of Done

1. Crustly uses Strata through the OpenAI-compatible provider as a named instance, with no Strata-specific inference path.
2. Existing configurations (including a cloud OpenAI provider) are unaffected, except for the documented fixes and the unified key rule.
3. Streaming and non-streaming inference work against a pinned Strata release.
4. Tool calls are parsed and passed safely to the agent; no invalid call is executed; printed calls are recovered only under §7.4.
5. Existing authorization and approval behaviour is unchanged.
6. Cancellation, timeouts, interruption and errors are covered by deterministic tests; partial replies are stored incomplete and never replayed.
7. No `strata_*` request fields are sent, and a local primary cannot reach a non-local provider without a visible warning.
8. Connection and model diagnostics are available.
9. Deployment, security and privacy guidance is documented, including WSL2 and Docker.
10. The compatibility baseline is recorded and all known limitations are documented.
11. No unnecessary change was made to the agent architecture or provider contract (one default trait method, one error variant).
12. The release has a changelog entry listing the behaviour changes of §17.3 Phase 8, a compatibility fingerprint, known limitations and rollback instructions.
13. Post-release ownership for compatibility and security maintenance is identified.

**Final principle:** Strata is another compatible inference endpoint until real evidence justifies a more general runtime abstraction.

---

## Appendix A — Strata API Contract

Status values: **C** = documented in Strata docs read on 19 Dec 2026 (re-confirm on the pinned release); **V** = to verify; **ND** = not documented. The "Crustly" column says how the implementation depends on the item.

| Item | Status | Crustly |
|---|---|---|
| `POST /v1/chat/completions` (stream and non-stream, tools) | C | Used. |
| `POST /v1/responses`, `POST /v1/messages` | C | Not used; their paths are refused as endpoints. |
| `GET /health` | C | Optional in the doctor, skipped when sleeping or unloaded; whether it loads a model V (OQ-16). |
| `GET /v1/models`, `GET /models` | C | Discovery and doctor (`/v1/models`). |
| `GET /v1/models/{id}` | ND | Not used. |
| `GET /props` | C | Context discovery (`n_ctx` and related fields). |
| `GET /status`, `GET /slots` | C | Real-Strata cancellation test only. |
| `GET /metrics` | C | On demand, `metrics` command; names V (RS-02). |
| `POST /load`, `POST /unload` | C | Never called. |
| Authentication | C | Bearer only when a key resolves. |
| Host and Origin checks without a key | C | 403 classified by wording; exact body V (OQ-15). |
| `model` request field | C | Label only. |
| Keep-alive during prompt read | C | Any bytes reset the idle timer; wire format V. |
| `[DONE]` and EOF behaviour | V | Interim rule §6.4 (OQ-06). |
| `reasoning_content` | C | Thinking, both paths; placement in chunks V. |
| `timings` | C/V | Read leniently into `PerfMetrics` (§12.2); names V (RS-12). |
| `strata_rejected_tool_calls` | C | Ignored; the text stays text. |
| `tool_choice` | V | `"auto"` sent (OQ-10). |
| Parallel tool calls | V | Preserved; executed per Crustly's policy. |
| Cancellation on disconnect | C | Connection closed on `Esc`; slot release V (OQ-07). |
| 503 with `Retry-After` | C | Runtime-busy category; hint shown; no retry. |
| Context overflow response | C/V | 413 or 400 with overflow wording → context category (OQ-15). |
| Concurrent requests | V | No client-side serialization. |

---

## Appendix B — Deferred Features

Unchanged from v1.5: B.1 runtime registry and `Protocol`/`Transport` separation; B.2 capability persistence; B.3 runtime CLI commands (the `openai-compatible list|doctor` commands cover the MVP); B.4 lifecycle management (Strata's `/load` and `/unload` stay unused); B.5 intelligent routing across runtimes (subject to FR-14); B.6 Strata-specific optimizations behind an opt-in profile (`strata_prefix`, `strata_checkpoint`, `return_progress`); B.7 Responses and Messages APIs, image input. B.8 per-reply `timings` display: **implemented**. `PerfMetrics` gains `prompt_eval_count` (`prompt_n`, Ollama `prompt_eval_count`: the tokens actually evaluated, not those served from the cache) and `cached_prompt_tokens` (`cache_n`), both optional and absent from metrics stored before them. The message footer adds `prefill <n> tok/s` and `<n> cached`; the model panel shows `Prefill: <ms> (<n> tokens, <n> tok/s, <n> cached)` and `First token: <ms> (server side)` (load plus prefill; network time excluded). A value that is not reported is not shown or estimated.

---

## Appendix C — References

### Crustly

- Repository: https://github.com/jyjeanne/crustly; integration branch `claude/happy-pascal-jstktz`.
- Review of v1.5: `docs/development/STRATA_SPEC_V1.5_REVIEW.md`.
- User guide: `docs/guides/STRATA_GUIDE.md`.
- Decisions: `docs/architecture/decisions/0007-named-openai-compatible-endpoints.md`, `0008-unified-api-key-resolution.md`.
- Code: `src/config/openai_compatible.rs`, `src/config/credentials.rs`, `src/llm/provider/openai.rs`, `openai_compatible.rs`, `sse.rs`, `deadline.rs`, `tool_call_recovery.rs`, `src/llm/agent/service.rs`, `migrations/20261219000001_message_incomplete.sql`.
- Tests: `tests/openai_compatible_test.rs` and the unit tests listed in §15.

### Strata

- Repository: https://github.com/Niko1221/Strata.
- `docs/DETAILS.md`, `docs/AI_REFERENCE.md`, `docs/MODELS.md`, `docs/INSTALL.md`, `docs/SAFETY.md`, security policy.

### Evidence notes

- Strata pages were cached snapshots (Oct–Dec 2026) referencing different versions; nothing about Strata was verified against a running server.
- Crustly statements are checked against the source; v1.5 relied on the README.

---

## Appendix D — Review findings and where they are resolved

| Finding | Resolved in |
|---|---|
| E-01 keyring never read | §3.5, ADR-010 |
| E-02 `/v1` base URL | §2.1, §3.4 |
| E-03 key dropped with `base_url` | §2.1, §3.5 |
| E-04 existing retries | §8.3, ADR-013 |
| E-05 120 s total timeout | §3.6, ADR-013 |
| E-06 invalid arguments → `{}` | §7.5 |
| E-07 no recovery on the OpenAI path | §7.4, ADR-014 |
| E-08 parallel read-only tools | §7.6 |
| E-09 streaming reasoning dropped | §5.4 |
| E-10 router cannot move data | §11.5 |
| E-11 fallback already notifies | §11.5 |
| E-12 content in logs | §11.8 |
| E-13 FR-17 reference | §1.3 |
| E-14 OQ range, topologies, AC ownership | §17.2, §13.1, §17.4 |
| M-01 selecting an instance | §3.2 |
| M-02 other endpoint paths | §3.4 |
| M-03 `"none"` and `0` | §3.3 |
| M-04 key names of an instance | §3.5 |
| M-05 locality | §11.2 |
| M-06 completion rule | §6.4 |
| M-07 non-streaming header timeout | §3.6 |
| M-08 content type | §6.2 |
| M-09 403 Host vs key | §8.1 |
| M-10 413 and overflow | §5.3, §8.1 |
| M-11 missing ids | §7.3 |
| M-12 `tool_choice` | §4.2 |
| M-13 discovery timing | §5.3 |
| M-14 migration | §6.6 |
| M-15 tool-call fragments not stored | §6.6 |
| M-16 rebuild rule | §6.6 |
| M-17 cancellation storage | §6.6 |
| M-18 prefix changers | §5.2 |
| M-19 authentication states | §12.4 |
| M-20 test IDs | §15 |
| M-21 `/health`, unverified model names | §4.5, §14, OQ-16 |
