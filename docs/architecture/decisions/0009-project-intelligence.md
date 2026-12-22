# ADR 0009: Project profile and repo map, analysed in-process with tree-sitter

- **Status:** Accepted
- **Date:** 2026-12-22
- **Related:** `docs/project-intelligence.md` (the specification), ADR 0006.
  Narrows decision D13 of `docs/improve-memory.md`.

## Context

Crustly read project notes but did not write them, and a model had to find
its way in a repository with `grep` and `ls`. D13 left all code analysis to
okf-rs, an optional external program most users do not have.

## Decision

- **Crustly analyses source code itself**, with tree-sitter grammars compiled
  in (`repo-map` feature, on by default; Rust, Python, TypeScript/JavaScript,
  Java, Go). okf-rs stays the source of memory anchors.
- **Two separate things.** `/init` writes a reviewed profile
  (`.crustly/project.json` and one marked block in `AGENTS.md`). The repo map
  is computed on demand from a disposable index in `.crustly/cache/`.
- **Every fact has an evidence level** and its sources. Only `RunProof`, made
  from a real exit status, gives `executed`. Models only describe components.
- **`src/project/` does not know the LLM providers.** The model call is in
  `llm/agent/project_annotator.rs`. `scripts/check-project-layering.sh`
  checks it in CI.
- **Repository configuration can only tighten limits**, because it comes with
  the code being analysed.

## Differences from the specification

- Symbols are extracted by a Rust walk over the syntax tree, not by `.scm`
  query files: qualifiers, scopes and visibility needed code anyway.
- **The base map in the system prompt is off by default**
  (`[repo_map] in_prompt`). §15.3 allows it only once it is measured to help,
  and that has not been done. The `repo_map` tool is on.
- Files the model has read raise the rank of what is around them, but are
  still shown.
- A name with more than 64 definitions keeps only the candidates that an
  import or a qualifier supports.
- `block_max_tokens` belongs in the repository's configuration, since
  `--check` compares blocks.
- In the TUI, `--verify-commands` and restoring an interrupted run need the
  command line.
- Not done: Cursor and Copilot outputs, `focus = "auto"`, skills and hooks
  (phase 5).

## Consequences

- The grammars add C code to the build and size to the binary;
  `--no-default-features` leaves them out, and `/init` then works without
  components from code.
- Links between names are heuristic. The map ranks; it is not a call graph.
