# ADR 0011: Crustly runs the project's checks and gives the verdict

- **Status:** Accepted
- **Date:** 2026-12-23
- **Related:** `docs/verification-engine.md` (the specification), ADR 0004, 0009, 0010.

## Context

After an edit, a middleware asked the *model* to run a check command and
looked for it among the tool calls. The model chose the command, read its
output, and said how it went. A plan's end was announced as a success whatever
state the code was in.

## Decision

- **An engine in `src/verification/`** runs the checks and reads their results.
  It uses neither the LLM layer, the TUI nor the database: who may run a check,
  and who is told of progress, are traits (`scripts/check-project-layering.sh`).
- **One gate** (`llm/agent/service/gate.rs`) at the end of every request that
  changed files: chat, plan task, sub-agent, proposal, headless. It replaces the
  middleware.
- **A command is trusted by its hash**, which covers the scripts it points to.
  Trust is in the database and only a person at a terminal gives it. Neither
  the repository, the model, an approved plan, `FullAuto` nor `--auto-approve`
  does.
- **Correction is off by default** (`auto_correct`), until its benefit is
  measured.
- **The verdict is a value** (`verification::Report`), in the answer, the JSON
  output and the exit code.

## Differences from the specification

The specification was checked against an older commit.

- P1, P2, P4 and P7 were already fixed, and Architect / Editor and the
  authorization context (`RunAuthority`) already existed. This design uses them.
- A proposal's checks are corrected up to `[architect] max_fix_rounds` times,
  whatever `auto_correct` says, as before. `crustly architect apply` keeps its
  exit code 3 for a check that failed or could not run.
- `/verify accept` accepts flagged changes (VER-51) and `/verify restore`,
  `crustly verify restore` put back what a formatter changed outside a request
  (VER-29). The specification asked for both without naming a command.
- A file named inside `sh -c "…"` is part of the command's definition, whatever
  the script does with it. A check that names a source file there asks again
  after each edit of that file. Asking too often is the safe side; naming the
  directory avoids it.
- A continued proposal has no baseline: what fails when the editor goes on can
  come from its own earlier steps.

- When a check, or a script it runs, changes after it was allowed and before it
  runs, it is asked about again. That question can hold up other verifications
  of the same files.

## Consequences

- `crustly run` exits 20 or 21 when the checks fail or are inconclusive.
- A `[verification] command` that needs a shell is not run; it goes to
  `.crustly/verification.toml` as `run = ["sh", "-c", "…"]`.
- A check runs the project's code, also what the model just wrote, with the
  user's rights. Trust is about the command, not a sandbox.
