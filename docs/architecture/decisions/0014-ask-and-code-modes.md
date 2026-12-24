# ADR 0014: Ask and Code modes, and a read-only that holds

- **Status:** Accepted
- **Date:** 2026-12-23
- **Related:** `docs/ask-code-modes.md` (the specification), ADR 0004, ADR 0010.

## Context

Users wanted to investigate and discuss without anything changing. Crustly had
a read-only switch for Plan view and some sub-agents, but each tool decided for
itself whether to honour it, and several did not. The shell filters behind it
let through `git branch -D`, `git diff --output=…` and `cargo test`.

## Decision

- **Ask is a property of the request**, `RequestOptions::mode`, not a second
  agent. It is an ordinary request that is read-only and has its own tools,
  prompt and limit.
- **Read-only refuses by default.** `Tool::is_read_only` returns `false` unless
  a tool says otherwise, and capabilities play no part. The check runs twice:
  before anything else in a tool round, and in `ToolRegistry::execute`. No Auto
  Mode, approval, allowlist or setting is consulted before it.
- **A read-only request has no shell.** The filters no longer permit
  anything: programs named in a repository's Git configuration make even
  `git status` unsafe. `git_inspect` (libgit2, no process) and
  `read_diagnostics` (the last report of the verification engine, ADR 0011)
  replace it. The filter of `bash` remains to tell which commands need no
  checkpoint (ADR 0012).
- **No network in Ask, and no setting for it.** An MCP tool runs only if the
  user listed it by name, and then asks each time.
- **Only a typed command starts an implementation.** `/code` changes the mode
  and grants nothing. `/architect --from-chat` gives the architect a bounded
  brief, which becomes the proposal's request and so is reviewed and hashed.

## Alternatives

- *A better command filter:* every program would need its own rules, and `cargo
  check` runs build scripts in any case.
- *Trusting MCP's `readOnlyHint`:* the server writes it about itself.
- *Recognising "go ahead":* a word list per language, and a wrong guess edits
  files.

## Consequences

- Plan view and read-only sub-agents lose their shell. The `reviewer` profile
  uses `git_inspect`; a profile with `read_only = true` that lists `bash` gets a
  warning.
- A new tool is refused in read-only requests until it declares itself.
- Ask and Code send different tools, so a change of mode makes a local server
  process the start of the prompt again.
- `sessions` and `messages` have a `chat_mode` column. An unknown value is read
  as Ask.
- Not measured: how well small models answer in Ask or summarise a discussion
  (specification §9.2).
