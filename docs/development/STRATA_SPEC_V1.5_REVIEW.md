# Review of "Strata Runtime Integration — Technical Specification v1.5"

| Field | Value |
|---|---|
| Reviewed document | `strata-integration-spec-v1.5.md` (1,159 lines) |
| Crustly baseline | branch `master`, commit `f5eb2d19`, rustc 1.97.0 |
| Method | Every **[C-Crustly]** and **[V]** statement about Crustly was checked against the source. Strata statements (**[C-Strata]**) could not be checked: no Strata release was run (no GPU, no pinned release in this environment). |
| Follow-up | The corrected specification is `STRATA_INTEGRATION_SPEC_V1.6.md` (Appendix D maps every finding to its section). |
| Outcome | 14 errors (wrong facts or internal contradictions), 21 gaps (missing information), answers to OQ-01…OQ-04 and OQ-11, and the implementation choices made where the spec left a decision open. |

Severity: **High** = would lead to a wrong implementation or a regression; **Medium** = ambiguity an implementer must resolve; **Low** = editorial.

---

## 1. Errors

### 1.1 Wrong statements about the existing Crustly code

| # | Spec location | Spec says | The code does | Severity |
|---|---|---|---|---|
| E-01 | §2.1, §3.5, ADR-010 | "Credentials: keyring first, then environment variables" [C-Crustly]; "keep Crustly's existing precedence". | The keyring is **never read** when providers are built. `ProviderSecrets::load_with_fallback` has no caller; `Config::load_provider_api_keys` reads environment variables only, and they override the config file. `crustly keyring set openai …` stores a key no request ever uses. The real precedence is **env var > config file**; the README is wrong. ADR-010 therefore preserves a precedence that does not exist. **Resolved by ADR 0008:** environment variable, then keyring, then config file, for every provider. | High |
| E-02 | §2.1 row 2, OQ-01 | OpenAI-compatible servers are configured with a `/v1` base URL (`OPENAI_BASE_URL=http://localhost:1234/v1`). | `OpenAIProvider` POSTs to `base_url` **verbatim**. The README form sends the request to `…/v1` and fails (404). `config.toml.example` uses the full endpoint (`…/v1/chat/completions`). The two documented forms contradict each other and only one works. | High |
| E-03 | §3.5, FR-04 | (implicitly) a configured key is sent. | When `[providers.openai] base_url` is set, the factory builds `OpenAIProvider::local`, which **discards `api_key`**. A remote OpenAI-compatible server that needs a key (OpenRouter, Groq, an authenticated Strata) never receives it. | High |
| E-04 | §8.3 | Retries are "No" for every case; presented as a new policy for the shared provider. | `OpenAIProvider` already retries **3 times with backoff** on HTTP errors, 429, timeouts and 5xx, for both `complete` and stream establishment. Applying FR-11 to the shared provider would change cloud-OpenAI behaviour (contradicts NFR-04). The policy must be per instance. | High |
| E-05 | §3.6 | Timeouts are new knobs; default total = none. | The shared client has a hard **120 s total timeout** (`reqwest::ClientBuilder::timeout`), which also counts the time spent reading a streamed body. Any reply that takes longer than 120 s is cut, however active the stream is. This contradicts §3.6 for every existing user, not only Strata. **Fixed:** the client-wide deadline is gone for OpenAI, Anthropic, Gemini and Qwen; non-streaming requests keep it, streams have a header deadline and an idle limit (`provider/deadline.rs`). | High |
| E-06 | §7.5 ("do not turn an invalid call into a valid one") | Existing mechanism refuses invalid arguments. | Both OpenAI paths (non-streaming and streaming) replace **unparseable argument JSON with `{}`**. For a tool with no required argument, `{}` is valid, so a malformed call is executed. | High |
| E-07 | §7.4 item 2–3, §17.6 item 6 | Crustly's printed-call recovery (`tool_call_recovery.rs`) applies to the OpenAI-compatible path and must not double-handle. | `tool_call_recovery` is used only by native Ollama and in-process llama.cpp. The OpenAI provider never scans text for printed calls, so for Strata there is **no** Crustly-side recovery at all: an undeclared call returned as text stays text. "No double handling" is satisfied trivially; "reuse existing recovery" is not possible without new wiring. **Fixed:** the OpenAI provider now uses `tool_call_recovery` for OpenAI-compatible servers (not api.openai.com or Azure), only when no native call arrived. | Medium |
| E-08 | §7.6 | "Concurrency stays under Crustly's tool policy (sequential by default)." | Read-only, idempotent tools (`is_parallelizable`) run **in parallel** via `join_all` by default; only the others run one at a time. | Medium |
| E-09 | §5.4, OQ-11 | Reasoning display applies (to be confirmed). | Non-streaming: `reasoning_content` becomes a `Thinking` block — correct. **Streaming: `reasoning_content` deltas are dropped** (the delta struct has no such field). In the TUI (which streams) Strata's thinking disappears, and a reasoning-only reply arrives empty. | High |
| E-10 | §11.5, §17.8 item 4 | `[router]` can select models (implying it may move data between providers). | `configure_agent` passes the **same provider** to all three router tiers; the router only changes the model name on the main provider. It cannot move data to another provider. Only `[fallback]` (and the unused `FailoverProvider`) can. | Low |
| E-11 | §11.5, OQ-04 | Whether the fallback notifies is unknown. | Already implemented: `[fallback]` is off by default, startup prints "☁ Fallback provider (used only when the main one fails)", and a reply answered by the fallback carries "☁ Answered by the fallback provider X (reason)" plus a `[FAILOVER]` log line. What is missing is only a warning when the main provider is local and the fallback is not. | Low |
| E-12 | §11.8, NFR-02 | (assumes) no content is logged. | The OpenAI stream parser logs the first 200 characters of an unparseable chunk at `warn` level, and `apply_streamed_tool_input` logs raw tool arguments: content reaches the log file in debug mode. **Fixed** for OpenAI, and later for Anthropic, Gemini and Qwen: sizes are logged, not content. | Medium |

### 1.2 Internal contradictions and wrong references

| # | Location | Problem | Severity |
|---|---|---|---|
| E-13 | FR-17 | "Reasoning content is handled by an explicit policy (§6.6)" — §6.6 is *Incomplete responses*; the reasoning policy is **§5.4**. | Low |
| E-14 | §17.2 vs §17.14 | Phase 0 activity 11 resolves "OQ-01…OQ-08"; the traceability table closes "OQ-01…OQ-14" in Phase 0. FR-18 covers "WSL2 and Docker" while AC-19 requires T1–T5 (including remote T5). AC-14 is "closed" by both Phase 3 and Phase 4. | Medium |

Editorial (Low): the revision-notes table is followed by `---` with no blank line, which some renderers read as part of the table.

---

## 2. Missing information

### 2.1 Configuration and selection

| # | Gap | Resolution chosen in the implementation |
|---|---|---|
| M-01 | **How a named instance becomes the main provider.** Crustly picks the main provider by fixed priority (Qwen → Ollama → llama.cpp → OpenAI → Gemini → Azure → Anthropic); there is no "active provider" key. §3.2 creates an instance but never says how it is chosen, nor how `[fallback]` or `--model` name it. | New optional `[providers] primary = "<name>"`. Without it, enabled `openai_compatible` instances come first in the priority order (alphabetical), so adding one is enough; existing configurations without the new section resolve exactly as before. `[fallback] provider = "strata"` and `--model` work with instance names. |
| M-02 | Endpoint paths other than the four in §3.4 (`https://openrouter.ai/api/v1`, a reverse-proxy path, Azure deployment URLs). | Strict rule for named instances: host only → `/v1/chat/completions`; path ending in `/v1` → `+/chat/completions`; full endpoint unchanged; `/messages` and `/responses` refused; any other path refused with a message naming the accepted forms. For the legacy `[providers.openai] base_url`, only the `/v1` and host-only forms are rewritten (fixes E-02); everything else is left as it was. |
| M-03 | `request_seconds = "none"` mixes a string and an integer in one TOML key; no rule for `0`. | Accepted: omitted, `"none"` or `0` = no deadline; a positive integer = deadline. Other strings are a configuration error. |
| M-04 | Key resolution for a *named* instance (env var name, keyring entry name). | Env var (`api_key_env`, default `<NAME>_API_KEY`, e.g. `STRATA_API_KEY`) → keyring entry `<name>_api_key` (so `crustly keyring set strata KEY` works) → `api_key` in the file: the order every provider follows since ADR 0008 (the first version read the keyring first). |
| M-05 | Locality of an endpoint (needed by FR-14) is never defined. | `local = true/false` per instance; default derived from the host: loopback, `localhost`, private (RFC 1918 / ULA / link-local) addresses, `host.docker.internal` and `*.local` count as local. |

### 2.2 Protocol behaviour

| # | Gap | Resolution chosen |
|---|---|---|
| M-06 | §6.4: EOF without `[DONE]` is accepted only if "validated against the pinned Strata" — a process condition, not a runtime rule. | A stream is complete when `[DONE]` **or** a `finish_reason` was received. EOF with neither → `IncompleteResponse`. To be re-checked under OQ-06. |
| M-07 | §3.6: for **non-streaming** requests most llama.cpp-derived servers send headers only after the whole generation, so the "response headers" timeout is really "prompt + generation". 300 s can be shorter than the documented 4.5 min prompt read at 262K plus generation. The spec also misses that Crustly uses non-streaming requests in real use: `crustly run`, and the final "answer without tools" request in the TUI. | Headers timeout default kept at 300 s but documented as covering the full reply for non-streaming calls; users with long contexts raise it. |
| M-08 | §6.2 lists "missing content type" as a test but not the expected result. | Missing `Content-Type` is accepted; a non-`text/event-stream` type or a non-UTF-8 charset is a protocol error. |
| M-09 | §8.1 distinguishes 403 "key" from 403 "Host not allowed" but does not give Strata's 403 body. | Heuristic: a 403 whose body mentions `host`, `allowed_hosts` or `origin` is a Host-check rejection; any other 403 is authentication. To confirm on the pinned release. |
| M-10 | §8.1 lists 413 and context overflow but no Strata body/status for the overflow refusal (Appendix A says "status code and body V"). | 413, and any 400 whose message matches the existing context-overflow phrases, map to the context category, so compaction and `[fallback] on_overflow` apply. |
| M-11 | §7.3: "missing IDs are handled by the existing contract" — the existing contract **silently drops** a streamed call without id or name, so the model's call vanishes with no result and no notice. | Kept for legacy use. In strict mode a call with a name but no id gets a generated id (`call_<index>`), so it reaches the agent and is validated like any other; a call without a name is a protocol error (incomplete). Duplicate ids are a protocol error (§7.3). Later extended to the legacy stream too: a named call without an id gets `call_<index>` instead of being dropped. |
| M-12 | §4.2: whether `tool_choice: "auto"` is sent. Crustly always sends `"auto"` when tools are present. | Kept (it is not *forced* tool choice). Flagged for OQ-10. |
| M-13 | §5.3: the configured window must be clamped by the reported one, but discovery "never blocks inference" — the spec does not say when discovery runs. | Discovery (on by default, `discover = false` turns it off) runs once in the background at start-up; its result applies from the next request. Configured > reported → clamped with a warning. |

### 2.3 Conversation state

| # | Gap | Resolution chosen |
|---|---|---|
| M-14 | §6.6/FR-12 require storing an incomplete message but the spec does not mention the **database migration** this needs (the `messages` table has no flag; shipped migrations must never be edited). | New migration adds `messages.incomplete`. |
| M-15 | §6.6 wants partial *tool-call fragments* stored. Crustly never stores tool calls in the database (only a one-line `tool_log`), so there is nowhere to put them. | Only the partial text is stored; fragments are discarded (and never executed). |
| M-16 | §6.6 asks for "one documented rule" for rebuilt context but proposes none. | Rule: incomplete assistant messages are **excluded** from context rebuilt from the database; they remain visible in the history with a ⚠ marker. |
| M-17 | §9.1: on `Esc` the partial message is stored — but cancellation drops the provider future (`tokio::select!`), so the partial text is gone. | **Fixed later:** the run keeps the streamed text outside the dropped future (`PartialReply`), so a reply cancelled mid-stream is stored marked incomplete like an interrupted one; nothing is stored when no text had arrived. The TUI shows the stored incomplete reply at once. |
| M-18 | §5.2 prompt-prefix stability does not list the existing prefix changers. In Crustly the system prompt is stable within a session except: (a) the line pointing at `.crustly/progress.md` appears after the first request creates that file, (b) edits to `AGENTS.md`/`CLAUDE.md`/`CRUSTLY.md`/`.crustly/memory.md` change the notes, (c) a switch between core and full tool profile (e.g. after context discovery) swaps the system prompt and the tool list, (d) compaction. Recall blocks are already placed in the user turn (after the prefix). | Documented; no change. |

### 2.4 Diagnostics and process

| # | Gap | Resolution chosen |
|---|---|---|
| M-19 | §12.4 "Authentication: successful / failed / not configured" cannot tell "no key needed" from "key accepted": Strata without a key accepts any key. | States: `ok (key sent)`, `failed`, `not configured`, `not required`. |
| M-20 | Test IDs used in §16 are undefined: `IT-real-01`, "Config regression", "Mock tests" (AC-12, AC-13, AC-15) have no entry in §15. SSE and tool-call tests have no IDs. | Tests are named after the AC they cover (`ac12_…`, `ac13_…`) in `tests/openai_compatible_test.rs`. |
| M-21 | `/health` authentication behaviour and whether it can load a model are unknown (§4.5 notes the second only). Models named in §14.3 (Qwen4-35B-A3B, Qwen3.8-Flash-Next, Inkling 2 Mini) could not be verified. | The doctor treats `/health` as optional and never calls `/load`. |

---

## 3. Answers to the Crustly-side open questions

| OQ | Answer (from the code) |
|---|---|
| OQ-01 | `config.toml.example` uses the **full** endpoint; the README uses the `/v1` base, which does not work (E-02). Only **one** OpenAI-compatible provider can be configured (`[providers.openai]`); named instances did not exist → added (§3.2 "if no" branch). |
| OQ-02 | `Provider` trait (`src/llm/provider/trait.rs`): `complete`, `stream` → `Stream<Item = Result<StreamEvent>>`, capability flags, `name`, `default_model`, `context_window`, `calculate_cost`. Events: `MessageStart`, `ContentBlockStart/Delta/Stop` (text, thinking, input-JSON deltas), `MessageDelta` (stop reason, usage, perf metrics), `MessageStop`, `Error`, `Ping`. No lifecycle hooks; cancellation is by dropping the stream (orchestration layer). One default method `is_local()` was added (no lifecycle semantics; needed for FR-14). |
| OQ-03 | The OpenAI provider assembles fragments by `index` into `ToolUse` blocks emitted when the stream ends (input already parsed). Anthropic sends `InputJsonDelta`, merged by the agent at `ContentBlockStop`. |
| OQ-04 | Reusable: schema refusal with expected arguments (`schema_check.rs`, `tool_round.rs`), tool-loop guards (middleware). Not reusable for OpenAI as wired: `tool_call_recovery` (E-07). `[fallback]` behaviour: E-11. |
| OQ-11 | Non-streaming yes, streaming no (E-09) → fixed. |

OQ-05…OQ-10 and OQ-12 need a running, pinned Strata and stay open; OQ-13/OQ-14 are product decisions (both deferred: no registry, no metrics polling).

---

## 4. Scope implemented on this branch

Implemented (MVP, deterministic, CI-testable): FR-01…FR-07, FR-09…FR-11, FR-12, FR-13, FR-14, FR-15, FR-16, FR-17. Fixes of E-02, E-03, E-06, E-09, E-12 apply to every OpenAI-compatible user because they are bugs; E-04/E-05 policy changes (no retry, idle/header timeouts, strict stream completion) apply to named instances only, so cloud OpenAI keeps its behaviour (NFR-04).

Not implemented (require hardware, a pinned release or a product decision): a run of the real-Strata tests (§15.6; the suite now exists, `tests/strata_real_test.rs`), a run of the agentic scenarios (§15.7, AC-08; the harness now exists, `tests/strata_agentic_test.rs`), topology validation (AC-19). Runtime metrics (FR-19) and capability provenance (FR-20), both P2, are now implemented (an on-demand `metrics` command; capabilities reported by the doctor, not persisted). `timings` is now parsed with llama.cpp's names, to confirm by RS-12 (OQ-09). Fixed afterwards: E-01 (ADR 0008, unified key resolution, with a compatibility note in the changelog), E-05 (deadlines per phase for every HTTP provider), E-07 (printed-call recovery on OpenAI-compatible servers), E-12 (no content in logs, every provider), M-11 for the legacy stream, M-17 (partial text of a cancelled reply). E-04 is kept by design (cloud OpenAI retries). The remaining errors (E-08, E-10, E-11, E-13, E-14) are mistakes in the spec text, not in the code.
