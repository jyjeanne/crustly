# Git: checkpoints, undo and commits

In a git repository, Crustly records what it changes. You can take a task back,
or commit it, without touching your own work. Outside a git repository Crustly
works as usual, without undo. The specification is
[git-checkpoints.md](../git-checkpoints.md).

## Commands

| TUI | Command line | Effect |
|---|---|---|
| `/git` | `crustly git status` | Crustly's uncommitted changes, yours, the last checkpoint |
| `/git diff` | `crustly git diff` | The diff of Crustly's changes only |
| `/git checkpoint [label]` | | A checkpoint now |
| `/git checkpoints` | `crustly git checkpoints` | The list |
| `/git undo [id]` | `crustly git undo [id] --yes` | Take back the last task, or everything since a checkpoint |
| `/git commit` | `crustly git commit --yes` | Commit Crustly's changes |
| `/git commit --preview` | `crustly git commit --preview` | Show the message and the files only |
| `/git revert <commit>` | | Take back a commit made through Crustly |

On the command line, `undo` and `commit` only show what they would do without
`--yes`. Exit codes: 0 done, 1 error, 2 refused or conflict, 3 nothing to do.
`--json` works with `status`, `checkpoints` and `commit --preview`.

## Undo

A checkpoint is taken before the first change of a request. A plan or an
Architect proposal has one for all its steps. A request that changes nothing
has none.

`/git undo` lists what it will do and waits for Enter. A file is restored only
if it still holds what Crustly left in it:

- **You edited it since:** it is a conflict and is kept. `p` (`--partial`)
  restores the others.
- **It changed while a command ran:** it may be yours, so it is not selected.
  Select it with Space (`--observed`).
- **You edited it during the task, and a command then changed it:** undo offers
  your version, not selected either.
- **It is committed by now:** use `/git revert`.

Undo changes files only, not your branch or index. Undoing twice redoes. The
model is told, and reads the files again before it edits them.

A command the agent leaves running in the background is followed for one minute
at most; what it changes later is not recorded.

Not in a checkpoint: untracked files over 10 MB, untracked files named like
secrets (`.env`, `*.pem`, ...), ignored files and submodules.
`/git checkpoints` marks one as partial when something is missing. Checkpoints
are kept for 14 days, 50 per working tree.

## Commits

`/git commit` opens a review with the files, the message and what to know
before saying yes. Space selects a file, `d` shows its diff, `e` edits the
message, `r` asks for another.

- Files that also hold your edits, or that you staged, are left out unless you
  select them. What you staged besides stays staged.
- Files named like secrets (`.env`, `*.pem`, ...) are left out in the same way.
- Your hooks and signing run. If one fails, nothing is committed and nothing
  is changed.
- If a file, `HEAD`, a hook or the message changed since the review, you see
  it again instead.
- A line that is certainly an API key stops the commit. The model that writes
  the message sees neither these lines nor your conversation. It is the
  `[router] fast` model when the router is on, on the provider you use.

`[git.commit] mode` sets what happens after a task: `manual` nothing, `offer`
(default) one line. `auto` commits without asking, but only when the project's
[checks](VERIFICATION_GUIDE.md) passed on the files as they are, and nothing
else speaks against it; otherwise it offers and says why.

## Git commands of the agent

A git command that can lose work asks every time, in every mode, and the prompt
says what would be lost. A checkpoint is taken first, and a deleted branch can
be recovered from it: `git branch <name> refs/crustly/<id>/tips/<n>`. When
nobody can answer, it is refused. Forced pushes are refused, and so is a
push whose target the shell fills in (`git push origin "$REF"`); to be asked
instead, set `[git.safety] forced_push = "ask"` in your user configuration.

Scripts cannot run such a command in your repository either: they find Crustly
in the place of `git`. A program that calls git by its full path, or deletes
files itself, is not stopped, nor is an MCP server. If a branch moves without
permission, Crustly says so and how to bring it back.

## Good to know

Checkpoints are refs under `refs/crustly/`. `git push` and `git log` ignore
them, but `git log --all` shows them (`--exclude='refs/crustly/*' --all` does
not) and **`git push --mirror` publishes them**, untracked files included.
`git for-each-ref refs/crustly` lists them.
