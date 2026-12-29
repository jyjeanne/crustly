# Changelog

All notable user-facing changes to Crustly are documented here, newest first.
For the forward-looking plan, see [ROADMAP.md](ROADMAP.md).

---

### v0.6.1 — Your Configuration File Is Read, Portable Linux Binaries & Ollama on Windows

Crustly reads the configuration file the guides told you to write, and says so when a setting in it is not used. The Linux binaries start on older distributions, and the Windows binary includes the native Ollama provider.

#### ⚠️ Before You Upgrade
- **HTTPS connections now use rustls** instead of the system's TLS library (OpenSSL, Schannel or Secure Transport). Certificates are still checked against the system's store, one a company proxy added included. rustls refuses servers limited to TLS 1.1 or older. If a connection that worked in 0.6.0 fails, please open an issue.
- **There are no macOS binaries any more.** On a Mac, [compile Crustly](README.md#1-install) with `cargo install crustly --features ollama` or from source. Crustly is no longer built or tested on macOS before a release.

#### Install
- **The Linux binaries start on older distributions**: they need glibc 2.28 instead of 2.38, and no OpenSSL. Debian 12, Ubuntu 22.04 and RHEL 8 and 9 now work.
- **The Windows binary includes the native Ollama provider**: `Ctrl+D` downloads a model and `Ctrl+W` switches to another, as on Linux and macOS.
- **Each release has a `SHA256SUMS` file and build provenance.** The [security policy](SECURITY.md#check-a-download) shows how to check a download.
- The archives also hold the license and the README. Their names have not changed.
- The [README](README.md#1-install) has one install command for each system with a binary.

#### Configuration
- **A provider written in `crustly.toml` in your configuration directory is now read** ([#154](https://github.com/jyjeanne/crustly/issues/154)). The guides gave that name, but only `config.toml` was read, so Crustly answered "No provider configured" as if an environment variable were required. `config.toml` stays the documented name and wins when both exist; Crustly then says that the other one is not read. On macOS, `~/.config/crustly/` is read too.
- **A setting Crustly does not know is reported**, with its file and, for a provider, the name that was probably meant. It was dropped without a word, so `[providers.lmstudio]` or `endpoint` in `[providers.openai]` ended in "No provider configured" as if the file had not been read ([#154](https://github.com/jyjeanne/crustly/issues/154)).
- **`crustly config` lists the files it read and every configured provider**, named OpenAI-compatible endpoints, Ollama, Gemini, Azure, Qwen and llama.cpp included.
- **"No provider configured" and `crustly init` name the file to edit** and show a local server, which needs no key and no environment variable.
- **`crustly run` no longer prints a link to a paid pricing service** for a model without a known price, such as a local one. It came from a dependency, now pinned to a version without it.

#### Architect / Editor
- **`/architect` and `Ctrl+P` always open the revised proposal.** After `/architect --revise`, they could open the proposal it replaced.

---

### v0.6.0 — A New Terminal Interface, Ask & Code, Verified Changes, Git Undo & Long-Term Memory

Crustly shows what it does as it does it, in an interface made for it. It can discuss without touching anything, design a change before applying it, check the result with your project's own checks, and take a task back. It remembers facts and preferences across sessions, reads screenshots, talks to any number of named OpenAI-compatible servers next to a cloud provider, and keeps requests inside the context window.

#### ⚠️ Before You Upgrade
- **Keys in the OS keyring are now used**, after the environment variable and before `api_key` in `config.toml`. This can change which key is sent, or which provider is the main one. `crustly keyring list` shows the source of each. Details under "One Order for API Keys".
- **An OpenAI key from the environment or the keyring is no longer sent over plain HTTP to another machine.** Write `api_key` in `[providers.openai]` to send one to a LAN server.
- **The default Anthropic model is now `claude-sonnet-5-6`**; the old default is retired and no longer answers. If `default_model` in your config names a `claude-3-*` model, change it. Details under "Current Claude Models".
- **Config files are merged key by key.** A project `.crustly/config.toml` no longer hides the user config; settings it used to mask now apply.
- **`ls` with `recursive` stops at 3 levels** by default, and `ls` returns at most 500 entries.
- **`OLLAMA_HOST` takes the short forms Ollama takes**, such as `127.0.0.1:11435`, `ollama-box` or `::1`. Without `http://`, the default server was used instead, without a word. An address that cannot be read now stops Crustly at startup with an error.
- **Building from source needs Rust 1.101.**
- The database is migrated at first start. Back up the database file first if you may want to go back to 0.5.3.
- **Plan view and read-only sub-agents have no shell any more.** Commands such as `git status` or `cargo test` used to run there; some that passed the filter could change files. `reviewer` now uses the new `git_inspect` tool. A profile of yours with `read_only = true` that lists `bash` gets a warning and no shell. MCP tools, `http_request` and `plan` are refused there too.
- **`/ask`, `/code`, `/mode` and `/chat-mode` are now commands.** A skill of yours with one of these names can no longer be started with a slash; rename it.
- **`AutoPlan` asks less for planned files.** Once you approve a plan, changes to the files it lists run without asking. Without an approved plan, or for other files, writes ask as before.
- **`AutoPlan` asks more for network calls.** MCP tools and `http_request` used to run without asking; they now ask.
- **`auto_plan`, `full_auto` and the `provider` of the `architect` and `editor` profiles are ignored in a repository's own configuration**, with a warning. Set them in your user configuration.
- **`[security]` in a repository's own configuration can only be stricter.** Its `allow_bash` is ignored, with a warning, unless it only narrows yours; its `deny_paths` and `deny_tools` are added to yours instead of replacing them. If you trust commands in a project's `.crustly/config.toml` or `crustly.toml`, move them to your user configuration.
- **`[[mcp.servers]]` and `[memory.code_knowledge] command` in a repository's own configuration are ignored**, with a warning: opening Crustly in a cloned repository started whatever program they named. Move the servers you use to your user configuration.
- **Server addresses in a repository's own configuration are ignored unless they are on this machine**, with a warning: a cloned repository could have your API key and your code sent to its own server. This covers `base_url`, `endpoint` and `host` under `[providers]`, and `[memory.embeddings] base_url`. Move the address of a shared or company server, one on your local network included, to your user configuration.
- **`architect` and `editor` are reserved sub-agent profile names.** A profile you gave one of these names now configures that role.
- **`deny_paths` also matches other spellings of a denied path**, so it can refuse calls it used to miss.
- An older Crustly cannot read a plan with the new status `Failed`.
- **Git commands that can lose work now ask every time**, in `FullAuto`, with `allow_bash = ["git"]` and in an approved plan too, and are refused when nobody can answer (`crustly run`, sub-agents in the background). This covers `reset`, `clean`, `restore`, `rebase`, `commit --amend`, `branch -D`, `push` and others. **Forced pushes are refused**; `[git.safety] forced_push = "ask"` in your user configuration allows them one by one.
- **`crustly run` and `crustly auto-plan` exit 20 when the project's checks fail and 21 when they are inconclusive**, for example because nobody trusted them. Pass `--trust-verification` to run them in CI, or set `[verification] enabled = false` to keep the old exit codes. Progress and warnings now go to stderr.
- **`[verification] command` runs without a shell.** A command with `&&`, `|`, `$` or `*` is not used; write it in `.crustly/verification.toml` as `run = ["sh", "-c", "…"]`.
- **`[verification]` in a repository's own configuration can only lower limits.** Its `command` runs only once you trust it.

#### Git: Checkpoints, Undo & Commits

- **`/git undo` takes back what the last task changed**, and `/git undo <id>` everything since a checkpoint. A file you edited since is never overwritten. Undoing twice redoes.
- **A checkpoint is taken before a task's first change**, uncommitted and untracked files included. It is a private ref: your branch, index and stash are not touched.
- **`/git commit` commits Crustly's changes only**, with a message the model writes and you can edit. Files that also hold your edits are left out unless you add them, what you staged stays staged, your hooks run, and lines that look like API keys are refused. `/git revert <commit>` takes such a commit back.
- `/git`, `/git diff`, `/git checkpoint`, `/git checkpoints`, and `crustly git status|diff|checkpoints|undo|commit` for scripts.
- The confirmation of a destructive git command says what would be lost. Scripts the agent starts cannot run one in your repository without you.

See the [guide](docs/guides/GIT_GUIDE.md).

#### Verification

- **After a request changed files, Crustly runs the project's checks itself** and writes the verdict under the answer: Verified, Partial, Failed or Inconclusive. Before, it asked the model to do so and believed it.
- **`.crustly/verification.toml`** lists the checks; `/verify init` proposes one from what `/init` found. Each command asks for your trust once, and again when it or the script behind it changes.
- **`/verify` and `crustly verify`** run checks on demand; `/verify fix` has the model correct what they report.
- **`auto_correct = true`** does that after every request, within limits, and flags corrections that weaken tests or rules. Off by default.
- A plan task whose checks fail stops the plan, and a plan is completed only if its checks do not fail at the end.
- `crustly run --format json` has a `verification` object.

See the [guide](docs/guides/VERIFICATION_GUIDE.md).

#### Ask and Code

- **`/ask` answers without being able to change anything**: no edits, no shell, no network, whatever the Auto Mode. `/ask <question>` does it for one message, `/ask` alone for the session. `/code` goes back. The status bar and the input show the mode, and the session remembers it.
- **`/code <what to do>` implements what was discussed**, with the usual approvals. The answer you agreed on stays in the context, and files are read again from disk.
- **`/architect --from-chat`** gives the architect a brief of the discussion, which you review with the proposal.
- `crustly --mode ask`, `crustly run --mode ask "<question>"`, `[agent] default_mode` and `[agent.ask] max_tool_rounds`.
- New read-only tools in Ask: `git_inspect` reads Git without starting a program, and `read_diagnostics` shows what the project's checks last found.
- `read_only_tools` in `[[mcp.servers]]` names the MCP tools you allow in read-only requests. They ask before each call. This rests on your word: Crustly cannot check what a server does.

See the [guide](docs/guides/ASK_CODE_GUIDE.md).

#### Images & Visual Debugging

- **Attach screenshots to a message**: `/attach`, `/paste`, `Ctrl+V`, the `@` picker, or `crustly run --image`. `/attach` alone lists them, with a preview.
- **Images stay local unless you allow it.** `[privacy] allow_images = true`, in your own configuration, lets them go to remote providers.
- **Only a model that reads images gets them.** Crustly detects it, or asks once per session. A refused message comes back whole. `crustly openai-compatible doctor <name> --vision` tests a server.
- **`/visual-debug`** analyzes, diagnoses, fixes or compares screenshots. Only `fix` can change files, with the usual approvals.
- Images of a conversation survive a restart, and are deleted with it.

See the [guide](docs/guides/IMAGES_GUIDE.md).

#### A More Reliable Terminal Interface

- **Permission requests can no longer be missed or given by accident.** They queue up, stay visible over any screen, and answering one leaves the screen as it was. Letters answer only after half a second without typing; `Esc` denies at once. A command too long for the card is shown in full before it can be approved, and hidden characters are written out.
- **The chat stays where you scrolled** while a reply comes in; `Ctrl+End` returns to the newest output. What the model wrote between its tool calls stays on screen after the reply.
- **Changed keys:** `Ctrl+K` deletes the session's messages on the second press, in the chat only. `Alt+T` or `/thinking` replaces `t`, so a message can start with that letter. `F1` also opens help.
- Lists and plans scroll to their last row, whatever wraps. In the download dialog, `Enter` pulls the highlighted model, and `Esc` asks before stopping a download.
- A stopped Ollama is reported with its address, not as an empty list. The end of a download or a model switch no longer changes the screen.
- `Esc` stops the reply of the session on screen when several are running.
- Ferris is now drawn in red pixels.

#### A New Look for the Terminal Interface

- **The help uses the room there is**: up to four columns of keys, a space between the groups and the descriptions in line. Small terminals keep every key on one screen.
- On Windows, the input and the help name `Shift+Enter` for a new line. They named `Alt+Enter`, which makes Windows Terminal full screen.
- **One header row and one status row** replace the frames: model, context gauge and mode are visible from 40 columns. The colours follow what the terminal can show, and `NO_COLOR`. The details drawer opens by itself from 110 columns, and with `Ctrl+T` below.
- **Plans and proposals are read entry by entry**, and decided with `y` (approve), `n` (reject) and `e` (ask for changes). A sentence says what will still ask once you approve. When files changed since a proposal, `g` goes on and `y` does nothing. `Ctrl+A`, `Ctrl+R`, `Ctrl+I` and `Tab` still work in this version.
- **Sessions** are grouped by day and can be renamed (`e`), archived (`x`), restored and deleted for good from the archives. `/` filters sessions, skills, MCP servers and memories.
- **Deleting asks the same way everywhere:** the question names the item, `y` confirms, `Enter` no longer does.
- **`F1` lists every key and command**, and `/` searches them. New commands: `/sessions`, `/plan`, `/model`, `/info` and `/clear`.
- **`Shift+Tab` no longer passes through `FullAuto`:** it goes from `Interactive` to `AutoPlan` and back, and a second press within 2 seconds enters `FullAuto`.
- **Other changed keys:** `Ctrl+H` opens help only where the terminal tells it from `Ctrl+Backspace`; elsewhere it deletes a word. `Ctrl+J` adds a line, `Alt+Z` redoes, and `Tab` in an empty input shows the details.
- A small Ferris above the input shows whether Crustly works, waits for you, is done or failed. A long error can be read in full in the transcript. The mouse wheel no longer browses the input history.

#### See What Crustly Does

- **Each tool call has its row in the chat**, from its start: what it acts on, how long it takes, then its result (`✓ edit src/parser.rs · +6 −3`). A failed one shows the end of its output. Four or more reads and searches in a row take one line. A reopened session shows one line that sums up the tools of each reply.
- **The details of a write are a diff** with line numbers, before you allow it.
- **The drawer lists** the files Crustly's tools changed in the session, its sub-agents and its compactions. The header names the git branch.
- **`Esc` stops the command in progress** at once; it used to wait for its end, and the calls after it could still run.
- Lists in replies keep their numbers and bullets.

#### A More Comfortable Terminal Interface

- **`Enter` during a reply queues your message.** Messages leave one at a time when the reply ends, or after the last task of a plan. `↑` in an empty input takes the last one back, and stopping the reply returns them all to the input.
- **`/` and `@` open menus above the input.** `/` lists commands and skills. `@` finds the project's files by a part of their name, changed files first, without what git ignores; `@../`, `@~/` and `@/` look elsewhere. The path is inserted relative to the project. The full-screen file picker is gone.
- **`/settings`** changes the theme, mouse wheel, animations, ASCII symbols, mode at start, tool profile and long-term memory, and keeps the comments of your configuration. It shows which provider has an API key and where it comes from, never the key.
- **A light theme**, and one that uses the terminal's own colours: `[ui] theme`. `mouse = true` scrolls with the wheel, `animations = false` keeps Ferris still, and `ascii = true` draws the interface with ASCII symbols only. A repository's own configuration cannot set `[ui]`.
- **One screen for local models**, with a tab for Ollama (`Ctrl+W`) and one for llama.cpp (`Ctrl+G`). It shows sizes, dates and what the chosen model can do, filters with `/`, and downloads with `n`.
- **Downloads go on in the background** when you leave the screen, and the header shows how far they are. Their end changes neither the screen nor the model in use. The percentage of an Ollama model no longer restarts at each layer.
- **A stopped `.gguf` download can be resumed later**, also after a restart. Crustly writes where it comes from in `<file>.part.json`: only a hash when the address has a query string, nothing when it holds a password. A part that comes from elsewhere is never added to: the screen asks before replacing it, and `crustly llama-cpp pull` stops.
- **A plan whose session you leave pauses after the task in progress.** Come back, and `Ctrl+P` then `y` continues it. Before, an answer in another session could be taken for the end of the plan's task.
- **`/mcp` can connect a server again** with `r`, lists its tools with `Enter` and copies its error with `y`. It shows how many arguments a server has, never their values.
- **`crustly keyring set <provider>` asks for the key** without showing it, or reads it from standard input. Giving the key as an argument still works, but leaves it in the shell's history.

#### Architect / Editor

- **`/architect <request>`** has an architect design a change with read-only tools. You review the proposal (steps, files, open questions, risks, cost), then approve it, reject it or ask for changes. An editor applies it, and Crustly runs the project's check itself and reports what changed.
- **An approval covers the files the proposal names, and nothing else.** Other files, deletions and destructive commands still ask, in `FullAuto` too.
- `crustly architect "<request>"`, `show <id>` and `apply <id>` do the same without the TUI.
- **The architect is told how long a proposal may be**, and the instructions of a step may take 8,000 characters (was 5,000). Local models had good proposals refused for a limit they could not know.
- `provider` in `[subagents.profiles.<name>]` runs a profile on another provider.
- The review of a plan shows the files of each task, and `Tab` requests changes in terminals that cannot send `Ctrl+I`.
- A plan's task fails on what happened, not on words in the reply, and a failed task stops the plan.
- At startup, Crustly no longer reopens a sub-agent's session in place of yours.

See the [guide](docs/guides/ARCHITECT_GUIDE.md).

#### Project Guide & Repo Map

- **`/init` and `crustly project init`** find how a project is built, tested and organised, from its manifests, task files and CI workflows. After a review, they write `.crustly/project.json` and one marked block in `AGENTS.md`; the rest of the file is not touched. Every fact has its source and how sure it is. `--check` tells CI when they are stale, `--no-llm` makes no model call. `crustly init` still writes the user configuration.
- **`/map`, `crustly project map` and the `repo_map` tool** give a ranked outline of the code (Rust, Python, TypeScript/JavaScript, Java, Go) within a token budget, around the files or names given. Computed locally, without a model.
- `crustly project status` and `crustly project clean` show and delete the index.
- New `[project_init]` and `[repo_map]` sections. A repository's own configuration can only make them stricter.
- Started in a subdirectory without notes, Crustly now reads those at the repository root.
- Building from source compiles tree-sitter grammars (C). `--no-default-features` leaves them out.

See the [guide](docs/guides/PROJECT_GUIDE.md).

#### Several Edits to One File

- **A second change to the same file no longer ends the run.** The loop detector compared edits by path only, so two different edits in a row counted as a loop and the second never ran. Only the same edit sent twice in a row is a loop now.
- **Long shell commands are compared in full.** The loop detector looked at the first 100 characters only, so two commands that differ later (`cd … && cargo test a`, then `… b`) counted as a loop.

#### Longer Runs Without Supervision

- **`crustly run` no longer stops a model that works without comment.** After 6 rounds of tool calls without text, the agent was told to answer, whatever `max_tool_rounds` said. That limit now applies to the chat only; `[agent] max_silent_rounds` sets it for both, and `0` removes it.
- **The same shell command may run twice in a row.** The second `make test` ended the run. It is a loop once two runs in a row gave the same output, or at the 10th time in a row when the output keeps changing. A command that was refused is still not tried again.
- **The length of a reply can be set.** It was at most 4,096 tokens, reasoning included on most servers. `[agent] max_reply_tokens` changes it, `[agent.model_reply_tokens]` does for one model, and `0` allows a local model all that is left of the context window.
- **Reasoning no longer counts against the context window.** No provider gets it back, but it was counted as if it were sent, so with a model that reasons at length older messages were summarized too early.
- **`crustly run` says when a limit or the loop guard stopped the agent**, on stderr and as `stopped` in `--format json`. The exit code does not change.

#### PowerShell on Windows

- **On Windows, the agent's shell is PowerShell.** It takes the place of the `bash` tool, on both tool profiles, in the prompts and in sub-agents: PowerShell 7 when it is installed, else Windows PowerShell 5.1. With the core profile the agent only had `bash`, which needs Git for Windows and could start WSL instead. `[tools] shell = "bash"` goes back; a repository cannot change this setting.
- **Rules that name `bash` cover it.** `allow_bash`, `deny_tools = ["bash"]` and the tools of a sub-agent profile apply to PowerShell where it is the shell. `allow_bash` trusts a PowerShell command only when it is one program and plain arguments: anything with `$`, `(`, `{` or an operator still asks. It also does so for the `powershell` tool on other systems.
- **More destructive PowerShell commands are recognised**, such as `cd C:\work\; Remove-Item a` and `gci | % { ri $_ }`.
- **PowerShell results are right:** the exit code of a failed program is kept (it was always 1), accents are UTF-8, and errors have no colour codes.

#### Shell Commands

- **The model sees what a failed command printed.** It was told only "Command exited with code 101", never the compiler's errors.
- **`parse_document` sends the model to `read_file` for source code.** Its error only listed the formats it knows.
- **An Ollama model that is already loaded is shown as warm.** The few milliseconds Ollama always reports counted as a cold start.
- **PowerShell commands behind an assignment are recognized.** `$null = Remove-Item a` and `$out = git reset --hard` ask like the command alone.
- **PowerShell commands may start with `using` or `param`**, and with Windows PowerShell 5.1 a program that succeeds is no longer reported as failed because of `2>&1`.
- PowerShell commands that only read (`git status`, `Get-Content a`) no longer take a checkpoint.
- A model that starts the same background command again and again is stopped at the third time, not the tenth.
- A command stopped at its timeout or cancelled is killed, with every program it started; it went on running in the background. This also holds for `powershell` and `execute_code`.
- Commands no longer read the terminal's input, and a relative `working_dir` starts at the session's directory.
- **`max_silent_rounds` for sub-agent profiles.** A sub-agent that calls tools for 6 rounds without writing any text is still told to answer; `[subagents.profiles.<name>] max_silent_rounds` changes that limit, and `0` removes it.

#### Current Claude Models

- **The default Anthropic model is `claude-sonnet-5-6`** (was `claude-3-5-sonnet-20240620`, retired by Anthropic). The model list shows current models instead of the Claude 3 family.
- **Models that think by default work.** Their streams carry event types Crustly did not know, and the first one ended the reply with a JSON error; unknown ones are now skipped. `temperature` and fixed thinking budgets, which these models reject, are no longer sent to them, and they get 16,000 more output tokens so that thinking does not use up the answer's room.
- **Thinking is not sent back to Claude** in later rounds: compaction rewrites the history, and Anthropic rejects thinking blocks whose history changed.
- **A reply stopped by Anthropic's safety checks is reported as declined**, and none of its tool calls run.
- Every Claude model is still budgeted at 200k tokens, although newer ones accept 1M: the whole history is sent, and billed, every round.

#### Strata: Reply Timings, Doctor Fingerprint, Release Checks

##### ⚠️ Compatibility
- **An OpenAI key from the environment or the keyring is no longer sent over plain HTTP to another machine.** With `[providers.openai] base_url = "http://192.168.1.20:1234/v1"` (or `OPENAI_BASE_URL`), an `OPENAI_API_KEY` exported for other tools used to go to that server in clear text. It is now withheld, with a warning. HTTPS endpoints (OpenRouter, Groq) and servers on this machine still receive it. To send a key to a LAN server over HTTP, write `api_key` in `[providers.openai]`.

##### Fixes from a second review
- After a tool call whose arguments did not parse, the next request failed on Anthropic, Gemini and Ollama (the call was replayed with a string input). It is now replayed with `{}`; the refusal stays in its tool result.
- Memory extraction no longer reads interrupted replies (FR-12).
- `--model` reaches the instance `[providers] primary` selects when it is written `openai_compatible.<name>` or with spaces.
- Text held back as a possible printed tool call is kept when the stream then fails, so it is shown and stored as the partial reply.
- A local Qwen deployment (`base_url` on this machine or the LAN) counts as local: a cloud `[fallback]` is announced (FR-14).

##### Fixes from a knowledge-graph review
- **`[tool_cache]` is applied.** The section was read but never used: tool results were always cached for the built-in times (`read_file` 60 s, `glob`/`grep` 30 s, `web_search` 300 s), and `0` did not turn caching off. The settings now reach the agent and its sub-agents; `config.toml.example` documents them.
- **A crafted `.gguf` file can no longer crash Crustly** while its metadata is read (model picker, `crustly llama-cpp`). Arrays nested inside arrays were decoded recursively with no limit, so a small file could overflow the stack and abort the process. Nesting deeper than 8 levels is now refused like any other malformed file.
- Removed code nothing called: about 40 unused functions (session, plan, file and message helpers, retry presets, the Crabrace helpers `get_all_model_ids`/`is_provider_available`, the unstarted provider auto-update loop) and four source files no module declared (`llm/prompt`, `macros`, `tui/components/chat`, `tui/components/dialogs`).
- Removed the Crabrace client: the provider auto-update module (`config/update.rs`, `ProviderUpdater`), which was never started, the `CrabraceIntegration` wrapper, which nothing called, and the `crabrace` dependency (39 crates fewer in `Cargo.lock`, among them an axum server and a second reqwest/hyper stack). The `[crabrace]` section is still accepted so configs load; none of its settings has an effect, as before.
- **`ls` with `recursive` stops at 3 levels by default.** It used to walk the whole tree, so a project with `node_modules` or `target` produced a listing far larger than the context window. A new `max_depth` input (1–10) changes the limit; directories it does not expand are marked `…` and counted in a note at the end.
- **An `api_key` written in `[providers.openai]` reaches a plain-HTTP LAN `base_url` even when `OPENAI_API_KEY` is also exported.** The environment key took its place and was then withheld, so the request went out with no key and got 401, although the warning said to write exactly that `api_key`.
- When a recursive `ls` stops at the entry limit, it no longer also suggests raising `max_depth`.
- **`ls` returns at most 500 entries**, recursive or not, so one huge directory (a build cache, a dataset) no longer fills the context. A note says the listing was cut and, for a single directory, how many entries were left out.

##### Timings, Metrics and Diagnostics
- **Tokens/s for llama.cpp-style servers.** When an OpenAI-compatible reply carries a `timings` object (llama.cpp server, Strata), its prefill and generation times become the same performance metrics native Ollama reports, streamed or not. Unknown or missing fields are ignored; `usage` still wins for token counts.
- **`crustly openai-compatible doctor --json`** prints the result as a compatibility fingerprint (Crustly version, endpoint, server version from `/props`, model, context, check results; never the key) to attach to a report. The text output gains a `Server version` line.
- **The doctor no longer calls `/health` on a sleeping server or an unloaded model** (shown as "not checked"), in case that request would load it (spec OQ-16).
- **`crustly openai-compatible metrics [name] [--json] [--watch SECONDS]`** reads the server's `/metrics` (JSON or Prometheus): live tokens/s, expert lookups in VRAM (Strata's `hit_rate`, never shown as a cache rate), prompt-prefix cache hit rate, GPU, RAM and VRAM. Unknown values say so. Crustly itself never reads metrics while answering.
- **The doctor shows the chat template's capabilities with their source** (`tools yes (detected)`, `parallel calls unknown`) and warns when the template says it does not support tools; the JSON output adds them with the setup fingerprint (engine version, model, model file name, template hash).
- **Prefill speed and cached prompt tokens** are shown under a reply and in the model panel (with the server-side time to first token) when the server reports them: llama.cpp-style `timings` (`prompt_n`, `cache_n`) and native Ollama. Metrics stored by earlier versions still load.
- **Agentic scenarios** (`tests/strata_agentic_test.rs`): scripted tasks through the real agent loop, tools, approvals and sandbox, repeated N times against a real Strata for a model-quality report (ignored by default). A scripted model checks the harness and that a model trying to escape the project or a refused approval is contained.
- **Prompt-prefix changes are logged** (debug level, sizes and positions only): when a request stops extending the previous one, so a local server re-reads it, the log says where (system prompt, tool list, or history at message *n*). Nothing in the prompt changes. Reply text no longer appears in the agent's debug log (its length does).
- **Real-Strata checks RS-01…RS-14** (`tests/strata_real_test.rs`), ignored unless `CRUSTLY_TEST_STRATA_ENDPOINT` names a server; see `docs/guides/STRATA_GUIDE.md`.

#### Long Replies, Cancelled Replies and Printed Tool Calls

Fixes from the review of the Strata integration spec (`docs/development/STRATA_SPEC_V1.5_REVIEW.md`).

- **Long replies are no longer cut at 120 s** (E-05). OpenAI-compatible, Anthropic, Gemini and Qwen used a client-wide deadline (180 s for Qwen) that also counted the time spent reading a streamed reply, so a long answer stopped mid-sentence however steadily it arrived. A non-streaming request keeps its deadline; a stream must send its headers within it, then fails only after that long without any data.
- **Esc keeps what was shown** (M-17). The text of a reply cancelled mid-stream is stored marked incomplete, with the ⚠ notice, and never sent back to the model, like a reply cut by the server. An interrupted or cancelled reply now also stays on screen at once instead of reappearing only when the session is reloaded.
- **Tool calls printed as text are recovered on OpenAI-compatible servers** (E-07): LM Studio, llama.cpp server, vLLM, Strata, OpenRouter and the like, never api.openai.com or Azure. The same strict rules as native Ollama apply: only a call to an offered tool with explicit arguments, the whole reply or a ```json fenced block; a call the server returned natively always wins.
- **A streamed tool call without an id is kept** (M-11) with the id `call_<n>`; it used to vanish with no result and no notice. A call without a name is still skipped.
- **Unparseable stream events are logged by size, not content**, for Anthropic, Gemini and Qwen too (E-12).

#### One Order for API Keys (Keys Stored in the Keyring Are Now Used)

Every provider now takes its API key from the first of: **environment variable**, **OS keyring**, **`api_key` in `config.toml`** (ADR 0008). Before, keys saved with `crustly keyring set` were never read for Anthropic, OpenAI, Gemini, Azure or Qwen, although the README said they were.

##### ⚠️ Compatibility
- **A key in the keyring is now sent.** If you stored one with `crustly keyring set <provider>` and do not export the provider's environment variable, Crustly now uses the keyring key, in place of `api_key` from `config.toml` when both exist. A provider that had no key except one in the keyring becomes available, and without `[providers] primary` may become the main provider by the usual order. Run `crustly keyring list` to see the source each provider uses; `crustly keyring delete <provider>` removes an unwanted entry.
- **Named instances** (`[providers.openai_compatible.<name>]`): the environment variable now wins over the keyring entry, the other way round from the first version.
- **Empty values are no key.** `export OPENAI_API_KEY=` used to send an empty key; it is now skipped and the keyring or the file is used.
- **Azure's keyring entry** is `azure_api_key`, what `crustly keyring set azure` writes.

##### Also
- `crustly keyring list` no longer prints the first and last four characters of each key; it shows whether an entry is stored and which source is in use, for the built-in providers and every named instance.
- `CRUSTLY_NO_KEYRING=1` skips keyring lookups (CI, containers, machines without a credential store).
- Keys never appear in logs or diagnostics: resolution logs the source only. `crustly keyring get` and `crustly config --show-secrets` still print keys, on explicit request.

#### Strata and Named OpenAI-Compatible Endpoints

Crustly can use [Strata](https://github.com/Niko1221/Strata), or any other OpenAI-compatible server, as a named endpoint next to a cloud OpenAI configuration instead of in its place. Guide: `docs/guides/STRATA_GUIDE.md`; design: ADR 0007; review of the integration spec: `docs/development/STRATA_SPEC_V1.5_REVIEW.md`.

##### What It Does
- **`[providers.openai_compatible.<name>]`.** An endpoint in any of the forms `http://host:port`, `…/v1` or `…/v1/chat/completions`, an optional key (`<NAME>_API_KEY`, then keyring `<name>_api_key`, then the file: see "One Order for API Keys"), a model label, a context window (else discovered from `GET /props` / `GET /v1/models` in the background, else 8,192; a configured value above the reported one is clamped), and connect / response-header / stream-idle / total timeouts.
- **`[providers] primary = "<name>"`** picks the main provider by name. Without it the first enabled instance is the main provider; configurations without one resolve as before. `[fallback]` and `--model` accept instance names.
- **Strict requests.** No automatic retries, no redirects, never a `strata_*` field, no `response_format` with tools. A stream must end with `[DONE]` or a finish reason; malformed events, invalid UTF-8, duplicate tool-call ids and a wrong content type are errors, never a successful reply. Errors keep the server's message (key and paths removed) and explain refused keys, refused `Host` headers and busy (503) servers.
- **Interrupted replies** are kept in the history with a ⚠ notice, stored marked incomplete (new `messages.incomplete` column), never sent back to the model, and none of their tool calls run.
- **`crustly openai-compatible list` / `doctor [name] [--inference]`** check reachability, authentication, the Host check, health, the loaded model and the context size, without loading a model.
- **Local-first warning.** With a local main provider and a cloud `[fallback]`, Crustly warns at start-up and logs when the conversation leaves the machine.

##### Fixes for Every OpenAI-Compatible User
- `OPENAI_BASE_URL="http://localhost:1234/v1"` (the README's form) posted to `/v1` and failed; the `/v1` and host-only forms now reach `/v1/chat/completions`. Other values are unchanged.
- An `api_key` set together with `base_url` was never sent; it is now (OpenRouter, Groq and authenticated servers answered 401).
- Tool arguments that were not valid JSON were replaced by `{}`, which a tool without required arguments accepted; such a call is now refused with the expected arguments.
- Streamed `reasoning_content` was dropped; it is shown as thinking.
- SSE decoding handles `data:` without a space, multi-line events, comments and error events; unparseable chunks are no longer logged with their content.
- Server error bodies that were not `{"error": {"message": …}}` were reported as "Unknown error"; their (sanitized) text is kept.

##### Not Yet Done
Validation against a pinned Strata release.

#### Claimed Edits Are Checked

A small model sometimes reads a file, then answers that it "has been updated" without ever calling an edit tool; gemma4:e2b did so in about a third of a series of one-line edit tasks. When an answer says files were changed (in English or French: "I have updated…", "greet.py has been updated", "j'ai modifié…") and no tool that can change files succeeded during the request, Crustly now sends the answer back once, telling the model the files are unchanged, so it makes the edit or says it did not. It applies when the request can edit files (not in plan mode or read-only sub-agents).

The same model also rewrote a whole block in `new_string` while `old_string` covered only the lines it meant to change, so the function after it ended up in the file twice. `edit_file` now notices when the end of `new_string` repeats the lines that already follow `old_string` (or its start repeats the lines before it): with one match, the repeated lines are kept once, the edit is applied and the result says so; with `replace_all` over several matches, the edit is refused with the lines that would repeat. Repeated closing braces and blank lines do not count. A refused edit no longer leaves a `.backup` file behind. Together, these took gemma4:e2b from 1 exact result in 11 to 6 in 10 on a one-line edit task (7 with working code).

#### Long-Term Memory

Crustly remembers facts and preferences across sessions and repositories. Design and decisions: `docs/improve-memory.md` and ADR 0006.

##### What It Does
- **Two scopes.** Global memories (your preferences) apply in every repository. Project memories stay in the repository they came from, and a test checks one project's memory never reaches another.
- **Recall before each request.** Relevant memories are sent with your message, marked as data that may be out of date, and are never stored in the conversation. Keyword search always works; semantic search uses a local embedding model when one is configured.
- **Saves are announced.** Each saved memory is shown in the chat, or printed to stderr by `crustly run`.
- **Model saves.** `save_memory` writes to the database. A global save asks for approval (Interactive and AutoPlan modes).
- **Extraction (off by default).** With `[memory.extraction] enabled = true`, memories are learned from conversations. Extracted memories can wait for review, and session ends write an episode that starts the next session's "recent work".
- **Path-scoped memories.** A memory can name files (`src/tui/**`). It is recalled when a request or a tool call mentions them.
- **Consolidation.** Expired memories are archived, old episodes expire after 180 days, near-duplicates are merged, and a year-unused fact is listed for review, never archived.
- **Code knowledge (okf-rs).** With an okf-rs bundle and `okf-mcp` from okf-rs 0.8.0 or newer on `PATH`, a memory naming a function or type is anchored to it. Naming that function, a caller or a callee recalls the memory; reading its file brings it with the tool result; the recalled memory shows where the code is now. A memory whose function disappears from a newer bundle is listed for review. `crustly memory anchors`, `crustly memory add --anchor`.
- **MCP tool exposure.** `[[mcp.servers]] expose = "always" | "full_profile" | "never"` keeps a server's tool schemas off small windows.

##### Commands
- `crustly memory status | list | show | search | add | edit | promote | forget` (add `--global`, `--path`, `--expires`)
- `crustly memory review | approve | reject` (extracted memories waiting for review)
- `crustly memory consolidate [--yes]`, `crustly memory reindex [--prune]`
- `crustly memory export FILE`, `crustly memory import FILE`, `crustly memory import --from-notes` (moves the bullets of `.crustly/memory.md` into the database, with a backup)
- `crustly memory projects`, `crustly memory relink-project OLD_ID`
- In the chat: `/remember [--global] <text>`, `/forget <id> [--yes]`, `/memory`
- `/memories` in the TUI: browse, filter by scope and category, search, see a memory's history, approve or reject memories waiting for review, and forget (after a `y`)

##### Safety
- Secrets are refused on every write path, and the model is never shown them during extraction. Only the rule name is reported, never the text.
- Deleting is real: content is removed from the database, the search index and the WAL.
- Extraction never sees tool output, and recalled memories are framed as data.
- Plan mode refuses memory changes.

##### Configuration
Every key is optional; defaults are in `docs/guides/MEMORY_GUIDE.md`.

##### Fixed
- MCP tools were offered to the model with an empty argument schema: the client read `input_schema` where MCP sends `inputSchema`.

##### Not Yet
- Automatic extraction at idle time (only at request and compaction time, when a TUI session ends, is left for another or the TUI quits, and at the end of `crustly run`).
- Editing a memory from the `/memories` screen (`crustly memory edit` does it).
- Extraction with a provider other than the active one (`provider = "inherit"` only).
- Global memories are not checked for near-duplicates on save.
- The model cannot anchor memories itself (no `anchors` field on `save_memory`).
- Real-model results: the embedding benchmark and extraction runs against a local model are pending. The shipped checks use fake models.

#### Context Budgets That Hold

##### Rust 1.101 Required
Building Crustly now needs Rust 1.101 or newer (`rust-version = "1.101"`). The declared minimum was 1.75, but the dependencies already required more: `sysinfo` 0.40 needs 1.95 and the AWS SDK crates 1.94.1, so 1.95 is the lowest version that could build it. The declared minimum is set to 1.101, the current stable release and the one Crustly is checked with.

##### No More One-Token Answers
A request whose prompt already fills the context window used to go out with a one-token answer budget, and came back cut off or rejected. Crustly now frees context first (dropping old tool output, then older turns), hands the request to the configured `[fallback]` provider, or stops with a "Context too large" error before sending anything. The final answer at a round or time limit does the same, keeping the last reply when there is no room to ask for a new one. A window left with only a few hundred tokens for the answer is also cut deeper when the conversation, not the system prompt and tools, is what fills it.

##### Local Models Stream as They Write
With native Ollama and OpenAI-compatible servers (LM Studio, Ollama's `/v1` endpoint, LocalAI), the answer now appears as the model writes it. Crustly used to read the whole response before showing any of it, so a long answer arrived all at once at the end. Output that may be a tool call printed as JSON is still held back until it is clear whether it is a call or text.

##### Fixes
- Claude models other than the four Claude 3 ids were budgeted as a 4,096-token window instead of 200k: only the core tools, constant compaction, and prompts refused as too large.
- A fallback provider that reports no context window for its model was measured against the local window it replaces, so an overflow never reached it.
- With the model router on, the answer budget now always comes from the routed model's window.
- Settings from several config files are now combined key by key. A project `.crustly/config.toml` used to replace the user config as a whole, so a project file that only set `[agent]` dropped the providers configured for the user.
- `crustly run --format json` printed lines such as "Using native Ollama at: ..." before the JSON, which broke tools reading the output.
- Native Ollama, streaming: JSON that a reply printed after some text (an example, or the user's requested output) could be run as a tool call. Only a reply that is nothing but the call is now recovered as one, as without streaming.
- Native Ollama, streaming: a code block or `{` after some text held back the rest of the answer until the model finished. It now streams as it arrives.
- Native Ollama, streaming: a reply cut off when the model failed (no final chunk from Ollama) ended like a normal answer. It now ends with an error.

##### Removed
- The codebase symbol index and its file watcher. The watcher was never started and nothing read the index, so it had no effect. The `notify` dependency goes with it. Existing databases keep their (empty) `codebase_index` table, and `enable_codebase_index` in `[memory]` is still accepted but does nothing. Code structure for the memory work planned in `docs/improve-memory.md` is to come from an [okf-rs](https://github.com/jyjeanne/okf-rs) bundle instead.

---

### v0.5.3 — In-Process llama.cpp, GGUF Management & a Local-Model Harness

This release is about running Crustly on a model on your own machine: a third local backend that needs no server, tools to find and manage `.gguf` files, and an agent loop reworked for small context windows. The terminal UI also got faster: pasting no longer crawls on Windows. On the 8,192-token default window of the local providers, the system prompt and the 23 tool schemas used to take 7,607 tokens of every request (counting the framing margin), leaving 585 for the conversation and the answer. They now take 2,769, leaving 5,423.

#### In-Process llama.cpp Provider
`providers.llama_cpp` (`--features llama-cpp`, which compiles native C++) loads a `.gguf` file directly into the Crustly process through [`llama-cpp-2`](https://github.com/utilityai/llama-cpp-rs): no Ollama daemon, no LM Studio server, no port. It streams, and calls tools through the same printed-JSON recovery as native Ollama. Once the model starts a tool call, grammar-constrained decoding holds it to valid JSON for a tool that was offered (built into `llama-cpp`; `llama-cpp-llguidance` remains as an alias). Each agent round keeps the part of the KV cache that matches the new prompt and decodes only the rest, in batches. Six optional GPU backend features (`llama-cpp-cuda`, `-metal`, `-vulkan`, `-rocm`, `-opencl`, `-mkl`) control offload, and `idle_unload_secs` frees the model after an idle period. See [docs/guides/LLAMA_CPP_GUIDE.md](docs/guides/LLAMA_CPP_GUIDE.md). The provider builds in CI but has not yet been run end-to-end against a real model.

#### GGUF Model Management
- The `Ctrl+G` Local Models dialog picks, downloads (a URL or `hf:org/repo/file.gguf`, with a progress bar and a SHA-256 check) and deletes `.gguf` files; `crustly llama-cpp list|pull|rm` does the same from the command line. Neither needs the llama.cpp build: they come with the default `gguf-management` feature.
- Model details are read from the GGUF header (architecture, parameter count, quantization, native context length, chat template), with an estimate of the memory the model needs.
- Models are also found in `extra_model_paths` and in Ollama's model store (`scan_ollama_models`). Duplicates and split files are merged, and `mmproj` projector files are paired with their base model.
- Downloads check free disk space first, accept a `@revision` pin, and resume where they stopped.
- GPU and RAM detection labels each model Fits, Tight or Won't fit, and `crustly llama-cpp list --best-fit` sorts by it.
- `crustly llama-cpp list --json` and documented exit codes serve scripts and agents; `crustly llama-cpp doctor` checks the setup.

#### Core Tool Profile
A new `[tools]` section chooses which tool schemas requests carry. The default `auto` profile sends only the core tools (`read_file`, `edit_file`, `write_file`, `bash`, `grep`, `glob`, `ls`) when the model's window is under 32,768 tokens, together with a shorter system prompt that does not describe the missing tools. The system prompt and tool schemas drop from 6,583 to 1,745 tokens, leaving 5,423 tokens of an 8,192 window instead of 585. `profile = "core"` or `"full"` forces either set, and `extra = [...]` adds tools back. MCP tools are always sent. Prompt hints no longer point a model at tools it was not given.

#### Context Budget Shown
The TUI header shows how much of the context window the last request used (`🧠 Ctx`), and the Model Info panel (`Ctrl+O`) shows the tool profile and the fixed cost per request. `crustly run` reports the same figures, and warns before sending when the fixed cost leaves the model almost no room. Estimates are corrected upward from the provider's own prompt token counts.

#### Compaction That Runs
Context compaction now runs - it was never wired in before. Before each round, when too little of the window is left for the answer, the oldest tool output is replaced with a one-line stub, then older turns are summarized. The check counts the system prompt and tool schemas, not just the messages. When the provider still reports a context overflow, the round is compacted and retried instead of failing. The summary now rides in the system prompt (a mid-conversation system message is rejected by Anthropic), lists the tool calls that were dropped, and the kept turns always start with the user's request.

#### Agent Runtime and Middleware
The 700-line agent loop is split into `AgentRun` (one request's state and loop), a round executor for tool calls, and middleware consulted at fixed points of every round. Loop guards, limits and verification are middleware; new rules no longer mean more branches inside the loop. Behavior is unchanged except where noted below.

#### Limits and Cancellation
Reaching the round limit no longer fails the request with "Maximum tool iterations exceeded": the agent stops calling tools and answers from the work done so far, with a notice. A new `[agent]` section sets the round limit plus optional wall-clock and token limits. Esc in the chat view cancels the request in flight; the agent stops at its next model call, approval prompt or round boundary. When a request is stopped mid-round, every pending tool call now gets a result, so the final request stays valid for strict providers (OpenAI, Anthropic).

#### Verify Before Answering
After editing files, the agent must run a check command - `cargo check`, `go build ./...` or `npx tsc --noEmit`, inferred from the project, or `[verification] command` - and see it pass before its answer is accepted (at most two reminders per request). The check runs through the normal approval prompt.

#### Memory Across Requests
Each answer now stores a one-line summary of the tool calls behind it, shown to the model in later requests, so a follow-up knows what was read, changed or run. Requests that edited files or ran three or more tool rounds are logged to `.crustly/progress.md`. Project notes - `AGENTS.md`, `CLAUDE.md`, `CRUSTLY.md` and `.crustly/memory.md` (where `save_memory` writes) - are added to the system prompt within a token budget. Both are on by default under `[memory]`.

#### Tool-Call Repair
Tool arguments that cannot match the tool's schema (a list where a path is expected, no object at all) are refused with the expected arguments listed. When a tool rejects its input, the expected arguments are appended to the error.

#### Sub-Agents That Report Back
The `agent` tool now waits for the sub-agent and returns its answer to the parent (`action: "run"`, the default), so a long exploration costs the parent only its findings. Sub-agents can also be started in the background and collected later (`start`, `status`, `result`, `cancel`, `list`). At most `[subagents] max_concurrent` run at once (default 1: one local GPU serializes inference). Cancelling a request cancels its sub-agents. Sub-agents now ask for approval through the same prompt as the main agent, labelled with their task; before, every approval-requiring tool was refused. Each one leaves its task, answer and report under `.crustly/agents/` (the answer was never written before).

#### Agent Profiles
Built-in `explorer` (read-only search), `implementer` (makes a change and checks it), `reviewer` (read-only review) and `general` profiles set a sub-agent's tools, model, round limit and role. `[subagents.profiles.<name>]` overrides their fields or adds profiles, for example an explorer on a small fast model. A sub-agent of a plan-mode parent is always read-only.

#### Model Routing
`[router]` sends each request to a fast, balanced or powerful model chosen from its wording. The router existed but was never switched on, and it only knew Claude models.

#### Fallback Provider
`[fallback] provider = "..."` sends the rest of a request to another configured provider when the main one is unreachable, rate-limited, times out or fails, or when a prompt overflows its window and compaction cannot free enough. The fallback uses its own model and window, each call is priced by the provider that made it, and the answer says when the fallback was used. `FailoverProvider` also no longer sends the primary's model name to the secondary provider.

#### AutoPlan Approval Gaps Closed
AutoPlan now prompts for `execute_code` (the high-risk list said `code_exec`, a name no tool has), `powershell`, and any tool whose declared capabilities include shell execution or file writes. Tool aliases such as `Bash` or `shell` are resolved to the registered name before the approval check, so they can no longer slip past it. Cached read results are checked against the permission policy too.

#### Native `/review` and `/spec` Skills
A typed `/<name>` now loads the matching skill (project `.crustly/skills/`, `.claude/skills/`, user-global, then built-in); before, it was sent to the model as plain text. Two built-in skills work in any project. `/review` reviews a diff, PR, branch or path in parallel correctness, guideline and security passes, then drops low-confidence findings; `--comment` posts a summary with `gh` and `--fix` applies what is left. `/spec` runs Specification-Driven Development (`specify → plan → tasks → implement → analyze`) and writes to `specs/<NNN>-<slug>/`.

#### A Faster, Friendlier Terminal UI
- **Paste at full speed.** The input loop paused 50ms after every key event, and Windows terminals deliver a paste one key event per character, so a paste crawled. Worse, a pasted line break pressed Enter and sent the message half-written, an `@` opened the file picker, and a leading `t` toggled the thinking block. Input is now read on its own thread without the pause, and keys that arrive together are read as one paste: it lands at once, line breaks included. Pasting also works in the `Ctrl+D` and `Ctrl+G` download dialogs, and `Ctrl+Z` / `Ctrl+Shift+Z` undo and redo edits to the input.
- **Copy that sticks.** Crustly keeps one clipboard handle open instead of opening one per copy, so on X11 and Wayland the copied text stays available while Crustly runs. `Ctrl+Y` says what it copied in the status bar.
- **Smoother long sessions.** Each message is rendered once, instead of the whole transcript being re-parsed and re-highlighted ten times a second.
- **The end of a reply stays visible.** Scrolling counted lines rather than wrapped rows, so the end of a reply with long paragraphs could sit below the bottom edge. Page Up stops at the top, and the chat title says when you are scrolled up.
- **Ferris.** An animated Ferris welcomes you in an empty chat, with the shortcuts worth knowing first, and scuttles while the model thinks, next to how long the request has been running.
- **Ctrl+C asks twice.** The first press cancels the request in flight or clears the input; a second press within two seconds quits.
- **Smaller fixes.** The input box grows with a long message, up to 10 lines; the help screen scrolls; a working directory path with an accented letter near the cut no longer crashes the header; a new session's cost reads `$0.0000`, not `$-0.0000`.

#### Local OpenAI-Compatible Servers
For local servers such as vLLM, the answer's token budget now fits beside the prompt and tool schemas, the window of an unrecognized local Qwen model defaults to 8,192 tokens instead of 32,768, and errors show the server's message instead of "Unknown error".

#### Other Changes
- The startup splash screen is gone: Crustly opens straight into the chat, and the version and author moved to the Help screen.
- Linux arm64 release binaries are built natively on an arm64 runner instead of cross-compiled.
- Dependency updates, including `async-openai` 0.42, `dirs` 7, `quick-xml` 0.42, `tree-sitter` 0.27 and `zip` 9.

---

### v0.5.2 — Local-Model Reliability & Per-Model Tuning

A hardening pass driven by end-to-end testing of the full agentic tool loop against local Ollama models (qwen2.5-coder, gemma4, ornith).

#### Per-Model Ollama Settings
Sampling (`temperature`/`top_p`/`top_k`), `num_ctx`, and `keep_alive` can now be set per model via `[providers.ollama.models."<name>"]` blocks, with field-by-field fallback to the provider-level values — tuning one model no longer silently degrades the others. The per-model `num_ctx` is coupled to `context_window`, so the window compaction budgets against and the window Ollama allocates can never drift. One shared construction path is used at startup and by the `Ctrl+W` model switch.

#### Approval That Means Yes
`security.allow_bash` is now strictly a no-prompt shortcut, not a wall: allowlisted operator-free commands run silently as before, while everything else — including shell-operator chains like `mkdir x && cd x && cargo init` — prompts with the full command shown verbatim, and the user's approval runs exactly that. Operator commands are never auto-trusted (the allowlist checks only the first token, so `ls && rm -rf /` always prompts), and Plan/read-only mode still rejects them outright. Previously, both non-allowlisted and operator commands were silently refused *after* the user approved them.

#### Reasoning-Only Answers Surfaced, Not Blank
Reasoning models (ornith, DeepSeek-R1, QwQ — and gemma under context pressure) that put their entire answer in the thinking channel no longer produce blank messages: the reasoning is promoted to the visible answer with a clear "this model returned only its reasoning" notice — display-only, never persisted into the history the model sees.

#### Tool Calls Recovered from Prose
Tool calls printed as ```json fenced blocks *inside* explanatory prose (qwen2.5-coder's retry pattern after a rejected command) are now recovered and executed, on top of the existing whole-message recovery. Recovery stays strict: only fenced blocks, only offered tools, only explicit arguments — bare JSON mentioned in prose is never executed.

#### `--model` CLI Flag
Override the configured default model for a single invocation of any command: `crustly --model "gemma4:12B" run "..."`.

#### Per-Model `think` Control
Ollama's native `think` parameter is now configurable per model (and provider-wide): `think = false` disables a reasoning model's thinking channel entirely, `"low"`/`"medium"`/`"high"` set an effort level. This exists because gemma4 was observed spending two minutes and ~10k tokens "thinking" mid-task and ending its turn without ever emitting the tool call it was reasoning about — with `think = false` it answers decisively in visible content (an observed 11-token tool call instead of a multi-minute spiral). An explicit extended-thinking request still wins over the configured default.

#### Resilient Plan Creation
Plan Mode now survives sparse tool calls from small local models: `plan create` and `add_task` require only a `title` (`description` defaults to empty, `task_type` to `"other"`), where the previous hard requirements sent models into "missing field" retry spirals that the loop breaker then killed — leaving one-task plans. Plan-building turns are also exempt from the silent-tool-call drift guard, since building a plan is legitimately `create` + one `add_task` per step + `finalize` with nothing to say in between.

#### Earned Task Completion
Marking a plan task `success=true` now requires evidence the work happened — gemma4 was observed rubber-stamping the second half of a plan (bare `complete_task` calls with zero tool activity, leaving a "Completed" plan whose work was never done). A completion is accepted when a mutating tool (file write, shell, …) succeeded since the previous task completed, when the listed `artifacts` verifiably exist on disk, or when the task is `research`-type (which legitimately changes nothing). Honest outcomes are never gated: `success=false` and `skip_task` always go through, and a refusal tells the model exactly which paths are open.

Acceptance criteria are also no longer write-only: they're shown at `start_task` (the definition of done, visible when work begins), echoed at `complete_task` as the checklist the completion claims to satisfy, and their absence is called out at completion — a task with no criteria completes with a warning that it can't be checked against a definition of done.

#### Qwen3-Coder-Next & Qwen3.6-27B Support
Added `qwen3-coder-next` and `qwen3.6-27b` to the Qwen provider's known model list with their real 256K context window (previously fell back to a conservative 32K default, triggering premature context compaction). The provider also now auto-selects the OpenAI tool parser when `default_model` contains `coder-next`, matching Qwen3-Coder-Next's documented vLLM/SGLang serving recipe (`--tool-call-parser qwen3_coder`), which returns structured `tool_calls` rather than Hermes `<tool_call>` tags. See [QWEN_INTEGRATION.md](docs/guides/QWEN_INTEGRATION.md) for the updated serving instructions.

#### Bug Fixes
- **"Message not found" crash** that broke every `crustly run` invocation: sqlx-sqlite does not auto-commit `INSERT ... RETURNING`, so on the file-backed WAL pool a just-created message was invisible to the next pooled connection. Message creation now commits an explicit transaction
- **Tool-loop detector false positive** aborting consecutive `edit_file`/`write_file`/`read_file` calls to *different* paths (the signature read the `file_path` alias instead of the canonical `path` key, so distinct calls collided)
- **`Ctrl+W` model switch dropped the entire `[providers.ollama]` config** (per-model settings, sampling, `num_ctx`, `keep_alive`), so switched-to models ran unconfigured
- **TUI timestamps rendered in UTC** instead of the local timezone (chat header, session list, plan, error dialogs)
- **`Ctrl+K` (clear session) deleted messages out from under an in-flight response**, crashing its trailing DB update; it is now refused with a hint until the response finishes
- **Model-not-found errors were raw JSON**; they now say what to do (install with `ollama pull`, switch with `Ctrl+W`, or fix `default_model` in config.toml)
- **Everything typed into the chat input rendered underlined** (ratatui-textarea underlines the cursor line by default; the input now clears that style)

---

### v0.5.0 — Gemini Provider & Claude Code / Qwen Compatibility

#### Native Google Gemini Provider
Gemini joins Anthropic and OpenAI as a third fully-implemented cloud provider. It also serves Google's open-weight **Gemma 3/4** models through the same API — no local GPU or Ollama required, and Gemma usage through the Gemini API is free of charge. Supports streaming, function calling, vision, extended thinking (`thinkingConfig`/`includeThoughts`), and JSON/structured output (`responseSchema`). See the **Supported AI Providers** section in [README.md](README.md) for setup.

#### `apply_patch` Tool
A new 22nd built-in tool: real Codex-compatible multi-file patch support, so the model can describe a coordinated set of file edits in a single structured patch instead of issuing one `edit_file` call per file.

#### Claude Code / Qwen Compatibility Layer
A round of interoperability fixes so Crustly's tool set behaves the same way regardless of which model is driving it:

- **Tool name alias layer** — models trained on Claude Code's or Qwen's tool names resolve to Crustly's built-in tools without a prompt-side mapping
- **`file_path`/`directory` argument aliases and `shell` field compatibility** — accepts the parameter names Claude Code and Qwen actually send
- **`grep` defaults to regex** and both **`grep`/`glob` now respect `.gitignore`**, matching Claude Code/qwen-code semantics
- **Prior-read enforcement** — `edit_file`, `write_file`, and `apply_patch` now require the target file to have been read first in the session, catching a class of blind overwrite mistakes
- **Hardened Qwen Hermes tool-call parsing** — resilient to truncated or malformed JSON tool calls, and MCP tool naming/`edit_file` schema is now compatible with Qwen/Claude Code

#### Bug Fixes & Dependency Upgrades
- Fixed the macOS-only path boundary check incorrectly rejecting valid paths to not-yet-existing files under a symlinked root
- Updated the markdown renderer for the `pulldown-cmark` 0.13 API
- Completed the `ratatui` 0.28 → 0.30 upgrade, migrating off the now-unmaintained `tui-textarea`

### Phase 4 Tools — Claw Code Parity (v0.4.1)

Six new tools bring Crustly to full feature parity with Claw Code's tool set:

| Tool | Description |
|------|-------------|
| `web_fetch` | Fetch a URL and extract readable text (strips scripts/styles, converts HTML to plain text) |
| `todo_write` | Persistent todo list — read or write a structured task list stored in `.crustly/todos.json` |
| `ask_user` | Pause agent execution and ask the user a clarifying question before continuing |
| `skill` | Load a named slash command from `SKILL.md` files (project-local `.crustly/skills/` or user-global `~/.claude/skills/`) |
| `agent` | Spawn a background sub-agent for a focused task; writes output to `.crustly/agents/<id>.md` |
| `powershell` | Execute PowerShell (`pwsh` / `powershell.exe`) commands with background execution, read-only mode guards, and cmdlet allowlisting |

Sub-agents are recursion-safe: agents spawned by `AgentTool` cannot themselves spawn further sub-agents.

### Real-time Streaming TUI
LLM responses now render **token-by-token** as they arrive. A live `[streaming]` label appears while the model is generating; the final message — complete with thinking block and syntax highlighting — replaces it when the stream ends. For models that embed reasoning inside `<think>` tags (DeepSeek-R1, QwQ-32B via Ollama), thinking content is **filtered from the live view** so the user only ever sees clean visible text during generation.

### Reasoning Display
Extended thinking is now a first-class citizen in the TUI. Crustly surfaces reasoning content from three sources:

| Source | How |
|--------|-----|
| **Anthropic extended thinking** | `ThinkingDelta` events in the stream |
| **DeepSeek-R1 direct API** | `reasoning_content` field in the response |
| **Ollama reasoning models** (DeepSeek-R1, QwQ-32B) | `<think>…</think>` tag extraction |

Press **`t`** on any assistant message to expand or collapse the `[Thinking ▸]` panel. The panel is collapsed by default to keep the chat clean.

### Context Compaction
When the conversation window reaches **80% capacity**, Crustly automatically compacts the context: older turns are summarised, the last 10 turns are preserved verbatim, and a `CompactionRecord` is written to SQLite before any context is modified — so a failed compaction leaves the session untouched.

### Smart Model Routing
Crustly automatically picks the right model tier based on what you're asking:

| Tier | When | Examples |
|------|------|---------|
| **Fast** | Simple lookups | "what is", "list", "summarize" |
| **Balanced** | General work | Default for most requests |
| **Powerful** | Deep reasoning | "refactor", "debug", "architecture" |

No extra API call — keyword classification runs locally in microseconds.

### Parallel Tool Dispatch
Independent tool calls (multiple `read_file`, `glob`, `grep`) now execute **concurrently** via `join_all`. Benchmark result: **≥40% faster** than sequential dispatch on 10 concurrent reads (measured: 62% speedup on typical hardware).

### Tool Result Caching
Read-only tools (`read_file`, `glob`, `grep`) are cached with a configurable TTL. A cache hit skips filesystem I/O entirely. Write tools are never cached.

### Provider Failover
If the primary LLM provider returns a rate-limit or timeout, Crustly automatically retries on a secondary provider. Failover events are logged with a `[FAILOVER]` tag.

### Sandbox & Permission Policy
- **Path boundary enforcement**: symlinks and `../../` escapes outside the project root are denied at the tool layer — no prompt needed
- **Bash allowlist**: restrict shell commands to an explicit set (e.g. `["cargo", "git"]`)
- **Composable `AndPolicy`**: chain multiple rules; first `Deny` wins

### Episodic Memory
Summaries from past sessions are injected into new conversation contexts within a configurable token budget. Oversized summaries are **truncated** (not dropped) to fit the budget exactly.

### Codebase Index
A file watcher (powered by the `notify` crate) re-indexes Rust source files automatically on save. The symbol index supports `query_symbol` and `fts_search` for functions, structs, enums, traits, consts, and more.

### MCP Tool Server Integration
Configure external MCP tool servers in `.crustly/config.toml` under `[[mcp.servers]]`. They are auto-registered as tools at startup. Built-in tool names take precedence. Crashed or unreachable MCP servers return graceful errors — no panics, no hangs. Type `/mcp` in the chat input to see each configured server's connection status and discovered tool count without leaving the TUI.

### `/skills` and `/mcp` Discovery Commands
Type `/skills` or `/mcp` and press Enter in the chat input to open a list view — these are intercepted before being sent to the LLM, so a message that happens to start with `/` for any other reason (e.g. a file path) is still sent normally.

- **`/skills`** — lists every discoverable skill (project-local `.crustly/skills/`/`.claude/skills/` and user-global `~/.config/crustly/skills/`/`~/.claude/skills/`) with its name and description, parsed from each `SKILL.md`'s frontmatter.
- **`/mcp`** — lists every configured `[[mcp.servers]]` entry with its connection status and discovered tool count, as of startup.

Both views follow the existing dialog conventions: `Esc` closes, `Up`/`Down` navigate.

### AWS Bedrock Support
AWS Bedrock is now a supported provider. Enable it with `--features aws-bedrock` and configure your AWS credentials as usual.

### Native Ollama Provider & Model Download Dialog
Crustly now speaks Ollama's native `/api/chat` protocol directly (via [`ollama-rs`](https://github.com/pepperoni21/ollama-rs), `--features ollama`), alongside the existing OpenAI-compatible route. This unlocks:

- **Runtime performance metrics** — generation throughput (tokens/sec), model load time, and warm/cold-start status shown live in the TUI header and under each reply
- **`Ctrl+D` Model Download dialog** — type or pick an Ollama model from suggested/installed names, pull it with a live progress bar, and cancel mid-download with `Esc`, all without leaving the TUI
- **`Ctrl+O` Model Info panel** — active provider/model, context window, and the last response's performance metrics (load/prefill/generation/total time, tokens/sec), all without leaving the TUI
- **`Ctrl+W` Provider Switch dialog** — switch to a different locally-installed Ollama model at runtime, without editing config.toml or restarting the app
- **Model management CLI** — `crustly ollama list|pull|rm|show|embed`
- **`keep_alive` / `num_ctx` control** and provider identity (badge + icon) shown in the header for every configured provider, not just Ollama

Both the native (`providers.ollama`) and OpenAI-compatible (`providers.openai.base_url`) routes to Ollama can be configured side by side — see the "Native Ollama" section under Providers in [README.md](README.md), and [`docs/plans/ollama-integration.md`](./docs/plans/ollama-integration.md) for the full design.
