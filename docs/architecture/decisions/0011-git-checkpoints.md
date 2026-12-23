# ADR 0011: Git checkpoints in private refs, read through libgit2

- **Status:** Accepted
- **Date:** 2026-12-23
- **Related:** `docs/git-checkpoints.md` (the specification), ADR 0010.

## Context

Crustly edits a working tree the user edits too. Undo must restore exactly
what was there, uncommitted and untracked files included, without overwriting
the user's work, and a commit must hold Crustly's changes only.

## Decision

- **A checkpoint is a set of commits under `refs/crustly/<id>/`** (D1 of the
  specification), with trees built in an in-memory index and raw file bytes as
  blobs. `git stash` would touch the user's index and working tree, commits on
  their branch would show in its history, and copies outside git would need
  their own storage and clean-up.
- **The repository is read through `git2`** (D4), which runs no hook, no
  filter program and no `core.fsmonitor`. A cloned repository can name any
  program in those. The `git` program is started in one place, for the final
  commit, where the user's hooks and signing are wanted.
- **Ownership comes from recording, not from a diff.** Each call's paths are
  read before and after. What a shell command changed is only *observed*: it
  may be the user's, so undo does not select it by default.
- **A destructive git operation has its own authorization**, bound to a
  fingerprint of what it would lose. Neither a mode, an allowlist nor an
  approved plan gives it.
- **SQLite holds relations, git holds content.**

## Consequences

- Undo works on files only; `HEAD` and the index stay as they are.
- `git log --all` and `git push --mirror` see the private refs.
- Files stored through an external filter (Git LFS) cannot be restored when
  they were clean before a shell command, and are reported as such.
- `crustly` must look at its own name before anything else in `main`.
- Deleting `.git` deletes the checkpoints.
