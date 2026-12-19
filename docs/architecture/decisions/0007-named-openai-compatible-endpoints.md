# 0007. Named OpenAI-compatible endpoints in strict mode (Strata)

Status: Proposed

## Context

Strata, a local inference server, exposes the OpenAI Chat Completions API.
The integration spec (v1.5, reviewed in
`docs/development/STRATA_SPEC_V1.5_REVIEW.md`) asks for Strata to be used
through the existing OpenAI-compatible provider, without displacing a cloud
`[providers.openai]`, with no automatic retries, separate timeouts, a strict
reading of stream completion, and interrupted replies stored as incomplete.

Crustly had one OpenAI-compatible slot (`[providers.openai]`), chosen by a
fixed priority order. Its provider retries three times, has a 120-second
total timeout that also cuts long streams, treats any end of stream as
success and turns unparseable tool arguments into `{}`. Changing those
defaults for everyone would change cloud OpenAI behaviour.

Alternatives considered: a dedicated `StrataProvider` (duplicates the
OpenAI wire code; the spec rejects it, ADR-001 there); a runtime registry
separating transport and protocol (premature with one runtime, ADR-004
there); changing `[providers.openai]` in place (breaks existing users).

## Decision

1. `[providers.openai_compatible.<name>]` sections declare named endpoints.
   `[providers] primary = "<name>"` selects the main provider by name; without
   it, the first enabled instance comes before the built-in priority order.
   `[fallback]` and `--model` accept instance names.
2. An instance is served by `OpenAIProvider` in **strict mode**
   (`OpenAIProvider::compatible`): no retries, connect / response-header /
   stream-idle / total timeouts, no redirects, `[DONE]` or a finish reason
   required, protocol errors for malformed events, duplicate ids and bad
   content types, `response_format` dropped when tools are sent. The legacy
   `[providers.openai]` path keeps its policy.
3. Fixes that are bugs for every user apply to both modes: the `/v1` base URL
   form is completed to `/v1/chat/completions`; a key configured with a
   `base_url` is sent; unparseable tool arguments are passed as a JSON string
   so the agent refuses them; streamed `reasoning_content` becomes thinking;
   SSE decoding follows the event-stream rules; no content in logs.
4. `ProviderError::IncompleteResponse` marks an interrupted reply. The agent
   fills in the partial text, stores it with `messages.incomplete = 1` (new
   migration) and excludes such rows from rebuilt context. No tool call of
   the reply runs.
5. `Provider::is_local()` (default `false`) lets the CLI warn when a local
   main provider has a non-local `[fallback]`.
6. `crustly openai-compatible doctor` reports reachability, authentication,
   Host check, health, loaded model, context and an optional inference test.

## Consequences

- Strata and similar servers work without Strata-specific inference code,
  and the cloud OpenAI path behaves as before (apart from the bug fixes).
- The provider trait grows one default method with no lifecycle meaning.
- Older builds cannot open a database migrated by this one (as with every
  migration).
- Strict-mode rules rest on the OpenAI contract, not on a pinned Strata
  release: OQ-05…OQ-10 of the spec remain to be checked on real hardware,
  and may move rules (for example EOF after a finish reason) in either
  direction.
