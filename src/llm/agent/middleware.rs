//! Round middleware: the rules the agent loop applies around every round.
//!
//! A round is one model call plus the tools it asked for. The loop consults
//! each middleware at fixed points:
//!
//! - [`RoundMiddleware::before_round`]: before the model is called (limits)
//! - [`RoundMiddleware::on_tool_calls`]: after the model asked for tools,
//!   before they run (loop guards)
//! - [`RoundMiddleware::after_tools`]: after the tools ran (bookkeeping)
//! - [`RoundMiddleware::on_final_answer`]: before a reply without tool calls
//!   is accepted as the answer
//! - [`RoundMiddleware::on_feedback`]: after the project's checks failed and
//!   the model was told (see `service::gate`)
//!
//! Each answers with a [`Decision`]. Every middleware is consulted, so each
//! keeps its own bookkeeping, and the first answer other than
//! [`Decision::Continue`] wins. New rules are added as middleware instead of
//! more branches inside the loop.

use crate::llm::tools::ToolCapability;
use serde_json::Value;
use std::time::{Duration, Instant};

/// What the loop should do next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Carry on.
    Continue,
    /// Stop calling tools and ask the model for its final answer, telling it
    /// `reason`. `notice`, when set, is shown to the user under the answer.
    Finish {
        reason: String,
        notice: Option<String>,
    },
    /// Do not accept this reply as the final answer yet: send `message` to
    /// the model and run another round.
    Nudge { message: String },
}

/// One tool call the model asked for in the current round.
#[derive(Debug, Clone)]
pub struct ToolCallView {
    /// Registered (canonical) tool name.
    pub name: String,
    pub input: Value,
    pub capabilities: Vec<ToolCapability>,
}

/// One tool call that was handled in a round, in execution order.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolCallRecord {
    /// Registered (canonical) tool name.
    pub name: String,
    pub input: Value,
    /// Whether the tool ran and reported success. Calls refused before
    /// running (hidden tool, denied, invalid arguments) count as failures.
    pub success: bool,
    /// Whether it did not run for lack of permission: the user said no,
    /// nobody could be asked, or the `[security]` policy forbids it.
    pub denied: bool,
    /// [`output_hash`] of what the model was told, to compare two calls.
    pub output_hash: u64,
}

/// Hash of the text a tool call was answered with.
pub(crate) fn output_hash(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

/// What a middleware sees of the run when it is consulted.
#[derive(Debug, Clone)]
pub struct RunState<'a> {
    /// The round being run, from 1.
    pub round: usize,
    /// When the request started.
    pub started: Instant,
    /// Input plus output tokens the provider reported so far.
    pub tokens_used: u32,
    /// Whether the model's reply in this round carried text for the user.
    pub produced_text: bool,
    /// The tool calls of this round (empty before the model is called and
    /// for a final answer).
    pub tool_calls: &'a [ToolCallView],
    /// The text of the reply being considered as the final answer (empty in
    /// the other hooks).
    pub answer: &'a str,
}

/// A rule applied around every round. Every hook defaults to doing nothing.
pub trait RoundMiddleware: Send {
    fn before_round(&mut self, _state: &RunState) -> Decision {
        Decision::Continue
    }

    fn on_tool_calls(&mut self, _state: &RunState) -> Decision {
        Decision::Continue
    }

    fn after_tools(&mut self, _records: &[ToolCallRecord]) {}

    fn on_final_answer(&mut self, _state: &RunState) -> Decision {
        Decision::Continue
    }

    fn on_feedback(&mut self) {}
}

/// The middlewares of one run, consulted in order.
#[derive(Default)]
pub struct Pipeline {
    middlewares: Vec<Box<dyn RoundMiddleware>>,
}

impl Pipeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with(mut self, middleware: impl RoundMiddleware + 'static) -> Self {
        self.middlewares.push(Box::new(middleware));
        self
    }

    fn first_decision(
        &mut self,
        mut ask: impl FnMut(&mut dyn RoundMiddleware) -> Decision,
    ) -> Decision {
        let mut decision = Decision::Continue;
        for middleware in &mut self.middlewares {
            let answer = ask(middleware.as_mut());
            if decision == Decision::Continue {
                decision = answer;
            }
        }
        decision
    }

    pub fn before_round(&mut self, state: &RunState) -> Decision {
        self.first_decision(|m| m.before_round(state))
    }

    pub fn on_tool_calls(&mut self, state: &RunState) -> Decision {
        self.first_decision(|m| m.on_tool_calls(state))
    }

    pub fn after_tools(&mut self, records: &[ToolCallRecord]) {
        for middleware in &mut self.middlewares {
            middleware.after_tools(records);
        }
    }

    pub fn on_final_answer(&mut self, state: &RunState) -> Decision {
        self.first_decision(|m| m.on_final_answer(state))
    }

    pub fn on_feedback(&mut self) {
        for middleware in &mut self.middlewares {
            middleware.on_feedback();
        }
    }
}

/// True when the capabilities can change files or system state.
pub(crate) fn has_mutating_capability(caps: &[ToolCapability]) -> bool {
    caps.iter().any(|c| {
        matches!(
            c,
            ToolCapability::WriteFiles
                | ToolCapability::ExecuteShell
                | ToolCapability::SystemModification
        )
    })
}

/// Build a loop-detection signature for one tool call: `<name>:<distinguishing
/// args>`. Two calls with the same signature seen back-to-back are treated as a
/// stuck loop. The signature MUST include whatever argument distinguishes one
/// legitimate call from another (path, command, pattern...), or genuinely
/// different calls collide and the loop detector aborts the second before it
/// runs.
///
/// For path-based tools the canonical input key is `path`, with `file_path` as
/// an alias (see the read/edit/write tool schemas). Reading only `file_path`
/// here yielded a bare `read_file:`/`edit_file:`/`write_file:` for every normal
/// call, so two operations on *different* paths shared a signature and the
/// second was falsely aborted as a loop.
///
/// Edits also carry a hash of their other arguments: changing one file in
/// several steps is ordinary work, and only the same edit again is a loop.
pub(crate) fn tool_call_signature(name: &str, input: &Value) -> String {
    // First string-valued input under any of `keys`, path-normalized.
    let first_str = |keys: &[&str]| -> Option<String> {
        keys.iter()
            .find_map(|k| input.get(*k).and_then(|v| v.as_str()))
            .map(|s| s.replace('\\', "/"))
    };

    match name {
        "plan" => {
            if let Some(operation) = input.get("operation").and_then(|v| v.as_str()) {
                if operation == "add_task" {
                    if let Some(title) = input.get("title").and_then(|v| v.as_str()) {
                        format!("{name}:{operation}:{title}")
                    } else {
                        format!("{name}:{operation}")
                    }
                } else {
                    format!("{name}:{operation}")
                }
            } else {
                name.to_string()
            }
        }

        // File system exploration tools - include path to distinguish calls.
        "ls" => format!("ls:{}", first_str(&["path"]).unwrap_or_default()),
        "glob" => format!(
            "glob:{}",
            input
                .get("pattern")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
        ),
        "grep" => {
            let pattern = input.get("pattern").and_then(|v| v.as_str()).unwrap_or("");
            let path = input.get("path").and_then(|v| v.as_str()).unwrap_or("");
            format!("grep:{pattern}:{path}")
        }

        "repo_map" => format!(
            "repo_map:{}",
            input.get("focus").map(Value::to_string).unwrap_or_default()
        ),

        // Path-based tools: canonical key `path`, alias `file_path`.
        "read_file" => format!(
            "read_file:{}",
            first_str(&["path", "file_path"]).unwrap_or_default()
        ),
        "write_file" | "edit_file" => {
            format!(
                "{name}:{}#{:016x}",
                first_str(&["path", "file_path"]).unwrap_or_default(),
                hash_arguments(input, &["path", "file_path"])
            )
        }

        // Command execution: the start of the command, for the messages, and
        // a hash of the whole call. The start alone made two long commands
        // that differ only at the end (`cd some/dir && ... && cargo test a`,
        // then `... b`) a loop. The free-text description changes nothing.
        "bash" | "powershell" => {
            let cmd = first_str(&["command"]).unwrap_or_default();
            let cmd_short: String = cmd.chars().take(100).collect();
            format!(
                "{name}:{cmd_short}#{:016x}",
                hash_arguments(input, &["description"])
            )
        }

        // Other tools: name plus an input hash, so different calls to the same
        // tool never share a signature.
        _ => format!("{name}:{:016x}", hash_arguments(input, &[])),
    }
}

/// Hash of a call's arguments except those named in `skip`. The order the
/// model wrote them in does not matter.
fn hash_arguments(input: &Value, skip: &[&str]) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    match input.as_object() {
        Some(arguments) => {
            let mut arguments: Vec<_> = arguments
                .iter()
                .filter(|(key, _)| !skip.contains(&key.as_str()))
                .collect();
            arguments.sort_by_key(|(key, _)| *key);
            for (key, value) in arguments {
                key.hash(&mut h);
                value.to_string().hash(&mut h);
            }
        }
        None => input.to_string().hash(&mut h),
    }
    h.finish()
}

/// Consecutive tool-calling rounds with nothing said to the user before the
/// loop forces an answer, unless a sub-agent profile sets its own limit
/// (`max_silent_rounds`).
pub const DEFAULT_MAX_SILENT_ROUNDS: usize = 6;

/// Recent round signatures kept for repeat detection.
const LOOP_HISTORY: usize = 15;

/// Times in a row the same shell command may be asked for while its output
/// keeps changing (a build that prints timings, a wait for a server).
const SHELL_REPEATS: usize = 10;

/// The same for a command started in the background. Its answer holds a new
/// process number each time and says nothing of what the program does.
const BACKGROUND_REPEATS: usize = 3;

/// What a round of tool calls gave, to tell a stuck model from one that
/// checks again.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RoundResult {
    outputs: Vec<u64>,
    denied: bool,
}

/// Stops a model that is stuck: one repeating the same call, or one that
/// keeps calling tools without ever answering.
#[derive(Debug)]
pub struct LoopGuard {
    recent: Vec<String>,
    /// The result of each round in `recent`, once it ran.
    results: Vec<Option<RoundResult>>,
    /// Consecutive tool-calling rounds in which the model said nothing to
    /// the user. Reset by any round that produces text.
    silent: usize,
    /// Silent rounds allowed; `None` = no limit.
    max_silent: Option<usize>,
}

impl Default for LoopGuard {
    fn default() -> Self {
        Self {
            recent: Vec::new(),
            results: Vec::new(),
            silent: 0,
            max_silent: Some(DEFAULT_MAX_SILENT_ROUNDS),
        }
    }
}

impl LoopGuard {
    pub fn new() -> Self {
        Self::default()
    }

    /// Allow `max` consecutive silent rounds; `None` leaves only the cap on
    /// rounds ([`Limits`]) and the repeated-call check.
    pub fn with_max_silent_rounds(mut self, max: Option<usize>) -> Self {
        self.max_silent = max;
        self
    }

    /// Whether the shell command asked for `times` times in a row is a loop.
    /// Running one again is ordinary work (tests, a wait for a server), so
    /// what the earlier runs gave decides. A refused one is not tried again:
    /// the user would be asked the same question twice.
    fn shell_is_stuck(&self, times: usize, background: bool) -> bool {
        let mut earlier = self.results.iter().rev().skip(1).map(Option::as_ref);
        let last = earlier.next().flatten();
        let before = earlier.next().flatten();
        match times {
            0 | 1 => false,
            _ if last.is_some_and(|result| result.denied) => true,
            2 => false,
            _ if background => times >= BACKGROUND_REPEATS,
            _ => (last.is_some() && last == before) || times >= SHELL_REPEATS,
        }
    }
}

impl RoundMiddleware for LoopGuard {
    /// A correction starts anew: it may well repeat an earlier command.
    fn on_feedback(&mut self) {
        self.recent.clear();
        self.results.clear();
        self.silent = 0;
    }

    fn after_tools(&mut self, records: &[ToolCallRecord]) {
        if let Some(result) = self.results.last_mut() {
            *result = Some(RoundResult {
                outputs: records.iter().map(|r| r.output_hash).collect(),
                denied: records.iter().any(|r| r.denied),
            });
        }
    }

    fn on_tool_calls(&mut self, state: &RunState) -> Decision {
        // Track the round's calls, arguments included, so `ls(./src)` and
        // `ls(./src/cli)` are different calls.
        let signature = state
            .tool_calls
            .iter()
            .map(|c| tool_call_signature(&c.name, &c.input))
            .collect::<Vec<_>>()
            .join(",");
        self.recent.push(signature.clone());
        self.results.push(None);
        if self.recent.len() > LOOP_HISTORY {
            self.recent.remove(0);
            self.results.remove(0);
        }

        // Drift guard. The identical-call check below only fires when the
        // model repeats the *same* call, so a model that keeps picking
        // *different* tools sails past it and burns every round. That is the
        // common failure: the very first `bash` returns the answer, the model
        // ignores it and wanders off through ls, glob, write_file,
        // task_manager...
        //
        // Building a plan is an intentionally silent chain: create + one
        // add_task per step + finalize is 7+ consecutive tool calls with
        // nothing to say in between. Plan-tool rounds are therefore neutral:
        // they neither count toward drift nor reset it. A model genuinely
        // stuck repeating one plan call is still caught by the repeat check.
        let all_plan_calls =
            !state.tool_calls.is_empty() && state.tool_calls.iter().all(|c| c.name == "plan");
        if state.produced_text {
            self.silent = 0;
        } else if !all_plan_calls {
            self.silent += 1;
        }
        let drifting = self.max_silent.is_some_and(|max| self.silent >= max);
        if drifting {
            tracing::warn!(
                "⚠️ {} consecutive tool calls with no answer to the user (last: '{}'). \
                 Forcing a text response.",
                self.silent,
                signature
            );
        }

        // Repeat threshold from the first tool's declared capabilities, so
        // the classification cannot drift from the registry's tool names.
        let first_caps = state
            .tool_calls
            .first()
            .map(|c| c.capabilities.as_slice())
            .unwrap_or_default();
        let is_modification_tool = has_mutating_capability(first_caps);
        let is_exploration_tool = !is_modification_tool
            && first_caps
                .iter()
                .any(|c| matches!(c, ToolCapability::ReadFiles | ToolCapability::Network));
        // A round of shell commands, perhaps with reads, but no file write.
        let is_shell = first_caps.contains(&ToolCapability::ExecuteShell)
            && state.tool_calls.iter().all(|c| {
                c.capabilities.contains(&ToolCapability::ExecuteShell)
                    || !has_mutating_capability(&c.capabilities)
            });
        // Exploration may legitimately revisit a path; a repeated write is
        // dangerous. Shell commands: see `shell_is_stuck`.
        let threshold = if is_exploration_tool {
            10
        } else if is_modification_tool {
            2
        } else {
            3
        };

        let times = self
            .recent
            .iter()
            .rev()
            .take_while(|s| *s == &signature)
            .count();
        let repeating = if is_shell {
            let background = state.tool_calls.iter().any(|c| {
                ["run_in_background", "is_background"]
                    .iter()
                    .any(|key| c.input.get(key).and_then(|v| v.as_bool()) == Some(true))
            });
            self.shell_is_stuck(times, background)
        } else {
            times >= threshold
        };

        if repeating {
            tracing::warn!(
                "⚠️ Detected tool loop: '{}' called {} times in a row. Injecting recovery hint.",
                signature,
                times
            );
            if is_exploration_tool {
                tracing::info!(
                    "💡 Hint: The model is stuck trying to access the same path {} times. \
                     This often means the path doesn't exist or the model is confused about \
                     the directory structure.",
                    times
                );
            } else if is_modification_tool {
                tracing::warn!(
                    "⚠️ Modification tool loop detected! This could be dangerous. The model \
                     tried to modify the same file/run the same command {} times.",
                    times
                );
            }
            Decision::Finish {
                reason: format!(
                    "⚠️ Loop detected: you called '{}' {} times in a row without making progress. \
                     Please reassess your approach. Summarise what you have found so far and \
                     explain what the next step should be without repeating the same tool call.",
                    signature, times
                ),
                notice: None,
            }
        } else if drifting {
            Decision::Finish {
                reason: format!(
                    "⚠️ You have made {} tool calls without answering the user. The results you \
                     already have are enough. Do NOT call any more tools. Answer the user's \
                     original question now, using only what those tools returned.",
                    self.silent
                ),
                notice: None,
            }
        } else {
            Decision::Continue
        }
    }
}

/// Caps on one request. When one is reached the loop stops calling tools and
/// asks the model to answer from the work done so far, instead of failing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    /// Rounds that may call tools.
    pub max_rounds: usize,
    /// Wall-clock time for the whole request.
    pub max_wall_time: Option<Duration>,
    /// Input plus output tokens for the whole request.
    pub max_tokens: Option<u32>,
    /// The request is in Ask mode: the last answer also says what remains
    /// unknown.
    pub ask: bool,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_rounds: 10,
            max_wall_time: None,
            max_tokens: None,
            ask: false,
        }
    }
}

fn finish_at_limit(what: &str, ask: bool) -> Decision {
    let closing = if ask {
        "Answer the user now with what you have found, and say what remains unknown and how to \
         find it out."
    } else {
        "Answer the user now with what you have found and done so far, and say what is left to do."
    };
    Decision::Finish {
        reason: format!(
            "You have reached the limit of {what} for this request. Do NOT call any more tools. \
             {closing}"
        ),
        notice: Some(format!(
            "_⏱ Stopped at the limit of {what}; this answer is based on the work done so far._"
        )),
    }
}

impl RoundMiddleware for Limits {
    fn before_round(&mut self, state: &RunState) -> Decision {
        if state.round > self.max_rounds {
            return finish_at_limit(&format!("{} tool rounds", self.max_rounds), self.ask);
        }
        if let Some(max) = self.max_wall_time {
            if state.started.elapsed() >= max {
                return finish_at_limit(&format!("{} seconds", max.as_secs()), self.ask);
            }
        }
        if let Some(max) = self.max_tokens {
            if state.tokens_used >= max {
                return finish_at_limit(&format!("{max} tokens"), self.ask);
            }
        }
        Decision::Continue
    }
}

/// Tools whose success means project files changed.
const FILE_EDIT_TOOLS: &[&str] = &["write_file", "edit_file", "apply_patch", "notebook_edit"];

/// Whether a successful call to the tool registered as `name` changed
/// project files.
pub(crate) fn is_file_edit(name: &str) -> bool {
    FILE_EDIT_TOOLS.contains(&name)
}

/// At most this many times per request is the model sent back over a change
/// it described but did not make.
const MAX_CLAIM_NUDGES: usize = 1;

/// Tools that run commands, which can change files without an edit tool.
const SHELL_TOOLS: &[&str] = &["bash", "powershell"];

/// Holds back an answer that says files were changed when nothing changed.
///
/// Small models sometimes read a file, then answer "the function has been
/// updated" without ever calling an edit tool (observed with gemma4:e2b in
/// most of a series of one-line edit tasks). The user takes the answer at
/// its word. When a reply claims a change (see [`claims_a_change`]) and no
/// tool that can change files succeeded during the request, the model is
/// told so once and asked to make the change or say it did not.
#[derive(Debug, Default)]
pub struct EditClaimGuard {
    /// Tools called this request whose capabilities can change files.
    mutating: Vec<String>,
    /// Whether a tool that can change files succeeded this request.
    changed: bool,
    nudges: usize,
}

impl EditClaimGuard {
    pub fn new() -> Self {
        Self::default()
    }
}

impl RoundMiddleware for EditClaimGuard {
    fn on_tool_calls(&mut self, state: &RunState) -> Decision {
        for call in state.tool_calls {
            if has_mutating_capability(&call.capabilities) && !self.mutating.contains(&call.name) {
                self.mutating.push(call.name.clone());
            }
        }
        Decision::Continue
    }

    fn after_tools(&mut self, records: &[ToolCallRecord]) {
        if records.iter().any(|r| {
            r.success
                && (is_file_edit(&r.name)
                    || SHELL_TOOLS.contains(&r.name.as_str())
                    || self.mutating.contains(&r.name))
        }) {
            self.changed = true;
        }
    }

    fn on_final_answer(&mut self, state: &RunState) -> Decision {
        if self.changed || self.nudges >= MAX_CLAIM_NUDGES || !claims_a_change(state.answer) {
            return Decision::Continue;
        }
        self.nudges += 1;
        Decision::Nudge {
            message: "Your answer says files were changed, but no tool changed any file \
                      during this request: the files are exactly as they were. If the change \
                      is still needed, make it now with edit_file or write_file and read the \
                      file back. If you did not mean to change anything, say so plainly in \
                      your answer instead."
                .to_string(),
        }
    }
}

/// Whether `answer` tells the user that files were changed: a first-person
/// claim ("I have updated", "I've added", "j'ai modifié"), or a passive one
/// ("has been updated", "a été modifié") in an answer that names a file.
/// A passive sentence alone is too often about something else ("a feature
/// has been added in Rust 1.80"), so it needs the file name to count.
pub(crate) fn claims_a_change(answer: &str) -> bool {
    use regex::Regex;
    use std::sync::OnceLock;
    static FIRST_PERSON: OnceLock<Regex> = OnceLock::new();
    static PASSIVE: OnceLock<Regex> = OnceLock::new();
    static FILE: OnceLock<Regex> = OnceLock::new();
    const DONE_EN: &str = "updated|changed|modified|edited|fixed|rewritten|rewrote|replaced|\
                           renamed|added|removed|deleted|created|refactored|applied";
    const DONE_FR: &str = "modifi|mis à jour|mise à jour|chang|corrig|ajout|supprim|cré|\
                           remplac|renomm|réécri|appliqu";
    let first_person = FIRST_PERSON.get_or_init(|| {
        Regex::new(&format!(
            r"(?i)\bI(?:\s+have|'ve|’ve|\s+just)?\s+(?:now\s+|also\s+|successfully\s+|just\s+)?(?:{DONE_EN}|made\s+the\s+(?:change|changes|edit|edits))\b|\bj['’]ai\s+(?:bien\s+|déjà\s+)?(?:{DONE_FR})"
        ))
        .expect("valid regex")
    });
    let passive = PASSIVE.get_or_init(|| {
        Regex::new(&format!(
            r"(?i)\b(?:has|have)\s+(?:now\s+|also\s+|successfully\s+)?been\s+(?:{DONE_EN})\b|\b(?:a|ont)\s+(?:bien\s+)?été\s+(?:{DONE_FR})"
        ))
        .expect("valid regex")
    });
    let file = FILE.get_or_init(|| {
        Regex::new(
            r"(?i)[\w./\\-]+\.(?:rs|py|js|jsx|ts|tsx|go|java|kt|kts|c|h|cc|cpp|hpp|cs|rb|php|swift|scala|toml|json|ya?ml|md|txt|sh|ps1|bat|html|css|sql|xml|ini|cfg|lock|gradle)\b",
        )
        .expect("valid regex")
    });
    first_person.is_match(answer) || (passive.is_match(answer) && file.is_match(answer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn state<'a>(round: usize, calls: &'a [ToolCallView], produced_text: bool) -> RunState<'a> {
        RunState {
            round,
            started: Instant::now(),
            tokens_used: 0,
            produced_text,
            tool_calls: calls,
            answer: "",
        }
    }

    fn answer(text: &str) -> RunState<'_> {
        RunState {
            round: 1,
            started: Instant::now(),
            tokens_used: 0,
            produced_text: true,
            tool_calls: &[],
            answer: text,
        }
    }

    /// The claims seen in the gemma4:e2b runs, and ordinary answers that
    /// must not be mistaken for one.
    #[test]
    fn a_change_is_claimed_in_the_first_person_or_passively_about_a_file() {
        for claim in [
            "The `greet` function in `greet.py` has been updated to return an f-string.",
            "I have updated the greet function.",
            "I've added the missing import.",
            "I updated it and read the file back.",
            "Done: I made the change you asked for.",
            "J'ai modifié la fonction greet.",
            "Le fichier greet.py a été mis à jour.",
        ] {
            assert!(claims_a_change(claim), "should count: {claim}");
        }
        for plain in [
            "There are 16 .rs files in src/memory.",
            "A new feature has been added in Rust 1.80.",
            "I will update the function once you confirm.",
            "You should change the greet function to use an f-string.",
            "I have read the file: greet returns a concatenation.",
            "Support for async/await has been added to the language.",
        ] {
            assert!(!claims_a_change(plain), "should not count: {plain}");
        }
    }

    #[test]
    fn a_claimed_change_with_no_change_is_sent_back_once() {
        let mut guard = EditClaimGuard::new();
        guard.after_tools(&[record("read_file", json!({"path": "greet.py"}), true)]);
        let claim = "greet.py has been updated.";
        match guard.on_final_answer(&answer(claim)) {
            Decision::Nudge { message } => assert!(message.contains("no tool changed any file")),
            other => panic!("expected Nudge, got {other:?}"),
        }
        assert_eq!(
            guard.on_final_answer(&answer(claim)),
            Decision::Continue,
            "once per request"
        );
    }

    #[test]
    fn a_claim_after_a_real_change_is_accepted() {
        let claim = "I have updated greet.py.";

        let mut edited = EditClaimGuard::new();
        edited.after_tools(&[record("edit_file", json!({"path": "greet.py"}), true)]);
        assert_eq!(edited.on_final_answer(&answer(claim)), Decision::Continue);

        let mut shell = EditClaimGuard::new();
        shell.after_tools(&[record(
            "bash",
            json!({"command": "sed -i s/a/b/ greet.py"}),
            true,
        )]);
        assert_eq!(shell.on_final_answer(&answer(claim)), Decision::Continue);

        // A tool whose capabilities can change files counts too.
        let mut other = EditClaimGuard::new();
        let calls = [call(
            "mcp__fs__write",
            json!({}),
            vec![ToolCapability::WriteFiles],
        )];
        other.on_tool_calls(&state(1, &calls, false));
        other.after_tools(&[record("mcp__fs__write", json!({}), true)]);
        assert_eq!(other.on_final_answer(&answer(claim)), Decision::Continue);

        // A failed edit does not.
        let mut failed = EditClaimGuard::new();
        failed.after_tools(&[record("edit_file", json!({"path": "greet.py"}), false)]);
        assert!(matches!(
            failed.on_final_answer(&answer(claim)),
            Decision::Nudge { .. }
        ));
    }

    #[test]
    fn an_answer_that_claims_nothing_is_accepted() {
        let mut guard = EditClaimGuard::new();
        assert_eq!(
            guard.on_final_answer(&answer("There are 16 .rs files in src/memory.")),
            Decision::Continue
        );
    }

    fn call(name: &str, input: Value, caps: Vec<ToolCapability>) -> ToolCallView {
        ToolCallView {
            name: name.to_string(),
            input,
            capabilities: caps,
        }
    }

    fn record(name: &str, input: Value, success: bool) -> ToolCallRecord {
        ToolCallRecord {
            name: name.to_string(),
            input,
            success,
            denied: false,
            output_hash: 0,
        }
    }

    #[test]
    fn loop_guard_stops_a_repeated_write_on_the_second_call() {
        let mut guard = LoopGuard::new();
        let calls = [call(
            "write_file",
            json!({"path": "a.rs"}),
            vec![ToolCapability::WriteFiles],
        )];
        assert_eq!(
            guard.on_tool_calls(&state(1, &calls, true)),
            Decision::Continue
        );
        assert!(matches!(
            guard.on_tool_calls(&state(2, &calls, true)),
            Decision::Finish { .. }
        ));
    }

    /// Regression: the signature of an edit was its path alone, so a second
    /// change to the same file ended the run as a loop.
    #[test]
    fn loop_guard_allows_several_different_edits_to_one_file() {
        for (tool, key) in [("edit_file", "new_string"), ("write_file", "content")] {
            let mut guard = LoopGuard::new();
            for round in 1..=5 {
                let calls = [call(
                    tool,
                    json!({"path": "a.rs", key: format!("version {round}")}),
                    vec![ToolCapability::WriteFiles],
                )];
                assert_eq!(
                    guard.on_tool_calls(&state(round, &calls, true)),
                    Decision::Continue,
                    "{tool}, round {round}"
                );
            }
        }
    }

    /// Regression: the signature of a shell command was its first 100
    /// characters, so two long commands that differ later were a loop.
    #[test]
    fn loop_guard_compares_whole_shell_commands() {
        let prefix = format!("cd {} && cargo test ", "deep/".repeat(30));
        for tool in ["bash", "powershell"] {
            let command = |tail: &str| {
                [call(
                    tool,
                    json!({"command": format!("{prefix}{tail}")}),
                    vec![ToolCapability::ExecuteShell],
                )]
            };
            let mut guard = LoopGuard::new();
            for round in 1..=12 {
                let tail = if round % 2 == 0 { "parser" } else { "lexer" };
                assert_eq!(
                    guard.on_tool_calls(&state(round, &command(tail), true)),
                    Decision::Continue,
                    "{tool} {tail}"
                );
                guard.after_tools(&[record(tool, json!({}), true)]);
            }
        }
    }

    #[test]
    fn shell_signatures_include_the_directory_but_not_the_description() {
        let sig = |input| tool_call_signature("bash", &input);
        let base = sig(json!({"command": "make", "working_dir": "a"}));
        assert_ne!(base, sig(json!({"command": "make", "working_dir": "b"})));
        assert_eq!(
            base,
            sig(json!({"command": "make", "working_dir": "a", "description": "again"}))
        );
    }

    #[test]
    fn loop_guard_still_stops_the_same_edit_sent_twice() {
        let edit = |input| [call("edit_file", input, vec![ToolCapability::WriteFiles])];
        let mut guard = LoopGuard::new();
        let first = edit(json!({"path": "a.rs", "old_string": "x", "new_string": "y"}));
        // The same edit, with the path alias and another argument order.
        let again = edit(json!({"new_string": "y", "old_string": "x", "file_path": "a.rs"}));
        assert_eq!(
            guard.on_tool_calls(&state(1, &first, true)),
            Decision::Continue
        );
        assert!(matches!(
            guard.on_tool_calls(&state(2, &again, true)),
            Decision::Finish { .. }
        ));
    }

    /// The round, up to 20, at which `guard` stops a silent model that reads
    /// a different file every time.
    fn silent_reads_stop_at(mut guard: LoopGuard) -> Option<usize> {
        (1..=20).find(|&round| {
            let calls = [call(
                "read_file",
                json!({"path": format!("{round}.rs")}),
                vec![ToolCapability::ReadFiles],
            )];
            guard.on_tool_calls(&state(round, &calls, false)) != Decision::Continue
        })
    }

    #[test]
    fn the_silent_round_limit_can_be_changed_or_removed() {
        let guard = |max| LoopGuard::new().with_max_silent_rounds(max);
        assert_eq!(silent_reads_stop_at(LoopGuard::new()), Some(6), "default");
        assert_eq!(silent_reads_stop_at(guard(Some(9))), Some(9));
        assert_eq!(silent_reads_stop_at(guard(None)), None);
    }

    /// The time, up to 20, at which `guard` stops a silent model that asks
    /// for the same shell command again and again. `answer` gives what each
    /// run is answered with.
    fn same_command_stops_at(
        guard: LoopGuard,
        answer: impl Fn(usize) -> ToolCallRecord,
    ) -> Option<usize> {
        same_input_stops_at(guard, json!({"command": "make test"}), answer)
    }

    fn same_input_stops_at(
        mut guard: LoopGuard,
        input: Value,
        answer: impl Fn(usize) -> ToolCallRecord,
    ) -> Option<usize> {
        let calls = [call(
            "bash",
            input,
            vec![
                ToolCapability::ExecuteShell,
                ToolCapability::SystemModification,
                ToolCapability::Network,
            ],
        )];
        (1..=20).find(|&round| {
            if guard.on_tool_calls(&state(round, &calls, false)) != Decision::Continue {
                return true;
            }
            guard.after_tools(&[answer(round)]);
            false
        })
    }

    fn printed(text: &str) -> ToolCallRecord {
        ToolCallRecord {
            output_hash: output_hash(text),
            ..record("bash", json!({"command": "make test"}), true)
        }
    }

    fn no_silent_limit() -> LoopGuard {
        LoopGuard::new().with_max_silent_rounds(None)
    }

    /// Regression: `make test` twice in a row ended the run.
    #[test]
    fn a_shell_command_is_a_loop_once_it_gave_the_same_output_twice() {
        let stop = same_command_stops_at(no_silent_limit(), |_| printed("2 failed"));
        assert_eq!(stop, Some(3));
    }

    #[test]
    fn a_shell_command_whose_output_changes_may_run_again_but_not_forever() {
        let stop = same_command_stops_at(no_silent_limit(), |n| printed(&format!("took {n} s")));
        assert_eq!(stop, Some(SHELL_REPEATS));
        // Two different outputs, then the same one again.
        let stop = same_command_stops_at(no_silent_limit(), |n| {
            printed(if n == 1 { "starting" } else { "ready" })
        });
        assert_eq!(stop, Some(4));
    }

    /// Regression: the process number in each answer hid the repetition, and
    /// nine servers were left running.
    #[test]
    fn a_background_command_is_not_started_again_and_again() {
        for key in ["run_in_background", "is_background"] {
            let stops = |background: bool| {
                let input = json!({"command": "npm run dev", key: background});
                same_input_stops_at(no_silent_limit(), input, |n| {
                    printed(&format!("Command started in background (PID: {n})."))
                })
            };
            assert_eq!(stops(true), Some(BACKGROUND_REPEATS), "{key}");
            assert_eq!(stops(false), Some(SHELL_REPEATS), "{key}");
        }
    }

    #[test]
    fn a_refused_shell_command_is_not_tried_again() {
        let stop = same_command_stops_at(no_silent_limit(), |_| ToolCallRecord {
            success: false,
            denied: true,
            ..printed("denied")
        });
        assert_eq!(stop, Some(2));
    }

    #[test]
    fn a_shell_command_next_to_a_repeated_write_keeps_the_strict_limit() {
        let mut guard = no_silent_limit();
        let calls = [
            call(
                "bash",
                json!({"command": "make"}),
                vec![ToolCapability::ExecuteShell],
            ),
            call(
                "write_file",
                json!({"path": "a.rs"}),
                vec![ToolCapability::WriteFiles],
            ),
        ];
        assert_eq!(
            guard.on_tool_calls(&state(1, &calls, true)),
            Decision::Continue
        );
        guard.after_tools(&[printed("a"), record("write_file", json!({}), true)]);
        assert!(matches!(
            guard.on_tool_calls(&state(2, &calls, true)),
            Decision::Finish { .. }
        ));
    }

    #[test]
    fn loop_guard_lets_exploration_revisit_a_path() {
        let mut guard = LoopGuard::new();
        let calls = [call(
            "read_file",
            json!({"path": "a.rs"}),
            vec![ToolCapability::ReadFiles],
        )];
        for round in 1..10 {
            assert_eq!(
                guard.on_tool_calls(&state(round, &calls, true)),
                Decision::Continue
            );
        }
        assert!(matches!(
            guard.on_tool_calls(&state(10, &calls, true)),
            Decision::Finish { .. }
        ));
    }

    #[test]
    fn loop_guard_stops_drift_but_not_silent_plan_building() {
        let mut guard = LoopGuard::new();
        for round in 1..=8 {
            let plan = [call(
                "plan",
                json!({"operation": "add_task", "title": format!("task {round}")}),
                vec![],
            )];
            assert_eq!(
                guard.on_tool_calls(&state(round, &plan, false)),
                Decision::Continue,
                "plan building is neutral"
            );
        }
        let mut guard = LoopGuard::new();
        let mut decision = Decision::Continue;
        for round in 1..=6 {
            let calls = [call(
                "ls",
                json!({ "path": format!("dir{round}") }),
                vec![ToolCapability::ReadFiles],
            )];
            decision = guard.on_tool_calls(&state(round, &calls, false));
        }
        assert!(matches!(decision, Decision::Finish { .. }));
    }

    #[test]
    fn limits_finish_with_a_notice_after_the_last_round() {
        let mut limits = Limits {
            max_rounds: 3,
            ..Limits::default()
        };
        assert_eq!(
            limits.before_round(&state(3, &[], false)),
            Decision::Continue
        );
        match limits.before_round(&state(4, &[], false)) {
            Decision::Finish { notice, .. } => assert!(notice.unwrap().contains("3 tool rounds")),
            other => panic!("expected Finish, got {other:?}"),
        }
    }

    #[test]
    fn limits_finish_on_tokens_and_wall_time() {
        let mut limits = Limits {
            max_rounds: 100,
            max_wall_time: Some(Duration::ZERO),
            ..Limits::default()
        };
        assert!(matches!(
            limits.before_round(&state(1, &[], false)),
            Decision::Finish { .. }
        ));

        let mut limits = Limits {
            max_rounds: 100,
            max_tokens: Some(1000),
            ..Limits::default()
        };
        let mut over = state(1, &[], false);
        over.tokens_used = 1000;
        assert!(matches!(
            limits.before_round(&over),
            Decision::Finish { .. }
        ));
    }

    /// AT-34: a correction may repeat what was done before it.
    #[test]
    fn a_correction_starts_the_loop_guard_anew() {
        let rounds = |corrected: bool| {
            let mut guard = LoopGuard::default();
            let calls = [call("bash", json!({"command": "make"}), Vec::new())];
            (1..=20).any(|round| {
                if corrected {
                    guard.on_feedback();
                }
                guard.on_tool_calls(&state(round, &calls, false)) != Decision::Continue
            })
        };
        assert!(rounds(false));
        assert!(!rounds(true));
    }

    #[test]
    fn pipeline_consults_everyone_and_the_first_decision_wins() {
        struct Fixed(Decision, std::sync::Arc<std::sync::atomic::AtomicUsize>);
        impl RoundMiddleware for Fixed {
            fn before_round(&mut self, _state: &RunState) -> Decision {
                self.1.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                self.0.clone()
            }
        }
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let nudge = Decision::Nudge {
            message: "first".to_string(),
        };
        let mut pipeline = Pipeline::new()
            .with(Fixed(Decision::Continue, calls.clone()))
            .with(Fixed(nudge.clone(), calls.clone()))
            .with(Fixed(
                Decision::Nudge {
                    message: "second".to_string(),
                },
                calls.clone(),
            ));
        assert_eq!(pipeline.before_round(&state(1, &[], false)), nudge);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 3);
    }
}
