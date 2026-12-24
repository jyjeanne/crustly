# TUI Redesign — Technical Specification v5

| Field | Value |
|---|---|
| Status | Lots 1 to 4 implemented |
| Version | 5.7 (lot 4b delivered) |
| Date | 23 December 2026 |
| Target project | Crustly 0.6.0, baseline `13ac497b` |
| Supersedes | "Refonte de l'interface TUI — Crustly (v4)", a PDF written against `e662ae5` |
| Language | English |

**Purpose.** Make the terminal interface reliable first, then clearer: approvals that cannot be missed or given by accident, a stable transcript, one place for each piece of information, and the same keys on every screen.

**What this version does.** It checks v4 against the current code, keeps its visual direction, corrects what no longer holds, and fills the gaps that would have stopped the implementation. It stands alone: v4 is not needed to implement it, except to see its colour figures.

### Evidence legend

| Tag | Meaning |
|---|---|
| **[Src]** | Read in the source at the baseline. |
| **[Run]** | Reproduced by a test run against the baseline. The tests were throwaway; §11 asks for permanent ones. |
| **[v4]** | Decided in v4 and kept. |
| **[Decision]** | Decided here, because v4 was silent or conflicts with the code. |

## 1. Result of the comparison with v4

Thirteen commits separate `e662ae5` from the baseline. Two change what the interface must show: the authorization rewrite (`7251737e`, `aa53735c`) and the Architect / Editor workflow (`ad9eef1a`).

### 1.1 What v4 says that is wrong today

| # | v4 | Current code | Here |
|---|---|---|---|
| C-01 | `AutoPlan` asks for shell, file writes, code execution and system changes. | It spares a prompt only for edits to files listed in an approved plan that is running. Otherwise it behaves like `Interactive`. **[Src]** `authorization.rs`, `gate` | §6.4 |
| C-02 | In `FullAuto`, destructive git commands still ask, "in every mode". The Plan screen says so to the user. | Nothing asks in chat or in a plan. A destructive command asks only while an approved Architect proposal is applied. **[Src]** | v4 is right about the target, not about today's code. The confirmation comes with the Git work, in its own policy layer. Until then the interface states what the code does (§6.4, Q-1). |
| C-03 | 16 application modes. | 17: `Proposal` was added. **[Src]** | §7.7 |
| C-04 | The approval card has `y`/`a`, `n`/`d`, `v`. | A call outside an approved proposal also offers `R`, which stops the editor to revise the proposal. **[Src]** `outside_proposal` | §6.3 |
| C-05 | The file picker loses its selection from the 13th item. | From the 9th, at 80×24. **[Run]** | §7.4 removes that screen |
| C-06 | `y` approves a plan. | On a proposal whose files changed, `y` already means "go on anyway", chosen to differ from the approval key. **[Src]** `handle_proposal_key` | That confirmation becomes `g` (§7.7) |
| C-07 | Every text colour passes WCAG AA. | True on `bg` and `surface`. On the selected row, whose background is `border`, `accent` has 4.0:1 and `accent_soft` 4.2:1. | New `selection` token (§9) |
| C-08 | "391 hard-coded colours". | 403 uses of `Color::` in `src/tui`, 365 of them in `render.rs`, tests included. **[Src]** | §9 |

### 1.2 What v4 did not see

| # | Finding | Consequence for the design |
|---|---|---|
| G-01 | When a reply ends, the streamed text is replaced by the text of the **last model call** only. What the model wrote between tool calls disappears. **[Src]** `complete_response`, `final_text_and_thinking` | An anchored view cannot stay still, and tool lines have nowhere to live. Needs a structured transcript (§5.2). |
| G-02 | Tool calls are not stored. Only a text summary is, in `messages.tool_log`. The `tool_executions` table is never written. **[Src]** | A reloaded session cannot show tool lines. It shows the summary (§5.2). |
| G-03 | Text travels on its own channel, `chunk_tx`. **[Src]** | Tool events on a second channel could arrive out of order with the text. One ordered channel carries both (§8.1). |
| G-04 | An approval request does not name its session, and appears over whichever session is open. **[Run]** | The request gains a session and a requester (§6.2). |
| G-05 | When the request behind a prompt is cancelled, the prompt stays on screen. **[Run]** | Requests whose channel is closed are removed (§6.2). |
| G-06 | The message queue would race with a plan: the end of a reply starts the next task. **[Src]** `execute_next_plan_task` | The queue waits for the end of the plan (§5.4). |
| G-07 | Opening either model dialog resets the state of the running download. **[Src]** `open_model_download`, `open_llama_cpp_models` | Harmless today, because closing aborts the download. It must go before downloads run in the background (§7.8). |
| G-08 | A `.part` file does not record its URL. **[Src]** `download_model` | "Enter resumes" cannot work after a restart, and two files with one name would be mixed. Needs a sidecar file (§7.8). |
| G-09 | The provider's error reaches the interface as text. **[Src]** `TuiEvent::Error(Uuid, String)` | `refused` in Settings needs the error category (§8.1). |
| G-10 | The configuration does not remember which file set a key. **[Src]** `from_trusted_layers` | The `project` mark in Settings needs it (§7.14). |
| G-11 | MCP servers are registered through `&mut ToolRegistry`, which is shared afterwards. **[Src]** | Reconnecting follows the rule of a model switch: only while nothing runs (§7.12). |
| G-12 | `ratatui-textarea` 0.9.5 wraps text but keeps the count of wrapped lines private. **[Src]** | The input height needs its own measure (§5.4). |

## 2. Defects to fix first

They exist today and would survive a purely visual redesign.

| # | Defect | Evidence |
|---|---|---|
| D-01 | At 80×24 the approval dialog is cut before its command and its keys. It fits at 120×30: height is what is missing. | **[Run]** `render_approval` |
| D-02 | A letter typed as the request appears answers it: `a` and `y` approve, `d` and `n` deny. | **[Run]** `handle_approval_key` |
| D-03 | A second request overwrites the first, whose channel closes and whose tool fails. | **[Run]** `handle_approval_requested` |
| D-04 | `Ctrl+H` or `Ctrl+L` then `Esc`, or `Ctrl+N` alone, hides a pending request. It expires after 5 minutes. v4 listed `Ctrl+H` only. | **[Run]** `handle_key_event` |
| D-05 | The end of a download or a model switch hides a pending request in the same way. | **[Run]** `switch_mode(AppMode::Chat)` |
| D-06 | After an answer the interface returns to the chat, not to the screen the user was on. | **[Run]** (Memories) |
| D-07 | `Ctrl+C` on a request neither answers it nor cancels the run. | **[Run]** `handle_ctrl_c` |
| D-08 | `Enter` during a reply empties the input. Nothing is sent and nothing is said. A skill such as `/review` is lost the same way. | **[Run]** `send_message_on` |
| D-09 | Scroll is counted from the bottom, so text being read slides while the reply grows. The first fragment, the end of the reply and every system note jump to the bottom. | **[Run]**, **[Src]** |
| D-10 | `Ctrl+K` deletes the session's messages from the database, with no confirmation and **from any screen**. | **[Run]** `clear_session` |
| D-11 | A `t` typed first in an empty message is swallowed: "the" becomes "he". It toggles the thinking block, even when there is none. | **[Run]** `handle_chat_key` |
| D-12 | Sessions and Ollama models do not scroll: the selection leaves the screen. Skills, MCP and `.gguf` files share the design. | **[Run]** (Sessions), **[Src]** |
| D-13 | The plan scrolls by number of tasks, not of lines. With 8 tasks the last is unreachable. | **[Run]** `handle_plan_key` |
| D-14 | `Enter` in the Ollama download dialog ignores the highlighted suggestion. | **[Run]** |
| D-15 | A stopped Ollama shows an empty list, like an Ollama without models. | **[Src]** `fetch_installed_models` |
| D-16 | At 80 columns the header cuts off the context gauge. | **[Run]** `render_header` |
| D-17 | `Esc` in a model dialog aborts the download and closes the dialog. | **[Src]** |
| D-18 | Help omits `Ctrl+D`, `Ctrl+I`, `/remember`, `/forget`, `/memory`, `/memories`, `/skills`, `/mcp` and the keys of a proposal. | **[Src]** |
| D-19 | Rendering reads the disk on every frame: `is_dir()` per file in the picker, a GGUF header in Model info. | **[Src]** |

## 3. Principles

1. **Nothing important is cut.** When room is short, secondary information goes, never an action or a command to approve.
2. **The input belongs to the user.** No event erases, sends or interprets what they type.
3. **Reading is stable.** Text on screen moves only when the user follows the end.
4. **Each piece of information has one place.** Mode in the status bar, context in the header, details in the drawer.
5. **Colour is never alone.** A symbol or a word carries the same meaning.
6. **One closed frame at a time,** around the active element: input or approval.
7. **The interface describes permissions, it never decides them.** `authorization::gate` decides; the texts follow it.

## 4. Layout

Labels stay in English, like the current interface.

```text
◆ crustly  main  qwen2.5-coder-7b                     ⠹ 12s   ctx ██████░░░░ 62%

▎ you  10:42
▎ Replace the unwrap() calls in parse_statement with typed errors.

▎ crustly  10:42
▎ ✓ read src/parser.rs · 142 lines
▎ ✓ edit src/parser.rs · +6 −3
▎ parse_statement now returns ParseError instead of panicking.
▎ ⠹ bash cargo test --lib · 12s

╭──────────────────────────────────────────────────────────────────────────────╮
│ Add tests for unexpected end of file█                                        │
╰ / commands   @ files   Alt+Enter newline ────────────────────────────────────╯
 Interactive  Shift+Tab mode                           Esc interrupt   F1 help
```

### 4.1 Zones

| Zone | Height | Content |
|---|---|---|
| Header | 1 (4 today) | Session, branch, model, activity, context |
| Transcript | The rest, at least 3 | Messages, tools, pending plan |
| Dock | Input: 3 to 10. Approval: 5 to half the terminal | Input or approval card |
| Status | 1 | Mode, notice, keys |

The transcript's minimum wins over the dock's preferred height. At the smallest supported size (10 rows) the dock therefore has at most 5 rows, which is exactly what an approval needs (§6.1).

### 4.2 Breakpoints

| Terminal | Drawer | Header | Keys in the status bar |
|---|---|---|---|
| ≥ 110 columns and ≥ 16 rows | Docked, 32 columns | Complete | 4 |
| 60–109 columns and ≥ 16 rows | Over the transcript, on demand | No session title, no engine | 2 |
| < 60 columns or < 16 rows | Unavailable | Model and context | Mode and `F1` |
| < 40 columns or < 10 rows | — | `Terminal too small` | None |

- Opening or closing the drawer by hand overrides the automatic choice until the application exits.
- "Too small" with an approval pending: the message says so, and only `Esc` (deny) works. **[Decision]**

```rust
pub const DOCK_MIN_WIDTH: u16 = 110;
pub const DRAWER_WIDTH: u16 = 32;
pub const DRAWER_MIN_HEIGHT: u16 = 16; // absent from v4's code, present in its table
```

## 5. Zones in detail

### 5.1 Header

When room is short, elements go in this order: engine, session title, git branch, gauge bar, end of the model name. The percentage and the activity always stay.

- **Gauge:** green below 70 %, yellow from 70 %, red from 90 % or when `overhead_is_tight()`. These are today's thresholds.
- **Activity:** elapsed time during a reply; `● waiting for you` during an approval; nothing at rest.
- **Cost:** only when above zero, in the drawer and in Model info.
- **Download:** `↓ 41%` from 60 columns; two downloads show `↓2` and the combined percentage; a failure shows `↓ !`.
- **Mode, working directory, tokens per second:** not in the header. The status bar, the drawer and Model info carry them.

### 5.2 Transcript

**Structure.** `DisplayMessage.content: String` becomes a list of blocks. **[Decision, from G-01 and G-02]**

```rust
enum TranscriptBlock {
    Text(String),
    Tool(ToolLine),   // updated in place through its call id
}
```

- A reply gets its transcript id when the request is sent, and keeps it. The database id arrives at the end and is stored beside it.
- At the end of a reply, the blocks shown during streaming stay. The final text replaces the last `Text` block if it differs. Notices (interrupted, limit reached) are added after it.
- A reloaded session shows the stored final text, preceded by one muted line made from `messages.tool_log`. Arguments and outputs are not stored, and no migration is needed (Q-3).

**Rendering.**

- A coloured bar `▎` precedes every row of a message, wrapped rows included. Text is therefore wrapped at `width − 2` before the bar is added; `Paragraph::wrap` alone loses the bar on the second row.
- A finished tool takes one row: symbol, name, target, result. A failed tool shows `✗` and the last 3 lines of its output. A denied tool shows `✗ denied`.
- More than three consecutive successful reads or searches merge: `✓ 6 reads · 2 searches`. A call in progress is never merged.
- `MessageLineCache` stays. Its key gains the width and the theme.
- Ferris, Rust's crab, is drawn in red (226, 58, 42) by `components/ferris.rs`. The red is for the drawing only; errors keep `danger`. The large sprite walks on the welcome screen.
- During a reply, one activity row replaces today's four animated rows. It is fixed above the input, outside the scrolling transcript, and starts with `ferris::mini()` instead of a spinner. The text beside it always says the same thing:

| Mood | When | Drawing |
|---|---|---|
| `Working` | During a reply | `V(o o)v`, waving |
| `Asking` | An approval waits | `V(o o)V`, still |
| `Happy` | 2 seconds after a reply | `\(^ ^)/` |
| `Sad` | 2 seconds after a failure | `v(x x)v` |

  Then the row clears. It uses the existing 100 ms `Tick`, with no timer of its own.

**Scrolling.**

```rust
enum ScrollState {
    /// Follows the newest output.
    Follow,
    /// Keeps this place at the top of the view.
    Anchored { entry: Uuid, line: isize, row: usize },
}
```

- `line` is a line before wrapping, counted from the first line of the entry's text, so that a thinking line added above it at the end of a reply does not move the view, and `row` a wrapped row inside it, so the anchor survives a resize. v4's single `row` did not. **[Decision]**
- `PgUp` anchors. `PgDn` down to the end, `Ctrl+End` or sending a message follows again.
- An anchored view does not move for a fragment, a system note, an approval, an error or the end of a reply. `↓ new output` appears at the bottom of the transcript.
- If the anchored entry no longer exists (session cleared or changed), the view follows.

### 5.3 Drawer

It informs and never asks for an action. An empty section is not shown.

| Section | Source today | To add |
|---|---|---|
| Context: used, window, profile, tool count | `context_usage()` | Nothing |
| Session: directory, tokens, cost | `working_directory`, `total_tokens()`, `total_cost()` | Nothing |
| Compactions | Database only (`compaction_records`) | `ContextCompacted` |
| Sub-agents | `SubAgentManager`, internal to the agent | `SubAgentChanged` |
| Changed files | None | Derived from `ToolFinished` |
| Downloads | Dialog state | The shared state of §7.8 |
| Git branch (header) | None | Read outside rendering, at startup and after each tool that is not read-only |

Changed files lists what Crustly's file tools changed during this run of the application. It does not claim to be `git status`: a file changed by a shell command is not in it. **[Decision]**

### 5.4 Input

- Full width, 1 to 8 rows of text plus borders, at most a third of the terminal. Long lines wrap; today they scroll sideways and the height ignores them.
- Keep the `TextArea` widget, with `WrapMode::WordOrGlyph`.
- Hints sit in the bottom border and take no row.
- `/` and `@` open the menus of §7.4.

```rust
/// `visual_rows`: rows after wrapping, not `textarea.lines().len()`.
pub fn input_rows(visual_rows: u16, term_height: u16) -> u16 {
    let max = (term_height / 3).saturating_sub(2).clamp(1, 8);
    visual_rows.clamp(1, max) + 2
}
```

`visual_rows` has no public accessor in `ratatui-textarea` 0.9.5 (G-12). Take `screen_cursor().row + 1` from a clone whose cursor was moved to the end (`CursorMove::Bottom`, then `End`), after the wrap width is known. If the width is not known before the first draw, keep the last measured one. Do not reimplement the wrapping: two algorithms would disagree. **[Decision]**

**Message queue.**

- `Enter` during a reply queues the message: `1 queued · ↑ to edit`. Messages leave one at a time, in order, at the end of each reply.
- `↑` on an empty input takes back the last queued message.
- The queue belongs to its session, and leaves only while that session is open.
- While a plan or an Architect run is in progress, the queue waits for its end, not for the end of a task (G-06).
- If the reply is interrupted or fails, everything queued returns to the input, before the current draft and separated from it by a blank line.
- A command that only opens a screen or saves a memory (`/memories`, `/remember`) runs at once, as today. A command that calls the model (`/review`, a skill) is queued.

A queued message leaves in the mode (Ask or Code) the input showed when it was queued, with the images attached to it then. The queue also waits while a plan, a proposal or a commit is reviewed, a confirmation is asked, or an image is being read. **[Decision]**

### 5.5 Status bar

| State | Keys, by priority |
|---|---|
| Idle | `F1 help`, `Enter send`, `Ctrl+T drawer`, `Ctrl+Y copy` |
| Reply in progress | `Esc interrupt`, `F1 help`, `Enter queue`, `Ctrl+T drawer` |
| Anchored view | `Ctrl+End latest`, `PgDn down`, `F1 help` |
| Approval | `Esc deny`; the others are on the card |

A notice lasts 3 seconds. An error stays until `Esc` or the next message. A notice shows over an error, which comes back after it: it may ask for a second press. Neither ever hides the mode. An error longer than the bar ends with `…` and is written in full in the transcript.

## 6. Approvals and modes

### 6.1 The card

```text
╭ Permission 1/2 ─────────────────────────────────────────── auto-deny in 4:52 ╮
│ bash  requested by crustly                                                   │
│                                                                              │
│ $ cargo test --lib                                                           │
│                                                                              │
│ Directory ~/dev/miniparse   Scope runs a shell command                       │
│ Draft kept: "Add tests for unexpected end of file"                           │
│                                                                              │
│ y allow once   n deny   v details                                            │
╰──────────────────────────────────────────────────────────────────────────────╯
 Interactive  Shift+Tab mode                                          Esc deny
```

The card is **not a mode**. `AppMode::ToolApproval` disappears: the card is drawn in the dock whenever the queue is not empty, over any screen. No change of screen can hide it, which removes D-04, D-05 and D-06 at the root instead of case by case. **[Decision]**

1. The action row is reserved first. Then, in order: tool and requester, the subject (command, path or URL), why it asks, directory and scope, draft.
2. At the minimum of 5 rows the card holds borders, tool, subject and actions.
3. The subject is shown in full, wrapped. If it does not fit, the card says `+12 lines · v details`, and `y` **opens the details instead of approving**. **[Decision]** Principle 1 forbids approving a command that was not shown. The same goes for the call's other inputs: those without a row on the card are counted in `+N lines`. In the details, `y` then scrolls, and allows only once the end of the call was on screen.
4. Control, zero-width and bidirectional characters in the subject are shown escaped, such as `\u{202e}`. The terminal library drops or reorders them, and the text comes from a model. **[Decision]**
5. `preview` (what the call will do) and `outside_proposal` (why the proposal does not cover it) keep their place, before directory and scope.

### 6.2 The queue

```rust
pub struct ToolApprovalRequest {
    // existing fields, without `requested_at`, plus:
    pub session_id: Uuid,
    pub requester: Requester,        // Main, or SubAgent { description }
    pub shown_at: Option<Instant>,   // set when it reaches the front
}
```

- Requests form a `VecDeque`, with a `1/2` counter. Answering one shows the next, with a new typing delay.
- The 5 minutes start when the request is shown, not when it is queued.
- A request whose `response_tx.is_closed()` is removed on the next tick (G-05).
- The sub-agent's name is a field. The `[sub-agent: …]` prefix added by `labelled` goes away.
- A request from a session that is not on screen names it: `requested by crustly in "Parser errors"`.
- `ToolApprovalInfo` carries the session and the requester from the agent; `build_approval_callback` copies them.

### 6.3 Keys

| Key | Effect |
|---|---|
| `y` or `a` | Allow once |
| `n` or `d` | Deny |
| `Esc` | Deny, at once |
| `v` | Details (§7.6) |
| `r` | Only outside an approved proposal: deny, stop the editor and revise |
| `Ctrl+C` | Deny every request of this run and cancel it; a second press quits |
| `PgUp` `PgDn` | Scroll the transcript |
| `F1` | Help, over the card |

`Enter` never approves. Other shortcuts that change screen or session are ignored while the card is shown. There is no "allow for the session": that belongs to the permission system.

**Typing delay.** Letters answer only once the card has been visible for 500 ms **and** no key was pressed for 500 ms. Until then the actions are dimmed, and letters and pastes go to the draft: they are what the user was writing. v4 delayed only `y` and `a`, although its own list of defects includes accidental denials. `Esc` and `Ctrl+C` are never delayed. **[Decision]**

### 6.4 Modes

What asks, for a tool that requires approval and that `[security]` did not deny **[Src]**:

| Mode | Chat | Approved plan running | Approved proposal applied | Badge |
|---|---|---|---|---|
| `Interactive` | Everything | Everything | All but the planned edits | Green |
| `AutoPlan` | Everything | All but the planned edits | All but the planned edits | Yellow |
| `FullAuto` | Nothing | Nothing | Unplanned edits and destructive operations | Red |

A git command that can destroy work asks on top of this, in every cell.

- A command listed in `security.allow_bash` does not ask, except a destructive one under a proposal.
- `FullAuto` does not ask before a destructive command such as `rm`, in chat and in plans. This is intended and stays (Q-1).
- The refusals of `[security]` apply in every mode.
- `Shift+Tab` goes from `Interactive` to `AutoPlan` and back, on every screen. A second press within 2 seconds of coming back enters `FullAuto`, so that the mode where nothing asks is never one press too many away. From there, `Shift+Tab` returns to `Interactive`. A change applies to the next call, not to the request on screen.

A single function next to `gate` returns the sentence shown on the Plan and Proposal screens. The interface holds no copy of the rule. **[Decision]**

**Destructive git commands.** The [Git checkpoint specification](git-checkpoints.md) requires a separate, explicit confirmation for each of them: in every mode including `FullAuto`, with `allow_bash`, and inside an approved plan. For git it takes precedence over the Architect / Editor specification of 22 December. **[Decision]**

- The rule belongs to the dedicated git policy layer (`src/git/policy.rs`, asked by `service/git_gate.rs`). Neither `gate` nor the TUI implements it.
- With nobody to answer (`--auto-approve`), the command is refused.
- The sentence of the Plan and Proposal screens says so.
- The approval card appears whenever a request arrives and never tests the mode, so it works in `FullAuto` (AT-16).
- What would be lost comes first on the card, in `danger`. `y` allows nothing before the end of it was on screen, in the card or in the details (GIT-66).

## 7. Screens

| Current mode | Screen | Access |
|---|---|---|
| `Chat` | §4, §5; welcome §7.2 | Default |
| `Help` | §7.3 | `F1`, `/help` |
| `FilePicker` | Menu above the input, §7.4 | `@` |
| `Sessions` | §7.5 | `Ctrl+L`, `/sessions` |
| `ToolApproval` | Card §6, details §7.6 | Automatic, then `v` |
| `Plan`, `Proposal` | §7.7 | `Ctrl+P`, `/plan`, `/architect` |
| `ModelDownload`, `ProviderSwitch` | Models, Ollama tab, §7.8 | `Ctrl+D`, `Ctrl+W`, `/model` |
| `LlamaCppModelPicker` | Models, llama.cpp tab, §7.8 | `Ctrl+G`, `/model` |
| `ModelInfo` | §7.9 | `Ctrl+O`, `/info` |
| `Memory` | §7.10 | `/memories` |
| `Skills` | §7.11 | `/skills` |
| `Mcp` | §7.12 | `/mcp` |
| `ProjectInit`, `ProjectText` | §7.13 | `/init`, `/map` |
| `GitReview` | Files, message and diff of an undo, a commit or a revert ([spec](git-checkpoints.md)) | `/git` |
| `Verify` | Trust in the project's checks ([spec](verification-engine.md)) | Automatic, or `/verify` |
| `Attachments` | The session's images, with a preview ([guide](guides/IMAGES_GUIDE.md)) | `/attach` |
| `Settings` | §7.14 | `/settings` |

### 7.1 Common template

- **Title, 1 row:** `◆ crustly › Screen` on the left; tabs, position or counters on the right, plus the activity if a reply is running.
- **List:** titled groups, one row per item. The chosen row has `▌`, the `selection` background and bold text. Scrolling always follows the selection. One shared component replaces the separate lists.
- **Details:** under the list, or on the right from 110 columns. They follow the selection without a key.
- **Status, 1 row:** the mode, then the keys of the screen. The badge names the chat mode and the Auto Mode (`Code · Interactive`); in Ask, where the Auto Mode has no effect, `Ask · read-only` ([spec](ask-code-modes.md)).

| Key | Effect in every list |
|---|---|
| `↑` `↓`, `PgUp` `PgDn`, `Home` `End` | Move the selection |
| `Enter` | Main action, named in the status bar |
| `/` | Filter; `Esc` clears the filter |
| `n` | Add |
| `x` or `Delete` | Delete, with confirmation |
| `Tab`, `←` `→` | Change tab |
| `F1` | Help, opened on this screen's keys |
| `Esc` | Back to the chat, at the same reading position |

Letters are actions, except in a filter or a text field. A background result never changes the screen: it gives a notice or a note.

**Confirmations.** Every permanent deletion uses one box that names the item, says what is lost and whether it can be recovered. `y` confirms; `n` and `Esc` keep. `Enter` does not confirm, unlike today's model dialogs.

### 7.2 Welcome

Four entry points instead of six shortcuts: `/init` (only while `.crustly/project.json` does not exist), `/`, `@`, `F1`. Then the most recent other session with messages: `Last session: Parser errors · 2 h ago · Ctrl+L`. Ferris disappears below 20 rows.

Crustly reopens the last session at startup, so this screen appears for an empty session only. **[Src]**

### 7.3 Help

Three pages: Keys, Commands, About. The first two fit in 80×24 without scrolling; below 80 columns they use one column and scroll.

- Keys and commands come from **one table in the code**, which the `/` menu and the status bar also read. A test compares it with the help.
- `/` searches keys, commands and descriptions.
- `Shift+Enter` is announced only when the Kitty protocol is active.
- Commands to list, beyond v4's figure: `/architect` and `/thinking`.

### 7.4 `/` and `@` menus

Both open above the input, on 8 rows at most, without leaving the chat. Only typing opens them; pasted text does not. `↑` `↓` choose, `Tab` completes, `Enter` runs or inserts, `Esc` closes and leaves the text as typed.

- **`/`**, at the start of the message, lists commands and skills. `Enter` on a command that expects an argument only completes it.
- **`@`**, at the start or after a space so that `name@host` stays text, searches the project's paths with approximate matching. Files ignored by git are hidden, changed files come first.
- The choice inserts a relative path, in double quotes if it contains a space. Today's picker inserts an absolute path.
- The project is read in the background, once for each `@` typed, with the `ignore` crate already present, and reading stops at 20,000 entries; the title then says `first 20,000 files`.
- `Tab` on a directory opens it. An image that is chosen is attached, as with today's picker.
- `@../`, `@~/` and `@/` list that directory. Today's picker can leave the project, and this keeps it possible. **[Decision]**

New commands: `/sessions`, `/plan`, `/model`, `/info`, `/clear`, `/settings`, `/thinking`. They take precedence over a skill of the same name, as existing commands do. The Skills screen marks such a skill `hidden by a command`. **[Decision]**

### 7.5 Sessions

Title, model, tokens and last activity identify a session. Groups: Today, Yesterday, Older.

| Key | Action |
|---|---|
| `Enter` | Open |
| `n` | New session |
| `e` | Rename in place |
| `x` | Archive, without confirmation because it can be undone |
| `v` | Show archives; there `x` deletes for good, with confirmation, and `u` restores |

`SessionService` already renames, archives, restores and deletes. **[Src]** Two rules are missing from v4 **[Decision]**:

- A session with a reply or an approval in progress cannot be archived or deleted.
- Archiving the open session opens the most recent remaining one, or a new one.

The list is capped at 100 sessions today; it loads the next page when the selection reaches the end.

### 7.6 Approval details

Full screen and scrollable. A write is shown as a diff with line numbers, a command as full text, any other tool as readable parameters. `j` shows the raw JSON. `Esc` returns to the card without answering. The typing delay applies here too, and the action row stays visible.

The diff is computed once, when the request arrives, outside rendering, from `edit::preview` and the current file. If the file cannot be read, or the tool is not one the preview supports, the parameters are shown instead. The same goes for a file over 1 MB, one that is not text, and a path outside the project. The card itself gives the line counts.

### 7.7 Plan and proposal

- The selection moves from task to task; only the chosen task is unfolded: files with their operation, dependencies, acceptance criteria.
- The actions stay visible whatever the length of the plan.
- Task states: `○` pending, `⠹` running, `✓` done, `✗` failed, `–` skipped, `!` blocked, with its reason.
- The foot says what approval allows in the current mode, from the function of §6.4. In `AutoPlan`, a plan without a file list keeps the warning `No file list: writes will ask`.

| Key | Plan | Proposal |
|---|---|---|
| `y` | Approve and run | Approve, or continue an interrupted one |
| `n` | Reject | Reject |
| `e` | Ask for changes | Ask for changes |
| `g` | — | Files changed since: go on anyway |

- `Ctrl+A`, `Ctrl+R` and `Ctrl+I` stay accepted for one version.
- **Changed files.** When files changed since the proposal was made, `y` does nothing and the screen offers `e` and `g`. The confirmation key must differ from the approval key (C-06).
- **Typing delay.** A proposal opens by itself when the chat is idle and the input is empty. With one-letter keys, the delay of §6.3 applies to `y`, `n`, `e` and `g` on both screens. Letters typed during the delay go to the draft. **[Decision]**
- Approval stays bound to the hash of what is on screen. The interface changes neither the hash nor the scope.
- A plan cannot be approved while a reply is running, as today.

### 7.8 Models

One screen, two tabs, opened on the active engine's tab. `Ctrl+W` and `Ctrl+D` open Ollama, `Ctrl+G` llama.cpp; `Ctrl+D` also opens the "pull by name" field. The active tab is in brackets, bold and coloured: `[Ollama 3]`. Other providers have no tab; they are in Settings.

| Key | Ollama | llama.cpp |
|---|---|---|
| `Enter` | Use, or download a suggestion | Load the file |
| `n` | Download by name | Download from a URL or `hf:org/repo/file.gguf` |
| `x` | Delete, or stop a download | Same |
| `r` | Refresh | Refresh |

- `Shift+Tab` keeps its meaning, the permission mode. It never changes the tab.
- Each tab keeps its filter, selection and scroll until the screen closes.
- The inactive tab shows its model count and, if needed, `↓41%` or `!`.

**Data.** `fetch_installed_models` must return `Result<Vec<LocalModelInfo>, _>`: `list_models` already gives size and date, and its error is thrown away. Capabilities come from `show_model`, for the chosen row only.

**Downloads** continue when the screen closes. One download at a time per engine.

| Moment | Behaviour |
|---|---|
| Screen closed | Notice `Download continues in the background`, then `↓ 41%` in the header |
| Success | Notice `Downloaded <model>`. The model is not activated and the screen does not change |
| Failure | `↓ !` until the Models screen opens, which shows the error and offers `Enter retry` |
| `x` on a `.gguf` | `k` stops and keeps the `.part`; `y` stops and deletes it; `n` or `Esc` continues |
| `x` on an Ollama model | `y` stops; `n` or `Esc` continues. Ollama manages its own partial layers |
| Stopped `.gguf` | `stopped at 41%`; `Enter` resumes, `x` deletes |
| `Ctrl+C` | `1 download will stop. Press Ctrl+C again to quit` |

Corrections the code needs:

1. Remove `switch_mode(AppMode::Chat)` from the five events that end a download, a deletion or a switch (D-05).
2. Move the download state out of the dialogs, so that opening them no longer resets it (G-07).
3. Sum Ollama's layers by `digest`: today the percentage restarts for each layer. A new layer raises the total, so the displayed percentage is the highest reached so far. While every known layer is complete it does not move: a small layer, or one Ollama already has, would otherwise show 100% before the model arrives. `ModelPullProgress` must carry the digest, which it drops today.
4. Write `<file>.part.json` with the source and the expected size, and remove it with the `.part` (G-08). Of a URL with a query string only the SHA-256 is written, which is enough to know the same address again; of one with credentials, nothing, and such a download resumes only while the application runs. A `.part` whose source differs or is unknown is not resumed: ask before replacing it. **[Decision]**

**As implemented.** `src/tui/models.rs` holds the state, `render/models.rs` draws it. `crustly llama-cpp pull` writes the same `.part.json`; it asks nothing and stops when the recorded source differs or is missing. If the server's file changed size since the part was written, the download starts again from nothing. A `.gguf` that finishes loading while an answer runs is used when the answer ends.

**Switching** is refused during a reply: `Finish or stop the answer first`. Loading a `.gguf` shows `loading 14s`, and the previous model stays active if it fails. `fits`, `tight` and `won't fit` reuse `hardware_fit`; loading a `won't fit` model asks for confirmation.

### 7.9 Model info

Context first: a bar split between the fixed part (`fixed_overhead`), messages (`used − fixed_overhead`) and free space. Then the model, then the last answer. A measure the engine does not provide is left out instead of `n/a`. The GGUF header is read when the active model changes, not on each frame (D-19).

### 7.10 Memories

Memories to review form the first group, and their number stays in the title. Crustly does not use them until they are approved.

| Key | Action |
|---|---|
| `a` / `r` | Approve or reject a memory to review |
| `f` | Scope: all, project, global |
| `c` | Category |
| `n` | Add: back to the input with `/remember ` |
| `x` (or `d`) | Forget, with confirmation |
| `Enter` | Full text and history, if the details are folded |

- After `a` or `r` the selection moves to the next memory to review.
- The id moves from the list to the details.
- Without embeddings, a line under the filters says `keyword recall only`.
- If a draft exists, `n` keeps it: it returns once the `/remember` command is sent. **[Decision]**
- Long-term memory off: the screen explains `[memory] long_term` and offers to open Settings.

### 7.11 Skills

Grouped by origin: project, account, built in. `Enter` puts `/name ` in the input without sending it. The details show the file in use, which settles duplicate names.

### 7.12 MCP servers

Each server shows its state, its tools and its `expose` rule. `Enter` lists the tools; `y` copies the error; `r` reconnects.

- **As implemented.** `src/tui/mcp.rs`. The new connection is made beside the old one, then replaces it. If an answer started meanwhile, it keeps the old tools and the change is made when it ends. A server that no longer connects loses its tools, as the screen says.
- The current state is a copy taken at startup. Reconnecting must rebuild the tool registry, which the agent shares: it is refused during a reply, like a model switch (G-11).
- The details show the command and the **number** of its arguments, not their values, which can contain a token. v4's figure shows them. **[Decision]**

### 7.13 `/init` review and `/map` text

- The review keeps `Space`, `e` and `w`. A partial result shows `PARTIAL: discovery ran out of time`. `Esc` asks for confirmation if a decision was changed.
- The text screen serves `/map` and `/init --dry-run`. It gains search (`/`, then `n` and `N`), copy (`y`) and wrapping of long lines.

### 7.14 Settings

First version, deliberately short: interface, agent behaviour, state of the providers.

| Setting | Key | Applies |
|---|---|---|
| Theme, mouse wheel, animations, ASCII symbols | `[ui]` | At once |
| Mode at start | `[plan_mode] mode` | At the next start |
| Tool profile | `[tools] profile` | At the next start |
| Long-term memory | `[memory] long_term` | At the next start |

v4 promised an immediate effect everywhere. The agent service and the memory store are built once at startup **[Src]**, so the screen says `next start` where that is the truth. **[Decision]**

- `←` `→` change the value and save it. `r` restores the default.
- `ascii = true` replaces the interface's symbols only. Messages, file contents and commands are shown as they are. **[Decision]**
- Changes go to the user's configuration, keep the file's comments (`toml_edit`, today only an indirect dependency) and are written atomically. An invalid file is not touched: the screen shows the error.
- A value set by `.crustly/config.toml`, `./crustly.toml` or `--config` is marked with its source and cannot be changed here. The loader must keep the source of these keys (G-10).
- `Mode at start = FullAuto` asks for confirmation.

**API keys** are never shown, even in part, nor typed here.

| Display | Meaning |
|---|---|
| `✓ set` | A key is present. This does not prove the provider accepts it |
| `! refused` | The provider answered 401 during this run |
| `— absent` | No key found |
| `no key needed` | Local engine |

Opening Settings sends no request and does not open the keyring: `providers.key_sources` already holds the source found at startup. Named OpenAI-compatible endpoints are listed too.

| Source in use | Advice shown |
|---|---|
| Environment | `Change the variable <NAME>, then restart Crustly` |
| Keyring, or none | `crustly keyring set <provider>` |
| Configuration file | File and section, with the advice to move the key to the keyring |

The order is recalled below: environment, keyring, then `config.toml`.

**Command line.** `crustly keyring set <provider>` asks for the key with hidden input, or reads it from standard input when that is not a terminal. The key as an argument still works; it stays in the shell's history.

### 7.15 Empty, waiting and failed

Each screen tells "nothing", "in progress" and "failed" apart, and always offers a next step.

| Situation | Text |
|---|---|
| No archived session | `No archived sessions.` |
| No Ollama model | `No models yet. Enter pulls the suggested one, n pulls by name.` |
| Ollama unreachable | `Ollama does not answer at localhost:11434. Start it with ollama serve, then press r.` |
| Built without Ollama | `This build has no Ollama support. Rebuild with --features ollama.` |
| No `.gguf` | `No .gguf files in <models_dir>. Press n to download one.` |
| No memory | `No memories yet. Press n, or type /remember in the chat.` |
| Filter without result | `Nothing matches "parsr". Esc clears the filter.` |
| Loading for more than 200 ms | Spinner and name of the operation, in place of the list |

## 8. Architecture

### 8.1 Agent events

The agent must not depend on the TUI. `RequestOptions.chunk_tx` becomes one ordered channel (G-03), and the TUI forwards it tagged with the session, as it does for `ResponseChunk`.

```rust
/// In `llm::agent`.
pub enum AgentEvent {
    Text(String),
    ToolStarted { call_id: String, name: String, target: Option<String> },
    ToolFinished { call_id: String, outcome: ToolOutcome },
    FilesChanged(Vec<FileChange>),    // path, lines added and removed
    SubAgentChanged(SubAgentReport),
    ContextCompacted { before: u32, after: u32 },
}

pub struct ToolOutcome {
    pub status: ToolStatus,           // Ok, Failed, Denied, Cancelled
    pub summary: Option<String>,      // "142 lines"
    pub diff: Option<(u32, u32)>,     // lines added, removed
    pub tail: Vec<String>,            // last 3 lines, on failure only
    pub elapsed: Duration,
}
```

- Every `ToolStarted` has one `ToolFinished`, whatever happens: refusal, denial, cancellation, cached result. Parallel calls may finish in any order.
- `read_file` already reports its line count in `ToolResult.metadata`. **[Src]** The edit tools must add theirs.
- `execute_tool_round` sends the tool events, for sequential and parallel calls alike.
- `FilesChanged` is an event of its own because it also comes from the editor of `/architect` and from sub-agents, whose text and calls are not shown.
- `SubAgentChanged` can arrive after the end of the request: sub-agents also work in the background.
- `elapsed` leaves out the time the user took to answer a permission request.
- Cancelling stops the shell command in progress, and the calls after it do not run. Before lot 3, `Esc` waited for the command to end.
- `TuiEvent::Error` carries the provider's error category beside its text (G-09).
- Sending an event never blocks nor fails a request. A closed channel is ignored.
- Event text is not logged above `debug`: it can contain file content.

### 8.2 Modules

`render.rs` had 4,327 lines, 1,099 of them tests at the baseline. Lot 2a split it into `render/` without changing any behaviour. The target:

```text
src/tui/
  theme.rs          tokens and variants
  keymap.rs         the single table of keys and commands
  layout.rs         zones, breakpoints
  transcript.rs     blocks, scroll state, line cache
  approvals.rs      queue, typing delay
  render/           one module per zone and per screen
```

`render/tools.rs` draws the tool rows and `session_log.rs` keeps what the drawer shows of each session.

The empty modules `pages/`, `styles/` and `utils/` are gone. `theme.rs`, `keymap.rs` and `layout.rs` come with lot 2b. New behaviour goes to the new modules rather than to `app.rs`, which has 6,703 lines.

### 8.3 Rendering rules

- `render` reads `App` and nothing else: no file, SQL query, process or keyring.
- Clock and time zone come from `App`, so that a snapshot does not depend on when and where it runs.

### 8.4 Configuration

```toml
[ui]
theme = "dark"        # dark | light | terminal
mouse = false         # true: wheel scrolls, and native text selection is lost
animations = true
ascii = false
```

A repository's configuration cannot set `[ui]`: these are the user's needs, some of them about accessibility. The keys are ignored with a warning, as `keep_stricter` does for others. **[Decision]** Document the section in `config.toml.example`.

## 9. Theme and accessibility

| Token | Dark | Light | Use |
|---|---|---|---|
| `bg` | 15, 17, 23 | 250, 250, 252 | Background |
| `surface` | 22, 25, 34 | 240, 242, 246 | Header, dock, code |
| `selection` | 34, 39, 53 | 224, 229, 238 | Chosen row |
| `border` | 45, 51, 68 | 200, 205, 215 | Separators, never text |
| `text` | 226, 232, 240 | 28, 32, 42 | Main text |
| `text_muted` | 148, 158, 178 | 84, 92, 110 | Times, hints, labels |
| `accent` | 217, 119, 87 | 160, 66, 34 | Crustly, active input |
| `accent_soft` | 129, 140, 248 | 79, 70, 190 | Tools, git branch |
| `user_bar` | 56, 189, 248 | 3, 92, 140 | User's messages |
| `success` | 52, 211, 153 | 4, 100, 68 | Success, `Interactive` |
| `warning` | 251, 191, 36 | 112, 86, 0 | Approval, `AutoPlan` |
| `danger` | 248, 113, 113 | 176, 28, 28 | Error, denial, `FullAuto` |

The dark values are v4's, plus `selection`. v4 announced a light theme without a palette; this one was accepted on 23 December 2026 (Q-2). Its `warning` is kept away from `accent`, so that the approval card does not look like the normal input. Every text token reaches at least 4.5:1 on `bg`, `surface` and `selection` in both themes (computed; the lowest is dark `accent` on `selection`, 4.8:1). A unit test keeps it true.

- `surface` and `bg` differ by only 1.07:1. A bar, a border or spacing must always mark the zone too.
- The theme lives in `App`. No literal colour remains elsewhere in `src/tui`, except Ferris and syntax highlighting. The light theme also needs a light syntax theme: `base16-ocean.dark` is fixed today.
- Without 24-bit colours (`COLORTERM` absent), a 16-colour variant keeps the terminal's background.
- `NO_COLOR` wins over `[ui] theme` and removes every colour. The mode badge and the chosen row use reverse video.
- Symbols of one column replace emoji: `✓ ✗ ● ◆ ▎`. This includes the notes Crustly writes in the transcript (`✅`, `❌`, `🏛`).
- `animations = false` gives Ferris a constant tick of 3 (0 is a frame of its blink). With `ascii = true` or `NO_COLOR`, only `mini()` is used, without colour for `NO_COLOR`.
- `ascii = true` replaces symbols, borders and spinner with ASCII. It does not touch the text of messages or files.

## 10. Keyboard

Without the Kitty protocol, on Unix, three combinations are ambiguous **[Src, crossterm 0.29]**: `Ctrl+I` arrives as `Tab`, `Ctrl+Backspace` often as `Ctrl+H`, `Ctrl+Shift+Z` as `Ctrl+Z`.

| Key | Action | Change |
|---|---|---|
| `Enter` | Send, or queue during a reply | Queue |
| `Shift+Enter`, `Alt+Enter`, `Ctrl+J` | New line | `Ctrl+J` added |
| `Ctrl+Enter` | Send | Announced only with Kitty |
| `Tab` | Complete in a menu; empty input: drawer | No longer inserts a tab |
| `Ctrl+T` | Drawer, at any time | New |
| `Shift+Tab` | Change mode | Second press for `FullAuto` |
| `↑` / `↓` | History from the first or last line | On **wrapped** rows |
| `PgUp` / `PgDn` | One page less 2 rows | 10 rows today |
| `Ctrl+End` | Newest output | New |
| `Esc` | Close the menu or the drawer over the transcript, else interrupt, else clear the input | Order defined |
| `Ctrl+C` | Interrupt or clear; twice in 2 s quits | Also on a card (§6.3) |
| `Ctrl+Z`; `Ctrl+Shift+Z` or `Alt+Z` | Undo; redo | `Alt+Z` added |
| `Ctrl+Y` / `Ctrl+V` | Copy the answer or its last code block; paste | None |
| `F1` | Help | New |
| `Ctrl+H` | Help; deletes a word on Unix without Kitty | Conditional |
| `Ctrl+K` | Clear the session, second press within 2 s | **In the chat only** |
| `Ctrl+N` / `Ctrl+L` / `Ctrl+P` | New session; sessions; plan | None |
| `Ctrl+O` / `Ctrl+G` / `Ctrl+W` / `Ctrl+D` | Model info; `.gguf`; Ollama; pull | None |
| `Alt+T` | Unfold the thinking block | Replaces `t` (D-11) |

- **`Ctrl+J`.** Some terminals send it for `Ctrl+Enter`, which then adds a line instead of sending. That is the harmless side of the ambiguity. In a paste without bracketed paste, a line feed arrives as `Ctrl+J` too: `typed_char` must count it as text, or the paste is split.
- **`Ctrl+H`.** v4 kept it "only with Kitty". Windows reports it without ambiguity and without Kitty, so the condition is on Unix terminals only.
- **`F1`** is taken by some terminals for their own help; `/help` always works.
- **Commands.** Every action with a shortcut also has a `/` command. `/clear` asks for confirmation. `/` and `F1` are all there is to remember.
- **Mouse.** No capture by default, because it blocks native text selection. Some terminals then turn the wheel into arrow keys, which would browse the history: the TUI turns this off at startup (`CSI ? 1007 l`) and restores it on exit.

## 11. Delivery and acceptance

Each lot can be released alone. The tests are part of the lot.

| Lot | Content |
|---|---|
| **1. Reliability** | Every defect of §2 except D-16 and D-18: approval queue and card, typing delay, anchored scroll with blocks for text, kept input, `Ctrl+K`, `t`, scrolling lists and plan, Ollama errors, dialogs that change the screen. Today's look. |
| **2a. Split** | `render.rs` into modules, no change of behaviour |
| **2b. Look** | Theme, layout, header, input, status bar, template, key table, help, sessions, plan, proposal, memories, model info |
| **3. Transparency** | `AgentEvent`, tool lines, drawer, git branch, approval diff |
| **4a. Comfort** | Message queue, `/` and `@` menus, Settings, `[ui]`, light theme, masked `keyring set` |
| **4b. Models** | Models screen, background downloads, MCP reconnection |

D-17 is only fully solved in lot 4b. In lot 1, `Esc` during a download asks for confirmation.

### Lot 1

- [x] AT-01 At 80×24, a `bash` request with two capabilities and three parameters shows the command and the actions. Same at 40×10, where `y` shows the other parameters first.
- [x] AT-02 `y`, `a`, `n` or `d` received within 500 ms of the card, or of the last key, answers nothing and is found in the draft.
- [x] AT-03 Two simultaneous requests each get their own answer; the second one's 5 minutes start when it is shown.
- [x] AT-04 With a request pending, `Ctrl+H`, `Ctrl+L`, `Ctrl+N`, the end of a download and a change of screen leave it visible.
- [x] AT-05 A request received on the Memories screen returns there after the answer.
- [x] AT-06 Cancelling the run removes its request. `Ctrl+C` on a card denies it and cancels the run.
- [x] AT-07 A subject too long for the card cannot be approved from the card. A bidirectional character in a command is shown escaped.
- [x] AT-08 `Enter` during a reply keeps the text and says why; same for `/review`.
- [x] AT-09 Anchored view: the first visible row is the same before and after 100 fragments, a system note and the end of a reply **that used tools**.
- [x] AT-10 One `Ctrl+K` deletes nothing; outside the chat, two delete nothing.
- [x] AT-11 Typing "the" in an empty input gives "the".
- [x] AT-12 With 100 items at 80×24, the chosen row is visible after every key, in every list.
- [x] AT-13 A plan of 20 tasks can be read to the last one, its actions always visible.
- [x] AT-14 A stopped Ollama shows the error and the address, never an empty list.
- [x] AT-15 `r` on a request outside a proposal still stops the editor and opens the revision.
- [x] AT-16 In `FullAuto`, a request that reaches the interface shows the card and waits for an answer, in chat, in a plan and under a proposal.

### Lot 2

- [x] AT-20 `insta` snapshots with `TestBackend` at 40×10, 60×16, 80×24, 109×30, 110×30 and 140×42, with a fixed clock and time zone.
- [x] AT-21 The drawer is absent at 109 columns and docked at 110; absent at 110×15.
- [x] AT-22 Context percentage and mode are visible from 40 columns.
- [x] AT-23 A line of 400 characters enlarges the input up to its limit, and the cursor stays visible.
- [x] AT-24 No literal `Color::` in `src/tui/render/`.
- [x] AT-25 The contrast test of §9 passes for both themes.
- [x] AT-26 The key table and the help match: no key or command is missing.
- [x] AT-27 For each mode and authority, the sentence of §6.4 agrees with the result of `gate`, and says that git commands that can destroy work always ask.
- [x] AT-28 On a proposal whose files changed, `y` approves nothing and `g` goes on.
- [x] AT-29 The activity row shows the mood that matches its text, takes no row of the transcript, and clears 2 seconds after the end of a reply.

v4 asked for the whole 400-character line to be readable. At 80×24 the input has at most 6 rows of about 76 columns, so it fits there, but not on a smaller terminal: hence the wording of AT-23.

### Lot 3

- [x] AT-30 A tool appears when it starts, and its row is updated in place.
- [x] AT-31 Text and tools keep the order in which they were produced. Every started tool finishes, after a denial and a cancellation too.
- [x] AT-32 Events of another session change nothing on screen. A plan whose session was left pauses after its task, and is continued from there.
- [x] AT-33 No file read, SQL query or git command during rendering.
- [x] AT-34 A reloaded session shows its `tool_log` summary as one muted line, and no tool argument or output is written to the database for it.

### Lot 4

- [x] AT-40 A queued message leaves once, at the end of the reply, and returns to the input after `Esc`, before the current draft.
- [x] AT-41 A message queued during a plan leaves after its last task.
- [x] AT-42 With `NO_COLOR`, each state can be told by its text or symbol. With `ascii = true`, no interface character is outside ASCII.
- [x] AT-43 Closing the Models screen, then opening it again, neither stops nor resets a download.
- [x] AT-44 The percentage of a download never decreases.
- [x] AT-45 `x` does not stop a download without confirmation. After `k`, the resumption starts at the size of the `.part`, also after a restart; after `y`, neither `.part` nor `.part.json` remains.
- [x] AT-46 The end of a download does not change the screen, even during an approval.
- [x] AT-47 A filter typed in one tab does not change the other. `Shift+Tab` changes the mode, never the tab.
- [x] AT-48 No API key in Settings, snapshots or logs. A key present in both the environment and the keyring shows `environment`.
- [x] AT-49 Opening Settings sends no request and does not read the keyring.
- [x] AT-50 Changing a setting keeps the comments of the file. A repository cannot set `[ui]`.
- [ ] AT-51 Before release, the light theme is checked by eye in a real terminal: the approval card and the normal input are told apart at a glance.

### Documents to update with the code

`README.md` (shortcuts), `docs/PLAN_MODE_USER_GUIDE.md`, `docs/guides/ARCHITECT_GUIDE.md`, `docs/guides/MEMORY_GUIDE.md`, `docs/guides/CONFIGURATION_GUIDE.md`, `config.toml.example`. Lot 1 also deserves an ADR: approvals become a queue shown over any screen, instead of a mode.

## 12. Decisions on the open questions

All three were answered on 23 December 2026. No question remains open.

| # | Question | Decision |
|---|---|---|
| Q-1 | Should `FullAuto` ask before a destructive command in chat and in plans, as v4 wanted? | **No in general, yes for destructive git commands.** `gate` does not change: the Architect / Editor rule of 22 December stands. Destructive git commands always need their own confirmation, under the Git checkpoint specification v1.2, in the git policy layer and with the Git work (§6.4). |
| Q-2 | Is the light palette of §9 the right one? | **Yes, with `warning` at 112, 86, 0** instead of 128, 72, 4, which was too close to `accent`. Lot 4, after a check in a real terminal (AT-51). |
| Q-3 | Should tool calls be stored, so that a reloaded session shows its tool lines? | **No.** The summary in `messages.tool_log` is shown as one muted line. Arguments and outputs are not stored, because of their size and the secrets they can hold. No migration. To be revisited only if users ask for it. |
