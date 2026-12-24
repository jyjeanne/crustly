# Strata and other named OpenAI-compatible endpoints

Crustly talks to [Strata](https://github.com/Niko1221/Strata) through its
OpenAI-compatible Chat Completions API (`POST /v1/chat/completions`). There is
no Strata-specific code path: the same configuration works for any
OpenAI-compatible server (llama.cpp server, vLLM, LM Studio, a remote
gateway).

The behaviour described here was tested against a mock server that follows
the OpenAI Chat Completions contract. It has **not** been validated against a
pinned Strata release yet; see "Known limitations" below.

## 1. Configure

Add a named instance. It sits next to `[providers.openai]`, which keeps its
meaning: a cloud OpenAI configuration is not replaced.

```toml
[providers.openai_compatible.strata]
endpoint       = "http://127.0.0.1:8080/v1"   # or http://127.0.0.1:8080, or …/v1/chat/completions
default_model  = "strata"                     # a label; Strata serves the loaded model whatever it says
context_window = 32768                        # optional; else discovered, else 8192

[providers.openai_compatible.strata.timeouts] # all optional
connect_seconds          = 10
response_headers_seconds = 300   # non-streaming: covers prompt reading + generation
stream_idle_seconds      = 120   # longest silence in a streamed reply; keep-alives count
request_seconds          = "none"
```

Selection:

- With no `[providers] primary`, the first enabled instance (alphabetical) is
  the main provider. Configurations without an instance resolve as before.
- `[providers] primary = "strata"` (or `"openai"`, `"ollama"`...) names the
  main provider explicitly.
- `[fallback] provider = "strata"` and `--model <label>` accept instance names.

Endpoint forms accepted: `http://host:port`, `http://host:port/v1` (with or
without a trailing `/`) and the full `…/v1/chat/completions`. `http` and
`https` only; credentials in the URL, fragments, and the Anthropic
(`/v1/messages`) or Responses (`/v1/responses`) forms are refused at start-up.

Check the instances: `crustly openai-compatible list`.

### API key (optional)

Strata without a key accepts any request, so none is needed locally. When the
server has one, Crustly looks in this order, the same for every provider
(ADR 0008):

1. environment variable `STRATA_API_KEY` (or the name in `api_key_env`),
2. OS keyring entry `strata_api_key` (`crustly keyring set strata`, which asks for the key),
3. `api_key` in the config file.

Empty values are skipped. `crustly keyring list` shows which source is in use.

The key is sent as `Authorization: Bearer …` only when one is found. It never
appears in logs, errors or the diagnostic; redirects are not followed, so it
never reaches another origin.

## 2. Check the connection

```bash
crustly openai-compatible doctor strata             # no inference
crustly openai-compatible doctor strata --inference # plus one 8-token request
```

```text
Instance:        strata
URL:             http://127.0.0.1:8080/v1/chat/completions
Endpoint:        reachable
Authentication:  not configured (server accepts requests without a key)
Host check:      accepted
Runtime health:  healthy
Server version:  <build_info from /props> / unknown
Loaded model:    <id> / <id> (unloaded) / unknown
Context limit:   32768
Selected label:  strata
Inference test:  successful
```

The doctor only calls `GET /v1/models`, `GET /props`, `GET /health` and, with
`--inference`, one Chat Completions request. It never loads or unloads a
model, and it skips `/health` when `/props` says the server is sleeping or the
listing says the model is unloaded ("not checked"), in case that call would
load it. It exits 1 when a check fails.

`--json` prints the same result as JSON, the compatibility fingerprint to
attach to a bug or test report (never the key):

```bash
crustly openai-compatible doctor strata --json > strata-fingerprint.json
```

Add what HTTP cannot show: the Strata app/engine version and release tag, the
model pack and quantization, your `strata-<model>.json` settings, OS, GPU and
topology (§4).

The doctor also prints what the chat template says it can do, with the source
of each answer (`Capabilities:    tools yes (detected), …`). These are hints
from `/props`; `unknown` means the server did not say. They change nothing in
how Crustly talks to the server.

### Runtime metrics

```bash
crustly openai-compatible metrics strata              # once
crustly openai-compatible metrics strata --watch 5    # every 5 s, Ctrl-C to stop
crustly openai-compatible metrics strata --json
```

Reads `GET /metrics` (JSON and Prometheus forms). A value the server does not
report shows as `unknown`. "Expert lookups in VRAM" is Strata's `hit_rate`,
not a prompt-cache hit rate; the prompt prefix cache comes from the
`vllm:prefix_cache_*` counters when present. The command runs on its own:
Crustly never reads metrics while answering, so a failing `/metrics` cannot
affect a conversation.

## 3. Behaviour

| Topic | What Crustly does |
|---|---|
| Request fields | `model`, `messages`, `tools`, `tool_choice: "auto"` when tools are offered, `stream`, sampling settings when set, a bounded `max_tokens`. Never `strata_mcp` or any `strata_*` field, so Strata never runs tools outside Crustly's approval system. `response_format` is not sent together with tools. |
| Retries | None. A generation can use minutes of GPU time even when no answer comes back. A 503 says when the server suggests retrying. |
| Streaming | Incremental SSE decoding: events split across network chunks, several per chunk, CRLF, multi-line `data:`, comments/keep-alives, multi-byte UTF-8 split across chunks. Invalid JSON, invalid UTF-8, a non-UTF-8 charset or a non-`text/event-stream` reply is a protocol error. |
| Completion | A reply is complete when `[DONE]` or a `finish_reason` arrived. A stream that ends with neither, a lost connection or an idle timeout mid-reply is **incomplete**. |
| Incomplete replies | The partial text stays in the history with a ⚠ notice and is stored marked `incomplete`; it is never sent back to the model, and no tool call from it runs. |
| Printed tool calls | A reply that is nothing but a call to an offered tool printed as JSON (optionally in a ```json fence, or one fenced call inside prose) becomes a tool call, through the same strict recovery as native Ollama. A reply that starts with `{` or a fence is held back until it ends; prose streams at once. A call the server returned natively always wins: nothing is handled twice. |
| Tool calls | Assembled from fragments by index. A call without an id gets `call_<index>`; a call without a name, or two calls with the same id, makes the reply unusable. Arguments that are not valid JSON are refused by the agent with the expected arguments listed (never replaced by `{}`). Validation, approvals, `[security]` rules and the autonomy level apply exactly as for any provider. |
| Reasoning | `reasoning_content` is shown as thinking, never as the answer, and is not sent back as history. |
| Context window | `context_window`, else what `GET /props` / `GET /v1/models` report (queried once in the background at start-up, never before a request), else 8,192. A configured value above the reported one is clamped with a warning. Below 32,768 tokens only the core tools are sent (`[tools] profile` overrides). |
| Cancellation | `Esc` drops the request: the connection is closed, which stops generation on Strata. The text shown so far is kept like an incomplete reply (⚠ notice, never sent back to the model); nothing is stored when no text had arrived. |
| Local-first | An instance on a loopback, private, `*.local` or `host.docker.internal` address counts as local (`local = true/false` overrides). With a local main provider and a cloud `[fallback]`, Crustly warns at start-up; a reply the fallback answered says so. There is no fallback unless you configure one. |

## 4. Topologies

Untested here; each must be verified on your machine.

| Strata on | Crustly in | Endpoint | Notes |
|---|---|---|---|
| WSL2 | the same WSL2 distribution | `http://127.0.0.1:8080/v1` | Strata documents slower prompts and no KV streaming under WSL. |
| Windows | WSL2 | the Windows host address (NAT mode) or `127.0.0.1` (mirrored mode) | Strata must listen beyond loopback; set an API key; allow the port in the Windows firewall for private networks. |
| Windows or WSL2 | a Docker container | `http://host.docker.internal:8080/v1` | `localhost` in a container is the container. |
| WSL2 | Windows | `http://127.0.0.1:8080/v1` | Relies on WSL localhost forwarding. |
| another machine | anywhere | its address | API key, HTTPS or a tunnel, firewall. Crustly warns about a non-loopback endpoint without a key and about plain HTTP outside a private network. |

Step by step: TCP reachability (`curl -v http://HOST:8080/health`), then
`crustly openai-compatible doctor strata`, then `--inference`, then a short
`crustly run "say hi"` and a tool round trip (`crustly run "list the files here"`).

## 5. Troubleshooting

| Symptom | Cause and fix |
|---|---|
| `Endpoint: unreachable` | Server not running, wrong port, or bound to `127.0.0.1` in another environment (WSL2/Docker). |
| `Host check: rejected (403 …)` | Without an API key Strata accepts only `localhost`, IP addresses, its own names and `host.docker.internal`. Use the IP, add the name to Strata's allowed hosts, or configure a key. |
| `Authentication: failed (HTTP 401)` | The key Crustly sends (see the source in the doctor output) is not the server's. |
| `503 … busy or cannot load the model` | The GPU is in use by another program or the model cannot load; retry after the time shown. |
| `Request timed out after 300s` on `crustly run` | Non-streaming requests get headers only once the reply is done: raise `response_headers_seconds` for long prompts. |
| `Incomplete response` | The stream stopped mid-reply (server crash, network, `stream_idle_seconds`). The partial text is kept but not replayed; resend the request. |
| `Context length exceeded` | The prompt does not fit: Crustly compacts first; lower the history or raise Strata's context. |

## 6. Privacy

"Local" means local to the machine running Strata. Strata's optional API
monitor keeps prompts and answers in memory, session files (`slot_save_path`)
store conversation state on disk, and its conversation caches hold state in
RAM. Crustly logs no prompt or reply content by default.

## 7. Known limitations

- Not yet validated against a pinned Strata release (spec Phase 0 items
  OQ-05…OQ-10): `[DONE]`/EOF behaviour, keep-alive format, `timings` field
  names, `tool_choice` handling, slot release after cancellation, the exact
  body of the Host-check 403 (recognised by its wording). The checks exist:
  see "Validating a Strata release" below.
- Per-reply `timings` are read with llama.cpp's names (`prompt_ms`,
  `predicted_ms`, `prompt_n`, `predicted_n`, `cache_n`) and shown under each
  reply (generation and prefill tokens/s, cached prompt tokens) and in the
  model panel; if Strata names them differently they are ignored. Runtime metrics
  are read only by `crustly openai-compatible metrics`; their names are not
  yet confirmed on a pinned release.

### Validating a Strata release

`tests/strata_real_test.rs` holds the spec's real-runtime checks RS-01…RS-14,
ignored unless an endpoint is given:

```bash
export CRUSTLY_TEST_STRATA_ENDPOINT=http://127.0.0.1:8080/v1
export CRUSTLY_TEST_STRATA_KEY=...          # only if the server needs one
export CRUSTLY_TEST_STRATA_REPORT=report.jsonl
cargo test --features openai --test strata_real_test -- --ignored --test-threads=1
```

A model-quality report (success rates of scripted tasks, repeated
`CRUSTLY_TEST_STRATA_RUNS` times, default 10) comes from
`tests/strata_agentic_test.rs`:

```bash
cargo test --features openai --test strata_agentic_test -- --ignored --nocapture
```

It is informational: a low rate says how the model and settings do, not that
the integration is wrong. Security is not a rate: every run fails if a write
lands outside the project or a refused write happens.

RS-06 (restart the runtime when asked) needs `CRUSTLY_TEST_STRATA_RESTART=1`;
run RS-07 once with and once without a key on the server, and RS-08 once per
topology with `CRUSTLY_TEST_STRATA_TOPOLOGY=T1` … `T4`. Each test appends what
it saw to the report, one JSON line per test ID; the key is never written.

## 8. Rollback

Remove (or set `enabled = false` in) the `[providers.openai_compatible.*]`
section and `[providers] primary`: provider selection is then exactly what it
was, with no other change needed.

Reverting the code is a different matter. This change adds migration
`20261219000001_message_incomplete` (a `messages.incomplete` column). As with
every earlier migration, an older Crustly build refuses to open a database on
which a newer migration has run (sqlx reports the applied version as
missing). To go back to an older build after running this one, keep a copy of
the database from before the upgrade (`[database] path`, or `CRUSTLY_DB_PATH`), or
use a fresh `CRUSTLY_DB_PATH`.
