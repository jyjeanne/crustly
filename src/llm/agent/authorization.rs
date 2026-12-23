//! On what authority a tool call runs (docs/architect-editor.md §7.5).
//!
//! Two things decide whether a call that needs approval asks the user: what
//! the request was started for ([`RunAuthority`], fixed for the request) and
//! the Auto Mode (read for every call, so `Shift+Tab` takes effect at the
//! next one). [`ExecutionAuthorization::resolve`] combines them, [`classify`]
//! says what the call does relative to what was approved, and [`gate`]
//! decides.
//!
//! None of this grants a permission: the `[security]` policy is checked
//! before and again when the tool runs, and an authorization can only spare
//! a prompt. The callback that asks the user knows nothing of modes.

use crate::config::PlanExecMode;
use crate::llm::agent::proposal::ApprovedProposal;
use crate::llm::tools::sandbox::resolve_in;
use crate::plan::{FileOperation, PlanDocument, PlanStatus, PlannedFile};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The files an approval covers. Built only from an approved plan or an
/// [`ApprovedProposal`], and never changed afterwards.
#[derive(Debug, PartialEq, Eq)]
pub struct EditScope {
    /// Absolute paths, symlinks resolved.
    files: BTreeMap<PathBuf, FileOperation>,
    approved_sha256: String,
}

impl EditScope {
    /// The scope of an approved Architect / Editor proposal.
    pub fn of_proposal(proposal: &ApprovedProposal, root: &Path) -> Self {
        Self::new(proposal.plan(), proposal.hash(), root)
    }

    /// The scope of a plan the user approved, whose hash was
    /// `approved_sha256`. `None` when the plan is not in execution.
    pub fn of_plan(plan: &PlanDocument, approved_sha256: &str, root: &Path) -> Option<Self> {
        matches!(plan.status, PlanStatus::Approved | PlanStatus::InProgress)
            .then(|| Self::new(plan, approved_sha256, root))
    }

    fn new(plan: &PlanDocument, approved_sha256: &str, root: &Path) -> Self {
        let mut files = BTreeMap::new();
        for PlannedFile {
            path, operation, ..
        } in plan.tasks.iter().flat_map(|t| &t.files)
        {
            // Several steps may touch one file; the widest operation counts.
            let rank = |op: &FileOperation| match op {
                FileOperation::Delete => 0,
                FileOperation::Modify => 1,
                FileOperation::Create => 2,
            };
            files
                .entry(resolve_in(path, root))
                .and_modify(|known| {
                    if rank(operation) > rank(known) {
                        *known = *operation;
                    }
                })
                .or_insert(*operation);
        }
        Self {
            files,
            approved_sha256: approved_sha256.to_string(),
        }
    }

    /// What was approved for `path` (absolute, resolved).
    pub fn operation(&self, path: &Path) -> Option<FileOperation> {
        self.files.get(path).copied()
    }

    /// The hash of what the user approved.
    pub fn approved_sha256(&self) -> &str {
        &self.approved_sha256
    }
}

/// What a request was started for. Fixed for the whole request.
#[derive(Debug, Clone, Default)]
pub enum RunAuthority {
    #[default]
    Chat,
    /// A task of a plan approved.
    Plan(Arc<EditScope>),
    /// A step of an approved Architect / Editor proposal.
    Proposal(Arc<EditScope>),
}

impl RunAuthority {
    fn scope(&self) -> Option<&EditScope> {
        match self {
            Self::Chat => None,
            Self::Plan(scope) | Self::Proposal(scope) => Some(scope),
        }
    }
}

/// On what authority one tool call runs.
#[derive(Debug, Clone)]
pub enum ExecutionAuthorization {
    /// Each change is confirmed: chat, and Plan Mode's `interactive`.
    Interactive,
    /// An approved plan in `auto_plan`: planned edits are authorized.
    AutomaticPlan(Arc<EditScope>),
    /// An approved Architect / Editor proposal.
    ApprovedProposal {
        scope: Arc<EditScope>,
        /// FullAuto is on: other shell commands need no prompt.
        unattended_shell: bool,
    },
    /// FullAuto or `--auto-approve`, outside Architect / Editor.
    Unattended,
}

impl ExecutionAuthorization {
    pub fn resolve(run: &RunAuthority, mode: &PlanExecMode) -> Self {
        match (run, mode) {
            // First, so that no mode can loosen or tighten a proposal's scope.
            (RunAuthority::Proposal(scope), mode) => Self::ApprovedProposal {
                scope: scope.clone(),
                unattended_shell: *mode == PlanExecMode::FullAuto,
            },
            (_, PlanExecMode::FullAuto) => Self::Unattended,
            (RunAuthority::Plan(scope), PlanExecMode::AutoPlan) => {
                Self::AutomaticPlan(scope.clone())
            }
            // `interactive` never looks at a plan's scope, and `auto_plan`
            // without an approved plan authorizes nothing.
            _ => Self::Interactive,
        }
    }

    /// For the log.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Interactive => "interactive",
            Self::AutomaticPlan(_) => "automatic plan",
            Self::ApprovedProposal { .. } => "approved proposal",
            Self::Unattended => "unattended",
        }
    }
}

/// What a call does, relative to the scope in force.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    PlannedEdit,
    /// Any other file edit, and every edit when there is no scope.
    UnplannedEdit,
    Destructive,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    Run,
    /// Ask the user; refuse when nobody can answer.
    Ask,
}

/// Called for a tool that needs approval and that `[security]` did not deny.
/// `trusted`: `allow_bash` vouches for this exact command.
pub fn gate(auth: &ExecutionAuthorization, op: Operation, trusted: bool) -> Gate {
    use {ExecutionAuthorization::*, Operation::*};
    let run = match auth {
        Interactive => trusted,
        AutomaticPlan(_) => op == PlannedEdit || trusted,
        ApprovedProposal {
            unattended_shell, ..
        } => match op {
            PlannedEdit => true,
            UnplannedEdit | Destructive => false,
            Other => trusted || *unattended_shell,
        },
        Unattended => true,
    };
    if run {
        Gate::Run
    } else {
        Gate::Ask
    }
}

/// What the user is about to approve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Approving {
    Plan,
    Proposal,
}

/// Which calls of an approved plan or proposal would run in `mode` and which
/// would ask, in a sentence for the user. It is made of the answers of
/// [`gate`], so it cannot say anything else. `trusts_some`: `allow_bash` is
/// not empty.
pub fn what_asks(approving: Approving, mode: &PlanExecMode, trusts_some: bool) -> String {
    let scope = Arc::new(EditScope {
        files: BTreeMap::new(),
        approved_sha256: String::new(),
    });
    let authority = match approving {
        Approving::Plan => RunAuthority::Plan(scope),
        Approving::Proposal => RunAuthority::Proposal(scope),
    };
    let auth = ExecutionAuthorization::resolve(&authority, mode);
    let operations = [
        (Operation::PlannedEdit, "edits to these files"),
        (Operation::UnplannedEdit, "other edits"),
        (Operation::Destructive, "destructive operations"),
        (Operation::Other, "other commands"),
    ];
    let (run, ask): (Vec<_>, Vec<_>) = operations
        .into_iter()
        .partition(|(operation, _)| gate(&auth, *operation, false) == Gate::Run);
    let list = |calls: Vec<(Operation, &'static str)>| {
        let names: Vec<_> = calls.into_iter().map(|(_, name)| name).collect();
        names.join(", ")
    };
    let trusted = ask
        .iter()
        .any(|(op, _)| gate(&auth, *op, true) == Gate::Run);
    let spared = if trusts_some && trusted {
        " Commands in allow_bash run without asking"
    } else {
        ""
    };
    let still_asks = gate(&auth, Operation::Destructive, true) == Gate::Ask;
    let unless = match (spared.is_empty(), still_asks) {
        (true, _) => "",
        (_, true) => ", unless destructive.",
        _ => ".",
    };
    let sentence = match (run.is_empty(), ask.is_empty()) {
        (true, _) => "Once approved, every edit and command asks.".to_string(),
        (_, true) => "Once approved, nothing asks: every edit and command runs.".to_string(),
        _ => format!(
            "Once approved, runs without asking: {}. Asks: {}.",
            list(run),
            list(ask)
        ),
    };
    format!("{sentence}{spared}{unless}")
}

/// What a call of `tool` with `input` does. `created` holds the files this
/// run brought into existence: writing one of those again replaces nothing
/// of the user's.
pub fn classify(
    tool: &str,
    input: &Value,
    authority: &RunAuthority,
    root: &Path,
    created: &HashSet<PathBuf>,
) -> Operation {
    match tool {
        "write_file" | "edit_file" => {}
        "apply_patch" | "notebook_edit" => return Operation::UnplannedEdit,
        "bash" | "powershell" => {
            let command = input.get("command").and_then(Value::as_str);
            return match command {
                Some(command) if is_destructive_command(command) => Operation::Destructive,
                _ => Operation::Other,
            };
        }
        _ => return Operation::Other,
    }

    let Some(path) = edited_path(input, root) else {
        return Operation::UnplannedEdit;
    };
    let approved = authority.scope().and_then(|s| s.operation(&path));
    let before = std::fs::read(&path).ok();
    let had_content = |bytes: &Vec<u8>| !bytes.trim_ascii().is_empty();
    if let Some(before) = before.as_ref().filter(|b| had_content(b)) {
        let after = if tool == "write_file" {
            input
                .get("content")
                .and_then(Value::as_str)
                .map(str::to_string)
        } else {
            crate::llm::tools::edit::preview(input, &String::from_utf8_lossy(before))
        };
        if after.is_some_and(|text| text.trim().is_empty()) {
            return Operation::Destructive;
        }
    }
    match approved {
        // To be deleted: new content is not what was approved.
        None | Some(FileOperation::Delete) => Operation::UnplannedEdit,
        Some(FileOperation::Create)
            if tool == "write_file" && before.is_some() && !created.contains(&path) =>
        {
            Operation::Destructive
        }
        Some(_) => Operation::PlannedEdit,
    }
}

/// The file an edit tool's `input` names, absolute with symlinks resolved.
/// `None` when it names none, or two different ones.
pub fn edited_path(input: &Value, root: &Path) -> Option<PathBuf> {
    let named = |key: &str| {
        input
            .get(key)
            .and_then(Value::as_str)
            .map(|p| resolve_in(p, root))
    };
    match (named("path"), named("file_path")) {
        (Some(a), Some(b)) => (a == b).then_some(a),
        (a, b) => a.or(b),
    }
}

/// Programs that delete, rename or empty files, in lower case. The PowerShell
/// and `cmd` names are matched in both shells.
const DESTRUCTIVE_PROGRAMS: &[&str] = &[
    "rm",
    "rmdir",
    "unlink",
    "shred",
    "truncate",
    "mv",
    "remove-item",
    "ri",
    "rd",
    "del",
    "erase",
    "clear-content",
    "clc",
    "move-item",
    "mi",
    "move",
    "rename-item",
    "rni",
    "ren",
];

/// Programs that run the command given to them as arguments.
const WRAPPERS: &[&str] = &[
    "sudo", "doas", "env", "nohup", "nice", "ionice", "time", "command", "builtin", "exec",
    "xargs", "timeout", "stdbuf", "setsid", "busybox",
];

/// Words of the shell's grammar that a command can follow.
const KEYWORDS: &[&str] = &[
    "if", "then", "elif", "else", "while", "until", "do", "!", "{", "(", ")", "}",
];

/// Whether `command` is recognised as deleting, renaming or emptying files,
/// or as discarding work in Git. Best effort: a script or a test can still do
/// so, which is why other commands keep their own rules.
pub fn is_destructive_command(command: &str) -> bool {
    scan(command, 0)
}

fn scan(command: &str, depth: usize) -> bool {
    // Nested deeper than anything reasonable: ask.
    if depth > 8 {
        return true;
    }
    let (commands, nested) = split_commands(command);
    commands.iter().any(|words| destroys(words, depth))
        || nested.iter().any(|inner| scan(inner, depth + 1))
}

/// The simple commands of a shell text as words with quotes removed, and the
/// texts of its command substitutions.
fn split_commands(text: &str) -> (Vec<Vec<String>>, Vec<String>) {
    let mut commands = Vec::new();
    let mut nested = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut word: Option<String> = None;
    let chars: Vec<char> = text.chars().collect();
    let mut quote: Option<char> = None;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        i += 1;
        if quote == Some('\'') {
            match c {
                '\'' => quote = None,
                _ => word.get_or_insert_default().push(c),
            }
            continue;
        }
        match c {
            '\\' => {
                if let Some(next) = chars.get(i) {
                    // A line continuation joins the lines.
                    if *next != '\n' {
                        word.get_or_insert_default().push(*next);
                    }
                    i += 1;
                }
            }
            '`' => {
                let end = chars[i..].iter().position(|c| *c == '`');
                let end = end.map_or(chars.len(), |n| i + n);
                nested.push(chars[i..end].iter().collect());
                word.get_or_insert_default();
                i = end + 1;
            }
            '$' if chars.get(i) == Some(&'(') => {
                let start = i + 1;
                let mut open = 1;
                i = start;
                while i < chars.len() && open > 0 {
                    match chars[i] {
                        '(' => open += 1,
                        ')' => open -= 1,
                        _ => {}
                    }
                    i += 1;
                }
                let end = if open == 0 { i - 1 } else { i };
                nested.push(chars[start..end].iter().collect());
                word.get_or_insert_default();
            }
            '"' if quote.is_some() => quote = None,
            _ if quote.is_some() => word.get_or_insert_default().push(c),
            '"' | '\'' => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            ';' | '|' | '&' | '\n' | '(' | ')' | '{' | '}' => {
                // Braces only separate as words of their own: `{a,b}`.
                if matches!(c, '{' | '}') && word.is_some() {
                    word.get_or_insert_default().push(c);
                    continue;
                }
                words.extend(word.take());
                commands.push(std::mem::take(&mut words));
            }
            c if c.is_whitespace() => words.extend(word.take()),
            c => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word.take());
    commands.push(words);
    (commands, nested)
}

/// The program a word names: no directory, no `.exe`, lower case.
fn program(word: &str) -> String {
    let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
    let name = name.to_ascii_lowercase();
    name.strip_suffix(".exe").unwrap_or(&name).to_string()
}

fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

fn destroys(words: &[String], depth: usize) -> bool {
    let start = words
        .iter()
        .position(|w| !is_assignment(w) && !KEYWORDS.contains(&w.as_str()));
    let Some(start) = start else {
        return false;
    };
    let args = &words[start + 1..];
    let has = |flags: &[&str]| args.iter().any(|a| flags.contains(&a.as_str()));
    // Any argument may be where the inner command starts: options of the
    // wrapper can take values.
    let any_suffix = |from: usize| (from..args.len()).any(|i| destroys(&args[i..], depth + 1));
    if depth > 8 {
        return true;
    }
    match program(&words[start]).as_str() {
        name if DESTRUCTIVE_PROGRAMS.contains(&name) => true,
        name if WRAPPERS.contains(&name) => any_suffix(0),
        "sh" | "bash" | "dash" | "zsh" | "ksh" | "fish" => args
            .iter()
            .position(|a| a.starts_with('-') && !a.starts_with("--") && a.contains('c'))
            .is_some_and(|i| args[i + 1..].iter().any(|text| scan(text, depth + 1))),
        "eval" | "powershell" | "pwsh" | "cmd" | "invoke-expression" | "iex" => {
            // The command may be one quoted argument, or all of them.
            scan(&args.join(" "), depth + 1)
                || any_suffix(0)
                || args.iter().any(|a| a.contains(' ') && scan(a, depth + 1))
        }
        "find" => {
            has(&["-delete"])
                || args
                    .iter()
                    .position(|a| matches!(a.as_str(), "-exec" | "-execdir" | "-ok" | "-okdir"))
                    .is_some_and(|i| any_suffix(i + 1))
        }
        "fd" | "fdfind" => args
            .iter()
            .position(|a| matches!(a.as_str(), "-x" | "-X" | "--exec" | "--exec-batch"))
            .is_some_and(|i| any_suffix(i + 1)),
        "rsync" => args.iter().any(|a| a.starts_with("--del")),
        "git" => git_destroys(args),
        _ => false,
    }
}

fn git_destroys(args: &[String]) -> bool {
    // Global options before the subcommand.
    let mut i = 0;
    while let Some(arg) = args.get(i) {
        if !arg.starts_with('-') {
            break;
        }
        let takes_value = matches!(
            arg.as_str(),
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" | "--exec-path"
        );
        i += if takes_value { 2 } else { 1 };
    }
    let Some(subcommand) = args.get(i) else {
        return false;
    };
    let args = &args[i + 1..];
    let long = |flag: &str| {
        args.iter()
            .any(|a| a == flag || a.starts_with(&format!("{flag}=")))
    };
    // `-f`, also inside a group such as `-fd`.
    let short = |flag: char| {
        args.iter()
            .any(|a| a.starts_with('-') && !a.starts_with("--") && a.contains(flag))
    };
    match subcommand.as_str() {
        "reset" => long("--hard"),
        "clean" => !(short('n') || long("--dry-run")),
        "checkout" => {
            // With a path or `--force` it discards local changes, and only
            // Git can tell a path from a branch: `git checkout notes`.
            let operand = args.iter().any(|a| !a.starts_with('-'));
            let creates = short('b') || short('B') || long("--orphan");
            args.iter().any(|a| a == "--" || a == ".")
                || short('f')
                || long("--force")
                || long("--pathspec-from-file")
                || (operand && !creates)
        }
        "switch" => short('f') || long("--force") || long("--discard-changes"),
        // Unstaging alone changes no file.
        "restore" => !(short('S') || long("--staged")) || short('W') || long("--worktree"),
        "push" => {
            short('f')
                || short('d')
                || long("--force")
                || long("--force-with-lease")
                || long("--delete")
                || long("--mirror")
                || long("--prune")
                || args
                    .iter()
                    .any(|a| a.starts_with('+') || a.starts_with(':'))
        }
        "rm" | "mv" => true,
        "branch" => short('D') || (long("--delete") && long("--force")),
        "stash" => args.iter().any(|a| a == "drop" || a == "clear"),
        "worktree" => args.iter().any(|a| a == "remove"),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
