# Verification Guide

When a request has changed files, Crustly runs the project's checks itself and
writes the verdict under the answer:

```text
✔ Verified: format, clippy · 1 run · 32.4s
```

The verdict comes from the exit codes, not from what the model says.

| Verdict | Meaning | `crustly run`, `crustly verify` exit |
|---|---|---|
| Verified | All selected checks passed | 0 |
| Partial | An optional check did not pass | 0 |
| Not verified | Nothing changed, or no check applies | 0 |
| Failed | A required check failed | 20 |
| Inconclusive | A required check could not run, or a change needs your review | 21 |

## Start

1. `/init` finds the project's commands. `/verify init` proposes
   `.crustly/verification.toml` from them; edit it as you like and commit it.
   Without the file, Crustly uses the commands of `/init`, or else
   `cargo check`, `go build ./...` or `npx tsc --noEmit`.
2. The first time a check would run, Crustly asks: once, always in this
   project, or not now (for the session). A changed command, or a changed script behind it, asks
   again.

**A check runs the project's own code**, build scripts and tests included, also
what the model just wrote, with your rights and with network access. Trust
checks only in projects you trust.

## Commands

| TUI | Command line | |
|---|---|---|
| `/verify [id or kind…]` | `crustly verify [id or kind…] [--json]` | Run checks now, the manual ones too |
| `/verify fix [id or kind…]` | | The same, then have the model correct failures |
| `/verify status` | `crustly verify status [--json]` | The last verdict, and each check with its source and trust |
| `/verify trust`, `trust withdraw` | `crustly verify trust [--withdraw]` | Trust the checks here, or none any more |
| `/verify init` | `crustly verify init [--yes]` | Propose `verification.toml` |
| `/verify accept` | | Accept changes flagged for review |
| `/verify restore` | `crustly verify restore` | Put back what a formatter changed outside the request. A file changed since is left alone, and its earlier content stays in `.crustly/cache/` |

Without a terminal nobody can be asked: `crustly run`, `auto-plan`, `verify` and
`architect apply` run trusted checks only. `--trust-verification` trusts them
for that run; `--auto-approve` does not.

## `.crustly/verification.toml`

```toml
version = 1

[[check]]
id = "format"
kind = "format"
run = ["cargo", "fmt", "--all", "--", "--check", "-l"]
fix = ["cargo", "fmt", "--all"]
parser = "file-list"
files = ["**/*.rs"]

[[check]]
id = "clippy"
kind = "lint"
run = ["cargo", "clippy", "--message-format=json", "--", "-D", "warnings"]
parser = "cargo-json"

[[check]]
id = "tests"
kind = "test"
run = ["cargo", "test"]
parser = "cargo-test"
auto = false
```

| Key | Default | |
|---|---|---|
| `id`, `kind` | required | Kinds, in the order they run: `format`, `lint`, `typecheck`, `build`, `test`, `custom` |
| `run` | required | Program and arguments, without a shell. For one: `["sh", "-c", "…"]` |
| `fix` | none | For `format`: the command that writes. It runs without the model when all unformatted files are the request's |
| `cwd` | `"."` | Inside the project |
| `files` | all | Globs of the changed files that select the check |
| `auto` | `true`; `false` for `test` and `custom` | After a request, or only with `/verify` |
| `required` | `true` | Whether a failure means Failed |
| `writes` | `[]` | Globs of source files the check may change |
| `parser` | `"raw"` | `file-list`, `cargo-json`, `cargo-test`, `tsc`, `eslint-json`, `pytest`, `junit-xml` |
| `timeout_secs` | `300` | 1 to 3600 |
| `env` | `{}` | Variables to add |

A mistake in the file is reported with its line, and nothing is checked until it
is corrected. The environment variables that hold provider keys are not given to checks, and keys are
removed from their output.

What a command changes is found by comparing the project's files. Files in
directories named `build`, `dist` or `target` are compared when git tracks them,
or tracks others beside them; without git they are not, and the report says so.

## Correction

With `auto_correct = true`, failures go back to the model, which corrects them;
the checks then run again. It ends after `max_corrections`, or as soon as the
model changes nothing, fixes nothing twice in a row, returns to an earlier
state, or you refuse one of its edits. Problems outside the request's files, or
that were there before, are not corrected.

A correction that deletes or ignores a test, silences a rule or changes a
check's configuration is flagged. The verdict is then at best Inconclusive until you have
looked at it: `/verify accept`. The same holds when a correction leaves no check
that can run.

Cancelling while the checks run ends the checks: the answer is kept, with the
verdict Inconclusive. `crustly run` then exits 130.

## Settings

In your `config.toml`:

```toml
[verification]
enabled = true
# command = "cargo check"    # one check, in place of the project's
auto_correct = false
max_corrections = 3          # 0 to 10
max_total_secs = 1800        # all checks of one request
max_feedback_tokens = 2000   # at most 1/8 of the context window
plan_tasks = "fast"          # after each plan task: "off", "fast", "full"
baseline = "cached"          # "eager": also run the checks before the first edit
```

A repository's own configuration can only lower the three limits. Its `command`
needs your trust like any other check.

**Plans.** `fast` runs format, lint and type checks after each task; a failure
stops the plan. For plans whose middle steps leave the code broken, set
`plan_tasks = "off"`. All automatic checks run at the end, and a plan whose checks fail
is not completed. After a restart, or a task that was cancelled, the plan's own
files are not known: all automatic checks run, and nothing is corrected.

Design and reasons: [specification](../verification-engine.md),
[ADR 0011](../architecture/decisions/0011-verification-engine.md).
