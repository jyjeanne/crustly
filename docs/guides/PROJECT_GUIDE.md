# Project guide and repo map

Two commands help the model, and you, find the way in a project:

- `/init` writes how to build, test and work here to `AGENTS.md`.
- `/map` outlines the code that matters.

The same is available outside the chat as `crustly project init`,
`crustly project map`, `crustly project status` and `crustly project clean`.
`crustly init`, without `project`, is something else: it writes your user
configuration.

## /init

Crustly reads manifests, task files, CI workflows and the layout of the
repository, then shows what it found:

```
● build  cargo build --locked   .github/workflows/ci.yml:31
~ test   cargo test             Cargo.toml
```

| Mark | Meaning |
|---|---|
| ✔ | Crustly ran it and it succeeded, and nothing it depends on changed since |
| ● | Stated in a manifest, a task file or a CI workflow |
| ○ | Stated in the README or CONTRIBUTING, or by you |
| ~ | Usual for this kind of project, stated nowhere |
| ⚠ | Written by a model: check it |

In the review, `Space` accepts or declines, `e` edits a value or answers a
question, `w` writes the files, and `Esc` quits without writing.

It writes two files, both meant to be committed:

- **`.crustly/project.json`**: the facts, with their sources.
- **`AGENTS.md`**: one block between `<!-- crustly:begin … -->` and
  `<!-- crustly:end -->`. The rest of the file is yours and is not changed.
  If you edit the block by hand, `/init` asks before it replaces it.

Previous versions are kept in `.crustly/backups/`.

### What is sent to a model

Only the descriptions of components need one. Their paths, type names and
signatures are sent, never file contents. A description you have is not
asked again. `--no-llm` makes no call at all.

### Options

| Option | |
|---|---|
| `--dry-run`, `--diff` | Show the result, or the changes. Write nothing |
| `--check` | Exit 1 when the files are out of date, for CI. Write nothing |
| `--yes` | No review. Model-written descriptions are left out, unless `--accept-inferred` |
| `--no-llm` | No model call |
| `--verify-commands` | Run the commands found, asking for each. **They are not isolated.** Command line only |
| `--include`, `--exclude` | Limit the analysis |
| `--refresh` | Read everything again and ask for new descriptions. The ones you have stay until a new one replaces them |

A CI step that keeps the guide up to date:

```yaml
- run: crustly project init --check
```

New functions do not make the check fail; a changed build command does. When
`output` leaves `project.json` out, the block is compared with what a new run
would write, except for new components and their descriptions.

## /map

`/map` shows the most used types and functions. `/map src/db Store` ranks
around a path and a name. The model has the same outline as the `repo_map`
tool, on the full tool profile.

Languages: Rust, Python, TypeScript and JavaScript, Java, Go. Nothing is sent
anywhere to build it. Test code is left out unless you ask for it with
`--include-tests`. `--explain` shows why each entry was chosen.

Links between names are guesses from the source text, good enough to rank but
not a call graph.

The index is in `.crustly/cache/`. It is not committed, and
`crustly project clean` deletes it.

## Configuration

See `[project_init]` and `[repo_map]` in `config.toml.example`. In a
repository's own configuration these can only be made stricter: a repository
you just cloned cannot raise the limits.

`[repo_map] in_prompt = true` also puts an outline in the system prompt of
every session. It is off by default because it costs tokens in every request
and its benefit has not been measured yet.
