<h1 align="center">Crustly 🥐</h1>

<p align="center">
  <img src="docs/images/crustly-logo.png" alt="Crustly logo: a croissant around a terminal prompt, with the Rust gear" width="480">
</p>

<p align="center">
  <strong>A fast AI coding assistant for your terminal, written in Rust.</strong><br>
  Use a cloud model, or keep everything on your machine with Ollama, Strata, LM Studio or llama.cpp.
</p>

<p align="center">
  <a href="https://github.com/jyjeanne/crustly/releases/latest"><img src="https://img.shields.io/github/v/release/jyjeanne/crustly?label=release" alt="Latest release"></a>
  <a href="https://github.com/jyjeanne/crustly/actions/workflows/ci.yml"><img src="https://github.com/jyjeanne/crustly/actions/workflows/ci.yml/badge.svg?branch=master" alt="CI status"></a>
  <a href="https://crates.io/crates/crustly"><img src="https://img.shields.io/crates/v/crustly" alt="crates.io version"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/rust-1.101%2B-orange.svg" alt="Rust 1.101 or newer"></a>
  <a href="LICENSE.md"><img src="https://img.shields.io/badge/license-FSL--1.1--MIT-blue.svg" alt="License: FSL-1.1-MIT"></a>
</p>

<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="#providers">Providers</a> ·
  <a href="#features">Features</a> ·
  <a href="#safety-and-approvals">Safety</a> ·
  <a href="#documentation">Documentation</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
  <img src="docs/images/crustly-tui.gif" alt="The Crustly terminal interface: Ferris the crab walks on the welcome screen, then a request is carried out, with one row for each tool call and its result" width="760">
</p>

Crustly reads your code, edits files and runs commands from a chat in your
terminal, and asks before doing anything risky.

- **See and control everything:** one row per tool call, a diff before each write, approvals you cannot give by accident.
- **Think first:** [`/ask`](docs/guides/ASK_CODE_GUIDE.md) cannot change anything, and [`/architect`](docs/guides/ARCHITECT_GUIDE.md) proposes a design you review.
- **Trust the result:** Crustly [runs your project's checks](docs/guides/VERIFICATION_GUIDE.md) itself, and [`/git undo`](docs/guides/GIT_GUIDE.md) takes a task back.
- **Local models are first-class:** small context windows, slow generation and downloads are all handled.

> **Status:** the project is under active development, and not yet
> production-ready.

## Quick start

### 1. Install

**Prebuilt binary**, with Ollama support and no compiler needed:

| System | Needs |
|---|---|
| Linux x86_64 | glibc 2.28 or newer (RHEL 8, Debian 10, Ubuntu 20.04), and a processor with AVX2 for llama.cpp |
| Linux arm64 | glibc 2.28 or newer |
| macOS, Intel or Apple Silicon | macOS 13 or newer |
| Windows x64 | Windows 10 or newer, and the [Visual C++ runtime](https://aka.ms/vs/17/release/vc_redist.x64.exe), which most machines have |

Linux x86_64 (for arm64, replace `amd64` with `arm64`):

```bash
mkdir -p ~/.local/bin && curl -fsSL https://github.com/jyjeanne/crustly/releases/latest/download/crustly-linux-amd64.tar.gz | tar -xz -C ~/.local/bin crustly
```

macOS on Apple Silicon (for Intel, replace `arm64` with `amd64`):

```bash
mkdir -p ~/.local/bin && curl -fsSL https://github.com/jyjeanne/crustly/releases/latest/download/crustly-macos-arm64.tar.gz | tar -xz -C ~/.local/bin crustly
```

Windows, in PowerShell:

```powershell
$d = "$env:LOCALAPPDATA\Programs\crustly"; iwr https://github.com/jyjeanne/crustly/releases/latest/download/crustly-windows-amd64.exe.zip -OutFile "$env:TEMP\crustly.zip"; Expand-Archive "$env:TEMP\crustly.zip" $d -Force; [Environment]::SetEnvironmentVariable("Path", [Environment]::GetEnvironmentVariable("Path", "User") + ";$d", "User")
```

Then open a new terminal. On Linux and macOS, `~/.local/bin` must be on your
`PATH`. To check a download, see the [security policy](SECURITY.md#check-a-download).

**With Cargo** (Rust 1.101 or newer):

```bash
cargo install crustly --features ollama
```

**From source:**

```bash
git clone https://github.com/jyjeanne/crustly.git
cd crustly
cargo build --release --features ollama   # binary: target/release/crustly
```

Linux needs a C compiler (`build-essential`). For Windows, see
[Building on Windows](docs/guides/BUILD_NOTES.md#building-on-windows).

### 2. Choose a model

**Local, with [Ollama](https://ollama.com)** (no API key):

```bash
ollama pull qwen2.5-coder:7b
export OLLAMA_MODEL="qwen2.5-coder:7b"   # PowerShell: $env:OLLAMA_MODEL = "qwen2.5-coder:7b"
```

**Cloud**, for example Anthropic:

```bash
crustly keyring set anthropic   # asks for the key; or: export ANTHROPIC_API_KEY=...
```

See [Providers](#providers) for the others.

### 3. Run

```bash
crustly                              # interactive chat
crustly run "What does src/main.rs do?"   # one answer, then exit
crustly run --format json "..."      # for scripts
```

| Key | Action |
|---|---|
| `Enter` / `Shift+Enter` | Send / new line |
| `Enter` during a reply | Queue the message; `↑` takes it back |
| `/`, `@` | Menu of commands and skills; menu of files |
| `Esc` | Cancel the current request |
| `Shift+Tab` | Change the autonomy level; a second press within 2 seconds enters `FullAuto` |
| `/ask`, `/code` | Answer without changing anything, or edit; for one message or the session |
| `Ctrl+T` | Show or hide the details: context, session, sub-agents, changed files |
| `Ctrl+V`, `/paste`, `/attach` | Attach a screenshot |
| `Ctrl+L` | Sessions: open, rename, archive, filter |
| `Ctrl+P` | Plan or proposal under review: `y` approves, `n` rejects, `e` asks for changes |
| `Ctrl+W` / `Ctrl+G` | Local models of Ollama / llama.cpp: use, download, delete |
| `Ctrl+D` | Download an Ollama model by name |
| `Ctrl+O` | Model info and context use |
| `/settings` | Theme, mouse wheel, ASCII symbols, mode at start, state of the API keys |
| `F1` | All shortcuts and commands |
| `Ctrl+C` twice | Quit |

## Providers

### Which one should I use?

| I want to... | Use | Runs |
|---|---|---|
| Start with local models easily | [Ollama](#ollama) | Your machine |
| Use a Strata server, llama.cpp server or vLLM | [Strata and named endpoints](#strata-and-other-openai-compatible-servers) | Your machine or network |
| Browse and load models in a desktop app | [LM Studio](#lm-studio-localai-openrouter-groq) | Your machine |
| Run a `.gguf` file with no server at all | [llama.cpp in-process](#llamacpp-in-process) | Your machine |
| Use a hosted model | [Anthropic, OpenAI, Gemini, Azure, Qwen](#cloud-providers) | Cloud |

Settings go in `config.toml` (`crustly init` writes one; every key is shown in
[config.toml.example](config.toml.example)). No environment variable is needed.
`crustly config` lists the files that were read and the providers found, and a
setting Crustly does not know is reported at startup. When several providers are
configured, name the main one:

```toml
[providers]
primary = "ollama"        # or "strata", "anthropic", "openai", ...

[fallback]
provider = "anthropic"    # optional: takes over when the main one fails or overflows
```

With a local main provider and a cloud fallback, Crustly warns you that the
conversation can leave your machine.

### Ollama

The native provider talks to Ollama's own API. Compared with Ollama's
OpenAI-compatible endpoint, it adds:

- control of the context size (`num_ctx`) and how long a model stays loaded (`keep_alive`);
- separate settings for each model;
- tokens per second, load time, and warm or cold start, shown in the chat;
- model download (`Ctrl+D`) and switching (`Ctrl+W`) without leaving Crustly; a download goes on in the background while you work.

```toml
[providers.ollama]
enabled = true
host = "http://localhost:11434"
default_model = "qwen2.5-coder:7b"
num_ctx = 32768           # default 8192; 32768 or more enables the full tool set
keep_alive = "5m"

[providers.ollama.models."gemma4:12b"]   # overrides for one model
temperature = 0.6
```

```bash
crustly ollama list | pull <model> | show <model> | rm <model>
```

It needs the `ollama` feature, which the release binaries include.

📖 [Ollama guide](docs/guides/OLLAMA_GUIDE.md)

### Strata and other OpenAI-compatible servers

[Strata](https://github.com/Niko1221/Strata) is a local inference server with
an OpenAI-compatible API. Give it a name, and it sits next to your cloud
providers instead of replacing `[providers.openai]`. The same section works for
llama.cpp server, vLLM or a remote gateway, and you can define several.

```toml
[providers.openai_compatible.strata]
endpoint = "http://127.0.0.1:8080/v1"
default_model = "strata"      # a label: Strata serves the model it has loaded
context_window = 32768        # optional: otherwise asked from the server
```

- **Built for slow local generation:** separate timeouts for connecting, first
  response and silence, and no automatic retry that would cost minutes of GPU time.
- **Strict:** a reply cut short is marked incomplete, and its tool calls never run.
- **Safe:** Strata never runs tools itself; every call goes through Crustly's approvals.
- **Easy to check:**

```bash
crustly openai-compatible list
crustly openai-compatible doctor strata    # connection, key, loaded model, context size
crustly openai-compatible metrics strata   # live speed, GPU and memory use
```

If the server needs a key, set `STRATA_API_KEY` or run `crustly keyring set strata`.

> The integration is tested against a mock server, not yet against a pinned
> Strata release.

📖 [Strata and named endpoints guide](docs/guides/STRATA_GUIDE.md)

### LM Studio, LocalAI, OpenRouter, Groq

For a single OpenAI-compatible server, one variable is enough:

```bash
export OPENAI_BASE_URL="http://localhost:1234/v1"   # LM Studio
```

| Server | `OPENAI_BASE_URL` |
|---|---|
| LM Studio | `http://localhost:1234/v1` |
| Ollama (compatible mode) | `http://localhost:11434/v1` |
| LocalAI | `http://localhost:8080/v1` |
| OpenRouter | `https://openrouter.ai/api/v1` (with `OPENAI_API_KEY`) |
| Groq | `https://api.groq.com/openai/v1` (with `OPENAI_API_KEY`) |

📖 [LM Studio guide](docs/guides/LM_STUDIO_GUIDE.md)

### llama.cpp in-process

Loads a `.gguf` file straight into Crustly: no server, no port. It needs the
`llama-cpp` feature (CMake and a C++ compiler), included for CPU in the Linux
and macOS release binaries. GPU backends are separate build features.

```toml
[providers.llama_cpp]
enabled = true
model_path = "/path/to/model.gguf"
n_ctx = 32768
```

```bash
crustly llama-cpp list --best-fit          # which models fit your hardware
crustly llama-cpp pull hf:org/repo/file.gguf
```

It builds and is tested in CI, but has not yet been run end to end against a
real model.

📖 [llama.cpp guide](docs/guides/LLAMA_CPP_GUIDE.md)

### Cloud providers

| Provider | API key | Notes |
|---|---|---|
| Anthropic | `ANTHROPIC_API_KEY` | Claude models |
| OpenAI | `OPENAI_API_KEY` | GPT models |
| Google Gemini | `GEMINI_API_KEY` | Also serves the open-weight Gemma models |
| Azure OpenAI | `AZURE_OPENAI_KEY` | Also needs `AZURE_OPENAI_ENDPOINT` |
| Qwen | `DASHSCOPE_API_KEY` | DashScope, or your own vLLM server: [guide](docs/guides/QWEN_INTEGRATION.md) |

Set `default_model` in the provider's section to choose the model. AWS Bedrock
is not available yet: the `aws-bedrock` feature exists, but no provider uses it.

**Where keys come from.** For every provider, Crustly uses the first it finds:

1. the environment variable;
2. the OS keyring (`crustly keyring set <provider>`, which asks for the key);
3. `api_key` in `config.toml`.

`crustly keyring list` shows which source each provider uses, never the key.

Crustly only uses official APIs. It does not support signing in with a Claude
Max or GitHub Copilot subscription. You pay for your own API usage, so set
spending limits with your provider.

### Small context windows

Local models often have small windows. Below 32,768 tokens, Crustly sends only
its 7 core tools and a shorter system prompt, and it compacts old messages
before they overflow. The `ctx` gauge in the header shows how full the window is.

For model choices and memory needs, see
[Reference models and hardware](docs/guides/REFERENCE_MODELS.md).

## Features

### A modern terminal interface

- **Live tool rows:** what each call acts on, how long it takes, then its result (`✓ edit src/parser.rs · +6 −3`).
- **Keep typing during a reply:** messages queue up and leave in order.
- **Menus:** `/` finds commands and skills, `@` finds files, changed ones first.
- **Details drawer** (`Ctrl+T`): context, changed files, sub-agents, compactions.
- **Background downloads** of local models, resumed after a stop.
- **Yours to adjust** (`/settings`): dark, light or terminal colours, mouse wheel, ASCII symbols, no animations.

### Coding

- **Ask and Code:** `/ask` investigates and discusses with no way to change anything; `/code` implements what you agreed on. [Guide](docs/guides/ASK_CODE_GUIDE.md)
- **Architect / Editor:** one model designs the change, you approve it, another applies it, and only to the files it names. [Guide](docs/guides/ARCHITECT_GUIDE.md)
- **Plan mode:** review and approve a step-by-step plan before anything runs. [Guide](docs/PLAN_MODE_USER_GUIDE.md)
- **Verification:** after a change, Crustly runs the project's checks itself and shows the verdict. `/verify fix` has the model correct what they report. [Guide](docs/guides/VERIFICATION_GUIDE.md)
- **Git undo and commits:** a checkpoint before each task, `/git undo` to take it back, `/git commit` for Crustly's changes only. [Guide](docs/guides/GIT_GUIDE.md)
- **Images:** attach a screenshot, and `/visual-debug` finds or fixes what is wrong on it. Images stay local unless you allow it. [Guide](docs/guides/IMAGES_GUIDE.md)

### Knowledge of your project

- **Project guide:** `/init` finds how the project is built and tested, says where each fact comes from, and writes it to `AGENTS.md` after your review. [Guide](docs/guides/PROJECT_GUIDE.md)
- **Repo map:** `/map` outlines the code that matters (Rust, Python, TypeScript/JavaScript, Java, Go), without a model.
- **Long-term memory:** remembers facts and preferences between sessions, per project or everywhere. `/remember`, `/forget`, `/memories`. [Guide](docs/guides/MEMORY_GUIDE.md)
- **Project notes:** reads `AGENTS.md`, `CLAUDE.md` and `CRUSTLY.md`.

### Extend it

- **28 built-in tools:** read, edit and patch files, search, shell, web, notebooks, documents, sub-agents. More through [MCP](https://modelcontextprotocol.io) servers; `/mcp` shows their state and reconnects them.
- **Skills:** `/review` checks a diff or PR in several passes; `/spec` goes from a specification to tested code. Add your own as Markdown files. [Guide](docs/guides/SKILLS_GUIDE.md)
- **Sub-agents:** explorer, implementer and reviewer profiles work on a task and report back.
- **Scripts:** `crustly run --format json`, with an exit code that tells the verdict of the checks.

### New in v0.6.1

- A provider written in `crustly.toml` in your configuration directory is now read, as the guides said.
- Unknown or misspelt settings are reported instead of being ignored without a word.
- `crustly config` lists the files read and every configured provider.
- The Linux binaries need only glibc 2.28 and no OpenSSL; the Windows binary includes the native Ollama provider.
- HTTPS connections use rustls. The macOS binaries need macOS 13 or newer.

### New in v0.6.0

- A new terminal interface, with menus, settings, a light theme and background downloads.
- Ask and Code, Architect / Editor, verification of every change, Git undo and commits.
- Images and `/visual-debug`, the project guide (`/init`) and the repo map (`/map`).
- Long-term memory across sessions.
- Named endpoints for Strata and other OpenAI-compatible servers.
- Long replies are no longer cut at 120 seconds, and local models stream as they write.

Upgrading from 0.5.3? Read "Before You Upgrade" in the [changelog](CHANGELOG.md).

## Safety and approvals

Before a risky action, such as writing a file or running a command, Crustly
shows exactly what it will do and waits for your answer. `Shift+Tab` changes how
often it asks:

| Level | What runs without asking |
|---|---|
| `Interactive` (default) | Safe operations, such as reading and searching, and shell commands you allowlisted |
| `AutoPlan` | The same, plus, once you approve a plan, changes to the files it lists |
| `FullAuto` | Everything, except what an [Architect / Editor](docs/guides/ARCHITECT_GUIDE.md) proposal does not cover, and git commands that can destroy work. Use with care |

The rules in `[security]` (`deny_tools`, `deny_paths`, `allow_bash`) apply at
every level. `crustly run --auto-approve` skips approvals for one-shot runs.

📖 [Security model](docs/guides/SECURITY_MODEL.md) · [Report a vulnerability](SECURITY.md)

## Documentation

| Topic | Guides |
|---|---|
| Setup | [Configuration](docs/guides/CONFIGURATION_GUIDE.md) · [Build notes](docs/guides/BUILD_NOTES.md) · [Debug logs](docs/guides/DEBUG_LOGGING.md) |
| Models | [Ollama](docs/guides/OLLAMA_GUIDE.md) · [Strata](docs/guides/STRATA_GUIDE.md) · [LM Studio](docs/guides/LM_STUDIO_GUIDE.md) · [llama.cpp](docs/guides/LLAMA_CPP_GUIDE.md) · [Qwen](docs/guides/QWEN_INTEGRATION.md) · [Hardware](docs/guides/REFERENCE_MODELS.md) |
| Using Crustly | [User guide](docs/guides/README_USER_GUIDE.md) · [Prompting](docs/guides/PROMPT_BEST_PRACTICES.md) · [Plan mode](docs/PLAN_MODE_USER_GUIDE.md) · [Ask and Code](docs/guides/ASK_CODE_GUIDE.md) · [Architect / Editor](docs/guides/ARCHITECT_GUIDE.md) · [Undo & commits](docs/guides/GIT_GUIDE.md) · [Images](docs/guides/IMAGES_GUIDE.md) · [Skills](docs/guides/SKILLS_GUIDE.md) · [Memory](docs/guides/MEMORY_GUIDE.md) |
| Project | [Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md) · [Architecture](docs/ARCHITECTURE.md) |

## Contributing

Issues and pull requests are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md).

```bash
cargo test --features openai,aws-bedrock,ollama,profiling
cargo clippy --lib --bins --tests --features openai,aws-bedrock,ollama,profiling -- -D warnings
cargo fmt --all -- --check
```

Avoid `--all-features`: it also turns on GPU backends that each need their own SDK.

## License

[FSL-1.1-MIT](LICENSE.md): the Functional Source License, which becomes MIT two
years after each release.

Thanks to Crush, which inspired the first versions of Crustly, and to the
Ratatui community.

*Why "Crustly"? Like a croissant: flaky layers, crusty outside, soft inside.* 🥐
