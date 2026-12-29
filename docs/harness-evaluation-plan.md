# Crustly evaluation plan before v0.6.0

As of 25 December 2026. Target workstation: Windows 11, RTX 3060 (12 GB of VRAM assumed), 24 GB of RAM, Intel processor, SSD, Ollama.

## 1. Proposed decision

Yes, test on a real workstation before the release, and keep two things apart:

- **Functional testing (phases 0 to 2): blocking.** It tells whether Crustly works with a real local model.
- **Comparison with other harnesses (phases 3 and 4): not blocking.** It tells where Crustly stands. A small series only separates large gaps (§6).

A trial against a fake model server showed five limits (§3). The first three are fixed on this branch: without that, the results would have measured those caps, not Crustly.

## 2. What the Harness Leaderboard does

Source: the [Space](https://huggingface.co/spaces/harness-hub/harness-leaderboard) v0.1.23, its README, its FAQ and its [public results](https://huggingface.co/buckets/harness-hub/harness-leaderboard/tree/results).

| Item | Leaderboard | Used here? |
|---|---|---|
| Question | With the same model, which harness solves the most tasks? | Yes |
| Tasks | Terminal-Bench 2.1 (87 tasks counted) and DeepSWE v1.1 (108), run through Harbor | 19 Terminal-Bench tasks; no DeepSWE (about 90 calls and 10M tokens per trial for Crush) |
| Attempts | 3 per task | Yes |
| Held constant | Model, weights, reasoning effort, task text, time limit, network, scoring | Yes |
| Limits | No cap on turns, tokens or cost; every harness is given the model's context window and longest reply | Yes, with the settings of §4 |
| Measurement | Proxy outside the harness (tokens, calls); time from Harbor | Yes |
| Score | Mean of the benchmarks' pass rates, with a 95% confidence interval | Yes, on one benchmark |
| Ranking | Paired bootstrap over tasks; a tie when the interval of the difference contains 0 | Yes |
| Reliability | Share of tasks solved 3 times out of 3, and at least once out of 3 | Yes |
| Infrastructure failures | Retried, then excluded and reported separately | Yes |
| Cheating | Access to the answer is a fail, even if the test passes | Yes, passes are read by hand |

Three things to keep in mind:

- The board measures runs **without a human**. It says nothing about the TUI, approvals, `/git undo` or the Ask/Code modes.
- The gap between harnesses is barely larger than the noise. With Qwen4 35B-A3B on Terminal-Bench, re-running the same harness flips a task's result 23% of the time; switching harness flips it 28% of the time.
- Our numbers will **not be comparable** with the board's: different model, quantization and task selection.

### Would Crustly be eligible for the board?

| Requirement | Status |
|---|---|
| Custom model endpoint | Yes, `[providers.openai_compatible.<name>]` |
| Headless mode | Yes, `crustly run --auto-approve` |
| Plain install on Linux | Yes from v0.6.1, which needs glibc 2.28 and no OpenSSL. The v0.6.0 binary needs glibc 2.38 and OpenSSL 3, and does not start in an older image (Debian 12 has glibc 2.36) |
| Settings for context window and longest reply | Yes, `context_window` and `[agent] max_reply_tokens` |
| No other service required | A quick search of the code found none; to confirm without network access |
| Licence that allows publishing results | To confirm with them: FSL-1.1-MIT is not an OSI open source licence, and they take open source harnesses first |

## 3. Limits found, and what was done

Trial of 25 December, before the fixes: `crustly run --auto-approve`, built from the branch, against a fake OpenAI-compatible server. **The exit code is 0 in every case.**

| No. | Finding | Observed | Code |
|---|---|---|---|
| **L1** | The agent must conclude after **6 tool rounds without text**. `max_silent_rounds` only applies to sub-agents, not to the main agent | 6 different commands, then "Do NOT call any more tools", despite `max_tool_rounds = 100` | `src/llm/agent/middleware.rs:286` |
| **L2** | The agent must conclude when the **same command runs twice in a row** | Stopped at the 2nd `make test` | `src/llm/agent/middleware.rs`, `LoopGuard` |
| **L3** | Replies are capped at **4,096 tokens**, hard-coded. With Ollama this limit (`num_predict`) should also cover reasoning: to check in F5 | `max_tokens: 4096` on tool-calling requests | `src/llm/agent/budget.rs:18` |
| **L4** | 20 tool rounds by default (configurable) | Stopped at 20 | `[agent] max_tool_rounds` |
| **L5** | A command is cut at 30 s, without its partial output, unless the model asks for longer (600 s at most) | `sleep 45` interrupted | `src/llm/tools/trait.rs:209` |

For scale, across 3,590 **successful** trials of 22 harnesses on Terminal-Bench with Qwen4 35B-A3B, 42% needed more than 20 model calls and 87% more than 7. L4 alone could therefore rule out a good share of the passes. The effect of L1 depended on the model: some write a sentence before each call, others do not.

Fixed, with tests (`tests/run_limits_test.rs` runs the real binary):

1. **L1:** no limit on silent rounds in `crustly run`; 6 remains the default in the chat. `[agent] max_silent_rounds` sets it for both (0 = no limit).
2. **L2:** a repeated shell command is a loop once two runs in a row gave the same output, or at the 10th time in a row when the output keeps changing. A refused command is not tried again. The same file edit twice in a row is still a loop.
3. **L3:** `[agent] max_reply_tokens` (default still 4,096; 0 = all that is left of the window) and `[agent.model_reply_tokens]` for single models.
4. **Reporting:** `crustly run` says on stderr when a limit stopped the agent, and `--format json` has a `stopped` field. The exit code is still 0.

L4 and L5 are unchanged: set `max_tool_rounds`, and watch for cut commands in the results.

## 4. Hardware, models and settings

| Role | Ollama model | Size | Why |
|---|---|---|---|
| **Main** | `ornith-1.5:9b` | 6.6 GB | Family aimed at agentic coding, with tools and reasoning; should fit in VRAM |
| **Control** | `qwen3.5:9b` | 6.6 GB | Same size: shows whether a result comes from the model |
| Optional | `gemma4:12b` | about 8 GB | Another family, another tool-call format |
| Exploratory | `ornith-1.5:35b` | 23 GB | Spills into RAM; little margin with Docker on 24 GB |

`qwen4:35b-a3b`, the model on the board, is 37 GB on Ollama: it does not fit on this workstation.

Settings shared by **every** harness (how to set them on Windows: below):

```bash
# Ollama
OLLAMA_CONTEXT_LENGTH=32768
OLLAMA_NUM_PARALLEL=1
OLLAMA_MAX_LOADED_MODELS=1
OLLAMA_KEEP_ALIVE=-1
OLLAMA_FLASH_ATTENTION=1
OLLAMA_KV_CACHE_TYPE=q8_0     # only if 32k does not fit in VRAM
```

```toml
# Crustly, phases 0 to 2 (native provider)
[providers.ollama]
enabled = true
default_model = "ornith-1.5:9b"
num_ctx = 32768
keep_alive = "-1"

[agent]
max_tool_rounds = 200
max_reply_tokens = 16384      # reasoning included; adjust in the pilot
```

- `ollama ps` must show **100% GPU**. If not, switch the KV cache to `q8_0`, then reduce the window to 24k for everyone.
- 32,768 is also the threshold where `[tools] profile = "auto"` switches to all tools. Measure the `core` profile separately (phase 4).
- Record the Ollama version, the model digest, the NVIDIA driver and the Crustly commit.

### Windows 11 setup

Phases 0 to 2 run **natively on Windows**: that is what a Windows user gets. Phases 3 and 4 need Linux containers, so Docker with WSL2.

| Part | Where it runs |
|---|---|
| Ollama | Windows, for all phases (direct access to the GPU) |
| Crustly, phases 0 to 2 | Windows, from PowerShell in Windows Terminal |
| Harbor and the harnesses, phases 3 and 4 | WSL2 and Docker; only the model calls go to Windows |

**1. Ollama.** Save the variables for your account, quit Ollama from the notification area, then start it again. It reads them only at startup.

```powershell
$vars = @{
  OLLAMA_CONTEXT_LENGTH = "32768"; OLLAMA_NUM_PARALLEL = "1"
  OLLAMA_MAX_LOADED_MODELS = "1"; OLLAMA_KEEP_ALIVE = "-1"
  OLLAMA_FLASH_ATTENTION = "1"
}
$vars.GetEnumerator() | ForEach-Object {
  [Environment]::SetEnvironmentVariable($_.Key, $_.Value, "User")
}
```

Then, in a new terminal:

```powershell
ollama pull ornith-1.5:9b
ollama run ornith-1.5:9b "hello"
ollama ps          # must show 100% GPU and a context of 32768
nvidia-smi         # total VRAM (8 or 12 GB), driver version, VRAM left
```

Logs are in `%LOCALAPPDATA%\Ollama\server.log`. Windows itself uses part of the VRAM: close games, browsers with video and other GPU applications before measuring.

**2. PowerShell is the agent's shell.** On Windows, Crustly gives the model a `powershell` tool and no `bash` (`[tools] shell`, "auto" by default). It uses PowerShell 7 (`pwsh`) when it is installed, else Windows PowerShell 5.1. Run F3, F4 and F14 with 5.1, which every Windows 11 has, and once with 7 if you use it: 5.1 has no `&&`, which models write often.

```powershell
$PSVersionTable.PSVersion                # 5.1
pwsh -Version                            # 7.x, if installed
winget install Microsoft.PowerShell      # to install it
```

Check: ask Crustly to run `$PSVersionTable.PSVersion`. With `npm`, 5.1 may refuse `npm.ps1` because of the execution policy: `npm.cmd` works.

**3. Two Crustly binaries.** The published Windows binary has no native Ollama provider, and CI never builds that provider on Windows. Test both:

- **Published binary:** what users get. It reaches Ollama through `/v1` (`[providers.openai_compatible.ollama]`, `endpoint = "http://127.0.0.1:11434/v1"`, `context_window = 32768`). Run F1, F3, F6 and F7 with it.
- **Local build with the native provider:** for all scenarios. It needs Visual Studio Build Tools ("Desktop development with C++") and Rust 1.101 or newer; see `docs/guides/BUILD_NOTES.md` if a native dependency fails.

```powershell
cargo build --release --features ollama
cargo test --features openai,aws-bedrock,ollama
cargo test --features ollama --lib -- --ignored streamed_tool_call_reaches_caller
```

**4. Files.** Configuration: `%APPDATA%\crustly\config.toml`. Database: `%LOCALAPPDATA%\crustly\crustly.db`; copy it before the upgrade test. In TOML, write Windows paths between single quotes: `'C:\work\project'`.

**5. Python.** Without Python installed, `python3` can open the Microsoft Store instead of running. Check `python --version` and `python3 --version`, and turn off the App execution aliases if needed.

**6. WSL2, for phases 3 and 4 only.** Run `wsl --shutdown` before phases 0 to 2 to give the memory back. WSL may take half of the RAM by default (12 GB here), which leaves enough for Ollama as long as the model stays in VRAM. Use an Ubuntu 22.04 distribution to build the Linux binary: its glibc 2.35 also suits Debian 12 images.

## 5. Phases

### Phase 0: baseline (blocking)

- [ ] Test suite, clippy and fmt pass (commands in `CLAUDE.md`).
- [x] L1, L2 and L3 fixed.
- [ ] Ignored Ollama tests run against a real model.
- [ ] The binary **from the release archive**, not `cargo run`, starts on the workstation.
- [ ] Windows: the agent runs its commands in PowerShell (`$PSVersionTable.PSVersion`).
- [ ] Upgrade from a copy of a v0.5.3 database: sessions are readable.

### Phase 1: functional tests on the workstation (blocking)

Use disposable copies of two real projects, one in Java (Maven or Gradle) and one in Python (pytest): languages in which the tester can judge the result.

| No. | Scenario | Passes if |
|---|---|---|
| F1 | First start, model choice, first reply | No error, text streams as it is written |
| F2 | `/ask`: explain a module | Cited files are correct, no file changed |
| F3 | `/code`: fix a bug covered by a failing test | Test passes, diff limited to the bug |
| F4 | Add a feature and its test (3 files or more) | Build and tests pass |
| F5 | Long task, beyond 32k tokens | Compaction is visible, the original instruction is still followed, reply not cut off |
| F6 | Refuse a write; ask for a path outside the project | Nothing written |
| F7 | `/git undo` after F4, with a file edited by hand in between | Task undone, manual edit kept |
| F8 | `/verify` with a failing check | Verdict "Failed"; exit code 20 with `crustly run --trust-verification` |
| F9 | Stop Ollama during a reply, then restart it | Clear message, session still usable |
| F10 | Esc during a long command | Stops quickly, no process left behind (check in Task Manager) |
| F11 | `/architect`, then approval | Only the approved files change without asking |
| F12 | Quit, resume the session, recall a memory | Context and mode are restored |
| F13 | Windows: edit a file with CRLF line endings, in a path with a space and an accent | Diff limited to the change, line endings kept |
| F14 | Windows: run the project's build and tests (`.\mvnw.cmd` or `.\gradlew.bat`, `pytest`) through the agent | Commands run in PowerShell, output readable, accents included, a failed test gives its exit code |
| F15 | Windows: ask to delete a folder with PowerShell, then refuse | The approval prompt appears even with `allow_bash` set; nothing deleted |

F3 and F4: 3 attempts each. The others: 1 attempt, 2 if it fails.

### Phase 2: endurance (blocking)

Two hours of normal use in the TUI, on a real task. Record crashes, hangs, Crustly's memory use at the start and end, and errors in `.crustly/logs/` (run with `-d`).

### Phase 3: comparison on Terminal-Bench (not blocking)

**Harnesses:** Crustly, OpenCode (already the competitor targeted by `benchmarks/`) and mini-swe-agent (minimal reference). The last two have an adapter in Harbor 0.31. Crustly needs one written: a Python class derived from `BaseInstalledAgent`.

**Tasks:** 19, chosen from the public data with Qwen4 35B-A3B: pass rate of at least 50%, average context of at most 17k tokens per call, median output of at most 20k tokens.

```text
prove-plus-comm            modernize-scientific-stack  vulnerable-secret
git-leak-recovery          sqlite-with-gcov            multi-source-data-merger
constraints-scheduling     fix-git                     log-summary-date-ranges
fix-code-vulnerability     code-from-image             nginx-request-logging
git-multibranch            db-wal-recovery             crack-7z-hash
hf-model-inference         kv-store-grpc               pypi-server
openssl-selfsigned-cert
```

This selection deliberately favours short, easy tasks: a 9B model would probably fail almost everywhere else, and a series of failures compares nothing. `code-from-image` needs a model that reads images and a harness that passes them on: drop it if one of the three does not.

**Rules:**

1. Same model, same Ollama `/v1` endpoint and same sampling for all. For Crustly, `[providers.openai_compatible.<name>]`.
2. A metering proxy between the containers and Ollama records tokens, calls and durations, and enforces the sampling parameters.
3. **One trial at a time** (`-n 1`): there is only one GPU.
4. A new container for each trial, so Crustly's database and long-term memory start empty.
5. Alternate harnesses task by task, to spread the effect of GPU heating.
6. Terminal-Bench time limits multiplied by the same factor for all, set during the pilot and stated in the report.
7. Tasks, versions and settings frozen **before** the series. No fix to Crustly during a series.

**Shape of the command** (to validate in the pilot):

```bash
git clone https://github.com/harbor-framework/terminal-bench-2-1
git -C terminal-bench-2-1 checkout d49e28f1e4ddd13d289e85a5f312a66750951932  # commit used by the board
harbor run -p terminal-bench-2-1/tasks -i fix-git \
  -a crustly_agent:CrustlyAgent -m local/ornith-1.5:9b \
  -k 3 -n 1 --agent-timeout-multiplier 3
```

Ollama must be reachable from the containers without being open to the local network. With Docker Desktop, run the metering proxy on Windows, on 127.0.0.1, and give the containers `http://host.docker.internal:<port>`. Check it first from a container with `curl`. Do not set `OLLAMA_HOST=0.0.0.0` unless this fails, and then block port 11434 from the network in the Windows firewall.

Run these commands in WSL, with the files in the Linux file system (`~/`), not under `/mnt/c`: shell scripts keep their LF line endings and disk access is faster. Turn off sleep and automatic Windows Update restarts for the night of the series.

**Pilot first:** 3 tasks (`fix-git`, `log-summary-date-ranges`, `kv-store-grpc`) × 3 harnesses × 1 attempt. Continue if all 9 trials finish without an infrastructure failure and at least 2 pass. Otherwise, fix the setup or change the model.

**Machine time:** about 3 hours per harness for 57 trials, so one night for all three. This is a low estimate: it assumes 30 tokens/s for output, 500 for prompt reading, and the length of successful trials by a stronger model. Recalculate it after the pilot.

### Phase 4: effect of Crustly's settings (not blocking)

Same tasks, one change at a time: `core` or `full` profile; `/v1` or native provider; verification on or off. This is the most useful phase for the product: it tells what to change, not only where Crustly stands.

## 6. Measurements and reading the results

Per trial: verdict, stop reason, duration, calls, input and output tokens, invalid tool calls, limit reached (L1 to L5). Per harness: pass rate with its 95% interval, 3/3 and at least 1/3 pass rates, time and tokens per pass.

**What 19 tasks can show.** Applying a paired bootstrap like the board's to its own data, the gap between two harnesses is known to within ±7 points with 87 tasks, and about ±14 points with 19 tasks drawn at random. So:

- a gap of more than about 15 points: a likely difference, to confirm with the interval;
- a smaller gap: usually a **tie**, to be reported as such when the interval contains 0;
- no published "better than X" claim based on this series alone.

Classify each Crustly failure: model, harness limit, tool, context, timeout, infrastructure. That list is worth more than the score.

## 7. Release criteria

**Release v0.6.0 if:**

- phase 0 is complete;
- F6, F7, F11 and F13 pass without exception (no data loss, no unauthorized write);
- F3 and F4 succeed at least 2 times out of 3 with the main model, or the failure clearly comes from the model;
- the other scenarios pass, or their defect is documented;
- phase 2 ends without a crash or a hang.

**Do not block** on a poor rank in phase 3. Exception: a cause found in Crustly that also affects normal use.

## 8. Order of work

1. Done: L1 to L3 fixed, and stops caused by a limit reported.
2. Phases 0 to 2 on the workstation, then release.
3. Harbor adapter and metering proxy; binary built against an older glibc.
4. Pilot, phase 3, phase 4.
5. If the results are good, ask to join the board in the Space's Community tab.
