# Architect / Editor

`/architect` has one model design a change and another one, or the same,
apply it. You review the design in between. It suits changes that touch
several files; for a small edit, asking in the chat is quicker.

Crustly has not measured whether two models do better than one. The feature
is opt-in, and ordinary requests are unaffected.

## In the TUI

1. **Ask.** `/architect Support several inference providers`. The architect
   reads the project and never edits it. It does not see your conversation:
   put everything it needs in the request. After a discussion in
   [Ask](ASK_CODE_GUIDE.md), `/architect --from-chat` gives it a brief of that
   discussion instead.
2. **Review.** The proposal opens, or a message says it is ready if you are
   typing. `Ctrl+P` or `/architect` alone opens it again.

   | Key | Action |
   |---|---|
   | `y` | Approve and apply; or continue a proposal that stopped |
   | `n` | Reject |
   | `e` | Request changes: type them after `/architect --revise` |
   | `Esc` | Close; the proposal keeps waiting |

   These letters decide only after half a second without typing. `Ctrl+A`,
   `Ctrl+R` and `Tab` still work in this version.

   Look at "These files can run code later or change permissions": it lists files such as `build.rs` or `.github/`.
3. **Apply.** The editor works through the steps in order. `Esc` cancels. When
   the last step is done, Crustly runs the project's check itself
   (`[verification]`; with `enabled = false`, none) and gives the editor one round to correct a failure.
4. **Report.** Files changed, files left as they were, changes outside the
   proposal, denied calls, the check's result, cost per role. The acceptance
   criteria are listed for you to verify: Crustly never ticks them itself.

## What approving allows

Approving allows changes to the files the proposal names, with the operation
it names. Everything else asks, in every Auto Mode, `FullAuto` included:

- a file outside the proposal;
- a deletion, planned or not, an edit that empties a file, and destructive
  commands such as `git clean` or `git checkout <name>` (which restores a file
  if the name is one), even when `allow_bash` lists the program.

The prompt says why it asks. `A` allows that one call. `R` stops the editor
and lets you revise the proposal; edits already made stay on disk.

`[security] deny_tools` and `deny_paths` are checked first, and no approval
overrides them. `.git/` and `.crustly/` cannot be part of a proposal.

**If files changed since the proposal**, Crustly lists them and asks again:
`e` has the proposal revised, `g` applies it to the files as they are, and `y`
does nothing.

**If Crustly stopped in the middle**, it says so when you open the session.
`/architect`, then `y`, continues from the first unfinished step.

## On the command line

```bash
crustly architect "Support several inference providers"   # never edits
crustly architect show <id> [--format json]
crustly architect apply <id> [--allow-stale] [--auto-approve] [--trust-verification]
```

Running `apply` is your approval. Nobody can answer a prompt there, so what
would ask is refused: files outside the proposal and destructive operations,
planned deletions included. The check runs only if `security.allow_bash`
trusts its command, or with `--auto-approve`, which allows other commands but
not the two kinds above.

| Exit code | Meaning |
|---|---|
| 0 | Proposal created, or applied; the check passed or none is configured |
| 1 | Error, no proposal, or a step failed |
| 3 | Applied, but the check failed or could not run |

## Models

With no configuration, both roles use the active model.

```toml
[architect]
max_fix_rounds = 1        # corrections after a failed check; 0 = none

[subagents.profiles.architect]
provider = "anthropic"    # default: the active provider
model    = "<reasoning model>"

[subagents.profiles.editor]
provider = "ollama"
model    = "<coding model>"
```

- Without a `model`, a role on the active provider uses the `[router]`'s
  `powerful` (architect) or `balanced` (editor) model when routing is on.
- **On one GPU, or with in-process llama.cpp, use one model for both roles**:
  two would be loaded in turn.
- If your main provider is local and a role's is not, Crustly warns at startup:
  project code then leaves your machine.
- A role's `provider` is read from your own configuration only; one in a
  repository's configuration is ignored with a warning.
- The architect stays read-only whatever its profile says.

Design and reasons: [specification](../architect-editor.md),
[ADR 0010](../architecture/decisions/0010-architect-editor-extends-plan-mode.md).
