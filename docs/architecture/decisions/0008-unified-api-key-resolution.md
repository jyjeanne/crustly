# ADR 0008: Unified API key resolution

- **Status:** Accepted
- **Date:** 2026-12-19
- **Related:** ADR 0007 (named OpenAI-compatible endpoints), review item E-01 in
  `docs/development/STRATA_SPEC_V1.5_REVIEW.md`

## Context

Before this decision, three rules lived side by side:

- **Built-in providers** (Anthropic, OpenAI, Gemini, Azure, Qwen/DashScope)
  read their environment variable, which overrode `api_key` from the config
  files. The OS keyring was never read: `ProviderSecrets::load_with_fallback`
  had no caller, so a key stored with `crustly keyring set anthropic …` was
  never sent.
- **Named OpenAI-compatible instances** (ADR 0007) read the keyring first,
  then the environment, then the file.
- **The README** said "keyring first, then environment variables", which was
  true of neither.

`crustly keyring list` printed the first and last four characters of every
stored key.

## Decision

Every provider that takes an API key, built-in or named instance, resolves it
with one function, `config::credentials::resolve`, in this order:

1. **Environment variable.** Built-ins: `ANTHROPIC_API_KEY`, `OPENAI_API_KEY`,
   `GEMINI_API_KEY`, `AZURE_OPENAI_KEY`, `DASHSCOPE_API_KEY`. Instances:
   `api_key_env`, default `<NAME>_API_KEY`.
2. **OS keyring entry** `<provider>_api_key` in service `crustly`: what
   `crustly keyring set <provider> KEY` writes (`anthropic_api_key`, …,
   `azure_api_key`, `qwen_api_key`, `strata_api_key`).
3. **`api_key`** in the provider's config section (`config.toml` layers).

Rules that go with it:

- A blank value (empty or whitespace only) counts as absent at every level,
  so `export OPENAI_API_KEY=` falls through to the keyring instead of sending
  an empty bearer token. Values are trimmed.
- The keyring is not read when the environment answers.
- A key from the environment or the keyring enables a built-in provider that
  has no config section, as an environment variable always did. A section
  with `enabled = false` stays disabled.
- `CRUSTLY_NO_KEYRING=1` skips step 2 (CI, containers, machines without a
  credential store).
- Built-in keys are resolved once, when the config is loaded; where each came
  from is kept in `providers.key_sources` (never serialized, never holds a
  key). Instance keys are resolved when the provider is built, by the same
  function.
- Keys never reach logs or diagnostic output. Resolution logs the provider and
  the source only (debug level), plus one info line when a keyring entry takes
  precedence over a key in the config file. `ResolvedKey`'s `Debug` is
  redacted. `crustly keyring list` shows whether an entry is stored and which
  source is in use, no characters of the key. `crustly openai-compatible
  doctor` names the source and redacts server messages that echo the key.
  Only two commands print a key, on explicit request: `crustly keyring get`
  and `crustly config --show-secrets`.

The environment stays on top so a one-off override (`OPENAI_API_KEY=… crustly
run …`, a CI secret) keeps working. The keyring sits above the file because a
key stored there was put there deliberately and is the safer copy.

## Consequences

- **Behaviour change for existing installations.** A machine that has a key
  in the keyring for a built-in provider and no environment variable for it
  now sends the keyring key:
  - instead of `api_key` from `config.toml`, when both exist;
  - at all, when the provider had no other key (the provider becomes
    available, and with no `[providers] primary` may become the main one by
    the usual priority order).
  Check with `crustly keyring list`; remove an unwanted entry with
  `crustly keyring delete <provider>`.
- **Named instances**: the environment variable now wins over the keyring
  (it was the other way round in the first version of ADR 0007).
- An environment variable set to an empty string no longer counts as a key.
- Azure's keyring entry is `azure_api_key` (what `keyring set azure` always
  wrote); the unused `ProviderSecrets` helper used `azure_openai_key`.
- Config loading touches the OS credential store once per built-in provider
  without an environment key. On a machine without one the lookup fails fast
  and is treated as "no entry"; `CRUSTLY_NO_KEYRING=1` avoids it entirely.
- Out of scope: the embeddings key of `[memory.embeddings]` (environment
  variable only) and AWS credentials (SDK default chain).
