# ADR 0010: Architect / Editor extends Plan Mode

- **Status:** Accepted
- **Date:** 2026-12-22
- **Related:** `docs/architect-editor.md` (the specification), ADR 0004.

## Context

One model designs a change, another applies it, and the user approves in
between. Crustly already had a plan model with persistence, sub-agents with
their own profiles, and a permission system. What it lacked was a link between
what the user approved and what a tool call may do: the Auto Mode was read in
the approval prompt, which knew nothing of plans.

## Decision

- **A proposal is a `PlanDocument`** with an `architect` part, in the `plans`
  table, and the two roles are sub-agent profiles. No second framework.
- **The approval is a type.** `ApprovedProposal` can only be made from a
  validated proposal and the hash of what the user was shown. The editor
  cannot start without one, and a changed field invalidates it.
- **Every tool call passes one gate** (`llm/agent/authorization.rs`), which
  takes the authority of the run: chat, an approved plan, or a proposal. Each
  has its own branch, so one cannot change how another asks. The approval
  prompt no longer decides anything.
- **The scope is frozen at approval.** It is read from what was approved, not
  from the plan file or the database, which a model can cause to be written.
- **Crustly judges the outcome** from tool records and runs the check itself.
  A model's "done" counts for nothing.

## Consequences

- `auto_plan` could be given its documented meaning (ADR 0004, amendment).
- `FullAuto` does not switch off a proposal's scope.
- `PlanStatus::Failed` is new: an older Crustly cannot read such a plan.
- The names `architect` and `editor` are reserved among sub-agent profiles;
  the `agent` tool does not offer them.
- The benefit over a single model is not measured (specification §12.1).
