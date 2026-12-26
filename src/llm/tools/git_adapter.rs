//! From tool calls to git operations (docs/git-checkpoints.md §8.1).
//!
//! Reads the git commands out of a shell text, so that [`crate::git::policy`]
//! can judge them. It reads what is written there and no more: a script that
//! calls git is met by the wrapper, and by the comparison afterwards.

use crate::git::policy::{self, GitClass, GitOperation, Word};
use crate::llm::tools::sandbox::resolve_in;
use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// What a tool call does with git.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitCall {
    /// The worst of `operations`.
    pub class: GitClass,
    pub operations: Vec<GitOperation>,
    /// The call is `git` itself, reading the session's own repository, and
    /// nothing else: it can run without asking.
    pub only_reads: bool,
    /// The command names a git directory, where the checkpoints are too.
    pub names_git_dir: bool,
}

impl GitCall {
    /// The operations that decided its class.
    pub fn display(&self) -> String {
        let worst = self.operations.iter().filter(|op| op.class == self.class);
        let shown: Vec<String> = worst.map(GitOperation::display).collect();
        shown.join("; ")
    }
}

/// `None` when the call has nothing to do with git.
pub fn inspect(tool: &str, input: &Value, root: &Path) -> Option<GitCall> {
    let text = |key: &str| input.get(key).and_then(Value::as_str);
    let mut scan = match tool {
        "bash" | "powershell" => {
            let dir = text("working_dir").or_else(|| text("directory"));
            let dir = dir.map_or_else(|| root.to_path_buf(), |d| root.join(d));
            Scan::of(text("command")?, dir, tool == "powershell")
        }
        "execute_code" if matches!(text("language"), Some("sh" | "bash")) => {
            Scan::of(text("code")?, root.to_path_buf(), false)
        }
        _ => {
            let class = mcp_class(tool)?;
            return Some(GitCall {
                class,
                operations: vec![GitOperation {
                    class,
                    args: vec![tool.to_string()],
                    dir: None,
                    dynamic: false,
                }],
                only_reads: false,
                names_git_dir: false,
            });
        }
    };
    if scan.names_git_dir {
        // Even an ordinary program can destroy the repository from here.
        scan.operations.push(GitOperation {
            class: GitClass::Destructive,
            args: vec!["(names the .git directory)".to_string()],
            dir: None,
            dynamic: false,
        });
    }
    let class = scan.operations.iter().map(|op| op.class).max()?;
    Some(GitCall {
        class,
        only_reads: class == GitClass::Read && scan.is_plain_git() && scan.stays_in(root, tool),
        operations: scan.operations,
        names_git_dir: scan.names_git_dir,
    })
}

/// A tool of an MCP server whose name says git.
fn mcp_class(tool: &str) -> Option<GitClass> {
    let name = tool.strip_prefix("mcp__")?.to_ascii_lowercase();
    let words: Vec<&str> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    if !words.iter().any(|w| matches!(*w, "git" | "libgit2")) {
        return None;
    }
    const READS: &[&str] = &[
        "status", "diff", "log", "show", "blame", "list", "get", "read", "search",
    ];
    const NEUTRAL: &[&str] = &[
        "git", "libgit2", "mcp", "server", "repo", "branch", "branches", "tag", "tags", "staged",
        "unstaged", "file", "files", "commit", "commits", "history", "remote", "remotes",
    ];
    let reads = words.iter().any(|w| READS.contains(w))
        && words
            .iter()
            .all(|w| READS.contains(w) || NEUTRAL.contains(w));
    Some(if reads {
        GitClass::Read
    } else {
        GitClass::Destructive
    })
}

/// The git operations of a shell text, read in no particular directory.
pub(crate) fn is_destructive(args: &[String]) -> bool {
    policy::classify_args(args, None).class >= GitClass::Destructive
}

/// Whether `command` is one git command that only reads.
pub(crate) fn is_reading_git(command: &str, dir: &Path) -> bool {
    let scan = Scan::of(command, dir.to_path_buf(), false);
    scan.is_plain_git()
        && !scan.names_git_dir
        && scan.operations.iter().all(|op| op.class == GitClass::Read)
}

#[derive(Default)]
struct Scan {
    operations: Vec<GitOperation>,
    /// Simple commands seen, nested ones included.
    commands: usize,
    /// One of them is the word `git`: no path to a program that has this
    /// name, and no other program in front that would be the one to run.
    plain_git: bool,
    redirects: bool,
    names_git_dir: bool,
}

/// Programs that run the command given to them as arguments.
const WRAPPERS: &[&str] = &[
    "sudo", "doas", "env", "nohup", "nice", "ionice", "time", "command", "builtin", "exec",
    "xargs", "timeout", "stdbuf", "setsid", "busybox", "parallel", "watch", "strace", "script",
];

const SHELLS: &[&str] = &["sh", "bash", "dash", "zsh", "ksh", "fish"];

const EVALUATORS: &[&str] = &[
    "eval",
    "powershell",
    "pwsh",
    "cmd",
    "invoke-expression",
    "iex",
];

const KEYWORDS: &[&str] = &[
    "if", "then", "elif", "else", "while", "until", "do", "!", "{", "}",
];

/// Options whose argument is a pattern: it leaves `.git` out, or finds it.
const PATTERN_OPTIONS: &[&str] = &[
    "-path",
    "-wholename",
    "-name",
    "-iname",
    "-prune",
    "--exclude",
    "--exclude-dir",
    "--ignore",
    "-I",
    "-g",
    "--glob",
    "-E",
];

impl Scan {
    fn of(text: &str, dir: PathBuf, powershell: bool) -> Self {
        let mut scan = Self::default();
        let mut dir = Some(dir);
        scan.text(text, &mut dir, powershell, 0);
        scan
    }

    /// It is one git command and nothing else.
    fn is_plain_git(&self) -> bool {
        self.commands == 1 && self.plain_git && !self.redirects
    }

    /// Everything happens in the repository of `root`. The configuration of
    /// another one can name programs that even `git status` runs.
    fn stays_in(&self, root: &Path, tool: &str) -> bool {
        let root = resolve_in(".", root);
        // `cmd` looks for programs in the current directory first.
        let shadowed = cfg!(windows)
            && tool == "bash"
            && ["exe", "com", "bat", "cmd"]
                .iter()
                .any(|ext| root.join("git").with_extension(ext).exists());
        let here = |op: &GitOperation| {
            let dir = op.dir.as_deref();
            dir.is_some_and(|dir| resolve_in(".", dir) == root)
        };
        !shadowed
            && self
                .operations
                .iter()
                .all(|op| here(op) && reads_within(op, &root))
    }

    /// Something here cannot be read, and may be git.
    fn unreadable(&mut self, what: &str) {
        self.operations.push(GitOperation {
            class: GitClass::Destructive,
            args: vec![what.to_string()],
            dir: None,
            dynamic: true,
        });
    }

    fn text(&mut self, text: &str, dir: &mut Option<PathBuf>, powershell: bool, depth: usize) {
        if depth > 8 {
            if text.contains("git") {
                self.unreadable("(nested too deeply)");
            }
            return;
        }
        let tokens = if powershell {
            tokenize(&powershell_commands(text), true)
        } else {
            tokenize(text, false)
        };
        self.redirects |= tokens.redirects;
        self.names_git_dir |= tokens.outputs.iter().any(|w| in_git_dir(&w.text));
        for words in &tokens.commands {
            if !words.is_empty() {
                self.commands += 1;
                self.command(words, dir, powershell, depth);
            }
        }
        for inner in &tokens.nested {
            self.text(inner, &mut dir.clone(), powershell, depth + 1);
        }
    }

    fn command(
        &mut self,
        words: &[Word],
        dir: &mut Option<PathBuf>,
        powershell: bool,
        depth: usize,
    ) {
        let mut env = Vec::new();
        let mut start = 0;
        for word in words {
            if let Some((name, value)) = assignment(word) {
                env.push((name, value));
            } else if !KEYWORDS.contains(&word.text.as_str()) {
                break;
            }
            start += 1;
        }
        let Some(first) = words.get(start) else {
            return;
        };
        let args = &words[start + 1..];
        let name = program(&first.text);
        if name == "git" {
            self.plain_git |= first.text == "git" && !first.dynamic;
            let op = policy::classify(args, &env, dir.as_deref());
            self.operations.push(op);
            return;
        }
        self.look_for_git_dir(args);
        fn text(word: &Word) -> &str {
            &word.text
        }
        match name.as_str() {
            "cd" | "pushd" | "set-location" | "sl" | "chdir" => {
                let to = args.iter().find(|w| !w.text.starts_with('-'));
                *dir = match (dir.take(), to) {
                    (Some(dir), Some(to)) if !to.dynamic && to.text != "~" => {
                        Some(dir.join(&to.text))
                    }
                    _ => None,
                };
            }
            // Our own commands that change files or history: with `--yes`
            // the agent would confirm them itself.
            "crustly" | "cargo" => {
                let own = args.iter().position(|w| w.text == "git").is_some_and(|at| {
                    args[at + 1..]
                        .iter()
                        .find(|w| !w.text.starts_with('-'))
                        .is_some_and(|w| {
                            w.dynamic
                                || matches!(text(w), "undo" | "rollback" | "commit" | "revert")
                        })
                });
                if own {
                    let words = words[start..].iter().map(|w| w.text.clone()).collect();
                    self.operations.push(GitOperation {
                        class: GitClass::Destructive,
                        args: words,
                        dir: dir.clone(),
                        dynamic: false,
                    });
                }
            }
            name if WRAPPERS.contains(&name) => {
                self.wrapped(args, env, dir, powershell, depth, name == "xargs");
            }
            "find" => {
                let exec = |w: &Word| matches!(text(w), "-exec" | "-execdir" | "-ok" | "-okdir");
                if let Some(at) = args.iter().position(exec) {
                    self.wrapped(&args[at + 1..], env, dir, powershell, depth, true);
                }
            }
            "fd" | "fdfind" => {
                let exec = |w: &Word| matches!(text(w), "-x" | "-X" | "--exec" | "--exec-batch");
                if let Some(at) = args.iter().position(exec) {
                    self.wrapped(&args[at + 1..], env, dir, powershell, depth, true);
                }
            }
            name if SHELLS.contains(&name) => {
                let at = args.iter().position(|w| {
                    w.text.starts_with('-') && !w.text.starts_with("--") && w.text.contains('c')
                });
                if let Some(script) = at.and_then(|at| args[at + 1..].first()) {
                    self.text(&script.text, &mut dir.clone(), false, depth + 1);
                }
            }
            name if EVALUATORS.contains(&name) => {
                let joined: Vec<&str> = args.iter().map(text).collect();
                let inner_powershell =
                    !matches!(name, "eval" | "cmd") || (powershell && name == "iex");
                self.text(
                    &joined.join(" "),
                    &mut dir.clone(),
                    inner_powershell,
                    depth + 1,
                );
            }
            // `$GIT reset --hard`.
            _ if first.dynamic && first.text.to_ascii_lowercase().contains("git") => {
                self.unreadable("(git named by a variable)");
            }
            _ => {}
        }
    }

    /// The command that starts somewhere in `args`, after the wrapper's own
    /// options. `more`: the wrapper adds arguments of its own.
    fn wrapped(
        &mut self,
        args: &[Word],
        mut env: Vec<(String, Word)>,
        dir: &mut Option<PathBuf>,
        powershell: bool,
        depth: usize,
        more: bool,
    ) {
        let interesting = |word: &Word| {
            let name = program(&word.text);
            let name = name.as_str();
            matches!(name, "git" | "crustly" | "find")
                || SHELLS.contains(&name)
                || EVALUATORS.contains(&name)
                || WRAPPERS.contains(&name)
        };
        let Some(at) = args.iter().position(interesting) else {
            return;
        };
        env.extend(args[..at].iter().filter_map(assignment));
        let mut words = args[at..].to_vec();
        if more {
            for word in &mut words {
                word.dynamic |= word.text.contains("{}");
            }
            words.push(Word {
                text: "{}".to_string(),
                dynamic: true,
                splits: true,
            });
        }
        if program(&words[0].text) == "git" {
            let op = policy::classify(&words[1..], &env, dir.as_deref());
            self.operations.push(op);
        } else {
            self.command(&words, &mut dir.clone(), powershell, depth + 1);
        }
    }

    fn look_for_git_dir(&mut self, args: &[Word]) {
        for (i, word) in args.iter().enumerate() {
            let text = &word.text;
            let pattern = text.starts_with(['-', '!'])
                || (i > 0 && PATTERN_OPTIONS.contains(&args[i - 1].text.as_str()));
            self.names_git_dir |= in_git_dir(text) && !pattern;
        }
    }
}

/// Whether a reading operation shows nothing but the repository. `git diff`
/// and others read any file they are given, and `git config` the user's own
/// settings; `ls-remote` contacts a server.
fn reads_within(op: &GitOperation, root: &Path) -> bool {
    let outside = |text: &str| {
        text.starts_with('~')
            || text.split(['/', '\\']).any(|part| part == "..")
            || !resolve_in(text, root).starts_with(root)
    };
    !op.dynamic
        && !matches!(op.subcommand(), "config" | "ls-remote")
        && op.args.iter().skip(1).all(|arg| {
            let (name, value) = arg.split_once('=').unwrap_or((arg, ""));
            // `-f../x`: the value of a short option.
            let hidden = arg.starts_with('-') && !arg.starts_with("--") && arg.contains('/');
            !matches!(name, "--no-index" | "--contents")
                && !hidden
                && !outside(arg)
                && !outside(value)
        })
}

fn in_git_dir(path: &str) -> bool {
    path.split(['/', '\\'])
        .any(|part| part.eq_ignore_ascii_case(".git"))
}

/// The program a word names: no directory, no `.exe`, lower case.
fn program(word: &str) -> String {
    let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
    let name = name.to_ascii_lowercase();
    name.strip_suffix(".exe").unwrap_or(&name).to_string()
}

/// PowerShell text with each assignment, `return` and `.` taken off the command
/// it stands before: `$null = git stash drop` runs `git`, not `$null`.
pub(crate) fn powershell_commands(text: &str) -> String {
    static ASSIGNMENT: Lazy<Regex> = Lazy::new(|| {
        let variable = r"\$(?:\{[^}]*\}|[\w:?]+)(?:\.\w+|\[[^\]\n]*\])*";
        let target = format!(r"{variable}(?:\s*,\s*{variable})*");
        Regex::new(&format!(r"({target})\s*(?:\?\?|[-+*/%])?=")).unwrap()
    });
    static PREFIX: Lazy<Regex> =
        Lazy::new(|| Regex::new(r"(?i)(^|[;{(|&\n])([ \t]*)(?:return|\.)[ \t]+").unwrap());
    let text = ASSIGNMENT.replace_all(text, "$1 ; ");
    PREFIX.replace_all(&text, "$1$2").into_owned()
}

fn assignment(word: &Word) -> Option<(String, Word)> {
    let (name, value) = word.text.split_once('=')?;
    let valid = |c: char| c.is_ascii_alphanumeric() || c == '_';
    (!name.is_empty() && name.chars().all(valid)).then(|| {
        (
            name.to_string(),
            Word {
                text: value.to_string(),
                ..word.clone()
            },
        )
    })
}

#[derive(Default)]
struct Tokens {
    commands: Vec<Vec<Word>>,
    /// Texts of command substitutions.
    nested: Vec<String>,
    redirects: bool,
    /// Where output is redirected to.
    outputs: Vec<Word>,
}

/// What the word after a redirection is.
#[derive(Clone, Copy)]
enum Target {
    /// The end of a here-document.
    Delimiter,
    Input,
    Output,
}

/// Split a shell text into simple commands. Redirections are kept apart; a
/// here-document's body is not taken for commands.
fn tokenize(text: &str, powershell: bool) -> Tokens {
    let chars: Vec<char> = text.chars().collect();
    let escape = if powershell { '`' } else { '\\' };
    let mut out = Tokens::default();
    let mut words: Vec<Word> = Vec::new();
    let mut word: Option<Word> = None;
    // The next word belongs to a redirection.
    let mut target: Option<Target> = None;
    let mut heredocs: Vec<String> = Vec::new();
    let mut quote: Option<char> = None;
    let mut i = 0;

    fn end(
        word: &mut Option<Word>,
        words: &mut Vec<Word>,
        target: &mut Option<Target>,
        heredocs: &mut Vec<String>,
        outputs: &mut Vec<Word>,
    ) {
        let Some(word) = word.take() else {
            return;
        };
        match target.take() {
            Some(Target::Delimiter) => heredocs.push(word.text),
            Some(Target::Output) => outputs.push(word),
            Some(Target::Input) => {}
            None => words.push(word),
        }
    }
    macro_rules! end_word {
        () => {
            end(
                &mut word,
                &mut words,
                &mut target,
                &mut heredocs,
                &mut out.outputs,
            )
        };
    }
    fn current(word: &mut Option<Word>) -> &mut Word {
        word.get_or_insert_with(|| Word::plain(""))
    }

    while i < chars.len() {
        let c = chars[i];
        i += 1;
        if quote == Some('\'') {
            match c {
                '\'' => quote = None,
                _ => current(&mut word).text.push(c),
            }
            continue;
        }
        if c == escape {
            if let Some(next) = chars.get(i) {
                if *next != '\n' {
                    current(&mut word).text.push(*next);
                }
                i += 1;
            }
            continue;
        }
        let expands = |word: &mut Option<Word>| {
            let word = current(word);
            word.dynamic = true;
            word.splits |= quote.is_none();
            word.text.push('$');
        };
        match c {
            '`' => {
                let close = chars[i..].iter().position(|c| *c == '`');
                let close = close.map_or(chars.len(), |n| i + n);
                out.nested.push(chars[i..close].iter().collect());
                expands(&mut word);
                i = close + 1;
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
                let close = if open == 0 { i - 1 } else { i };
                out.nested.push(chars[start..close].iter().collect());
                expands(&mut word);
            }
            '$' if chars
                .get(i)
                .is_some_and(|n| n.is_alphanumeric() || "_{@*#?!'\"".contains(*n)) =>
            {
                // `"$"` ends the quotes; `$"..."` and `$'...'` open them.
                if !(quote.is_some() && chars[i] == '"') {
                    expands(&mut word);
                }
            }
            '"' if quote.is_some() => quote = None,
            _ if quote.is_some() => current(&mut word).text.push(c),
            '"' | '\'' => {
                quote = Some(c);
                current(&mut word);
            }
            '#' if word.is_none() => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            '>' | '<' => {
                // The number in front is a descriptor.
                if word
                    .as_ref()
                    .is_some_and(|w| w.text.chars().all(|c| c.is_ascii_digit()))
                {
                    word = None;
                }
                end_word!();
                out.redirects = true;
                let heredoc = c == '<' && chars.get(i) == Some(&'<');
                let here_string = heredoc && chars.get(i + 1) == Some(&'<');
                // `<>` opens for both.
                let writes = c == '>' || chars.get(i) == Some(&'>');
                while chars
                    .get(i)
                    .is_some_and(|n| matches!(n, '>' | '<' | '&' | '|' | '-'))
                {
                    i += 1;
                }
                target = Some(if writes {
                    Target::Output
                } else if heredoc && !here_string {
                    Target::Delimiter
                } else {
                    Target::Input
                });
            }
            '&' if chars.get(i) == Some(&'>') => end_word!(),
            ';' | '|' | '&' | '\n' | '(' | ')' => {
                end_word!();
                target = None;
                out.commands.push(std::mem::take(&mut words));
                if c == '\n' {
                    for delimiter in heredocs.drain(..) {
                        i = after_heredoc(&chars, i, &delimiter);
                    }
                }
            }
            '{' | ',' | '}' if word.is_some() => {
                let word = current(&mut word);
                word.text.push(c);
                // `{a,b}` becomes two words.
                if c == '}' && word.text.contains('{') && word.text.contains(',') {
                    word.dynamic = true;
                    word.splits = true;
                }
            }
            c if c.is_whitespace() => end_word!(),
            c => current(&mut word).text.push(c),
        }
    }
    end_word!();
    out.commands.push(words);
    out
}

/// Where the text goes on after the here-document that starts at `i`.
fn after_heredoc(chars: &[char], mut i: usize, delimiter: &str) -> usize {
    while i < chars.len() {
        let end = chars[i..].iter().position(|c| *c == '\n');
        let end = end.map_or(chars.len(), |n| i + n);
        let line: String = chars[i..end].iter().collect();
        i = (end + 1).min(chars.len());
        if line.trim() == delimiter {
            break;
        }
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use GitClass::*;

    fn class(command: &str) -> Option<GitClass> {
        let dir = std::env::temp_dir();
        inspect("bash", &json!({ "command": command }), &dir).map(|c| c.class)
    }

    #[test]
    fn git_is_found_wherever_the_shell_runs_it() {
        for command in [
            "git reset --hard",
            "cd sub && git reset --hard",
            "true; git clean -fd",
            "sudo git clean -fd",
            "env A=b git clean -fd",
            "LD_PRELOAD=./x.so git status",
            "A=b git log",
            "echo x > .git/HEAD",
            "echo x >>.git/hooks/pre-commit",
            "ls 2> sub/.git/x",
            "ls &> .git/x",
            "echo x >| \".git/HEAD\"",
            "sh -c 'git clean -fd'",
            "eval \"git clean -fd\"",
            "echo $(git stash drop)",
            "echo `git stash drop`",
            "/usr/bin/git stash drop",
            "git branch | xargs git branch -D",
            "find . -name x -exec git checkout {} \\;",
            "if true; then git stash drop; fi",
            "$GIT reset --hard",
            "crustly git undo --yes",
            "crustly git commit --yes",
            "cargo run -- git undo --yes",
            "rm -rf .git",
            "rm -rf ./.git/refs",
            "GIT_DIR=/x git status",
            "GIT_EXTERNAL_DIFF=./evil git diff",
            "git $CMD",
            "git \"$CMD\" x",
            "git switch $(cat name)",
            "git branch -{D,d} x",
            "git push",
        ] {
            assert_eq!(class(command), Some(Destructive), "{command}");
        }
        for command in ["git push -f", "true && git push origin +main"] {
            assert_eq!(class(command), Some(ForcedPush), "{command}");
        }
    }

    #[test]
    fn ordinary_commands_are_told_apart() {
        for command in [
            "ls -la",
            "echo 'git reset --hard'",
            "grep -r 'git push' src",
            "grep -r x --exclude-dir=.git .",
            "find . -not -path './.git/*'",
            "cat .gitignore",
            "crustly git status",
            "# git reset --hard",
            "cat <<EOF\ngit reset --hard\nEOF",
            "ls > .gitignore",
            "wc -l < .git/HEAD",
        ] {
            assert_eq!(class(command), None, "{command}");
        }
        for command in [
            "git commit -m \"$MESSAGE\"",
            "git commit -m \"$(cat <<'EOF'\nfix: x\nEOF\n)\"",
            "git add . && git commit -m 'a; b'",
            "GIT_AUTHOR_NAME=x git commit -m y",
        ] {
            assert_eq!(class(command), Some(Write), "{command}");
        }
        for command in ["git status", "git log > file", "GIT_PAGER=cat git log 2>&1"] {
            assert_eq!(class(command), Some(Read), "{command}");
        }
    }

    #[test]
    fn only_a_single_reading_command_reads() {
        let root = tempfile::tempdir().unwrap();
        let reads =
            |command: &str| inspect("bash", &json!({ "command": command }), root.path()).unwrap();
        for command in [
            "git status",
            "LC_ALL=C git log",
            "git -C . diff",
            "git diff main..topic -- src/a.rs",
            "git log --format=%H HEAD~3.. --grep=x",
            "git show HEAD:src/a.rs",
        ] {
            assert!(reads(command).only_reads, "{command}");
        }
        assert!(reads("git log --oneline -5 | cat").class == Read);
        for command in [
            "git log > f",
            "git status; touch x",
            "git log | sh",
            "git add .",
            // Another program runs.
            "env rm -rf src git status",
            "nice ./x git status",
            "./git status",
            "tools/git status",
            "LD_PRELOAD=./x.so git status",
            // Another repository's settings apply.
            "git -C tmp status",
            "git --git-dir=x.git log",
            "git --work-tree tmp status",
            // Files outside the repository, or a server.
            "git diff --no-index a b",
            "git diff /dev/null /etc/passwd",
            "git diff a ../b",
            "git diff -- ~/.ssh/id_rsa",
            "git diff -- \"$HOME/x\"",
            "git blame --contents=/etc/passwd a",
            "git blame --contents /etc/passwd a",
            "git blame --ignore-revs-file=/etc/passwd a",
            "git grep -f/etc/passwd",
            "git config --list",
            "git ls-remote https://example.com/x",
        ] {
            assert!(!reads(command).only_reads, "{command}");
        }
        let input = json!({ "command": "git status", "working_dir": "tmp" });
        assert!(!inspect("bash", &input, root.path()).unwrap().only_reads);
        assert!(!is_reading_git("./git status", Path::new("/")));
    }

    #[test]
    fn mcp_tools_are_judged_by_name() {
        let class = |name: &str| inspect(name, &json!({}), Path::new("/")).map(|c| c.class);
        assert_eq!(class("mcp__git__git_status"), Some(Read));
        assert_eq!(class("mcp__git__git_diff_staged"), Some(Read));
        assert_eq!(class("mcp__git__git_reset"), Some(Destructive));
        assert_eq!(class("mcp__x__git_show_and_delete"), Some(Destructive));
        assert_eq!(class("mcp__github__get_me"), None);
        assert_eq!(class("write_file"), None);
    }

    #[test]
    fn powershell_has_its_own_escapes() {
        let run = |command: &str| {
            inspect("powershell", &json!({ "command": command }), Path::new("/")).map(|c| c.class)
        };
        assert_eq!(run("& git reset --hard"), Some(Destructive));
        assert_eq!(run("dir; git stash drop"), Some(Destructive));
        assert_eq!(run("git status"), Some(Read));
        assert_eq!(run("C:\\Git\\bin\\git.exe stash drop"), Some(Destructive));
    }

    /// Regression: `$null` was taken for the program.
    #[test]
    fn git_is_found_behind_a_powershell_assignment() {
        let class = |command: &str| {
            inspect("powershell", &json!({ "command": command }), Path::new("/")).map(|c| c.class)
        };
        for command in [
            "$null = git reset --hard",
            "$out=git reset --hard",
            "$a = $b = & git reset --hard",
            "return git reset --hard",
        ] {
            assert_eq!(class(command), Some(Destructive), "{command}");
        }
        assert_eq!(class("$out = git status"), Some(Read));
        assert_eq!(class("Write-Output '$x = git reset --hard'"), None);
    }

    #[test]
    fn cd_is_followed() {
        let call = inspect(
            "bash",
            &json!({ "command": "cd sub && git stash drop", "working_dir": "a" }),
            Path::new("/r"),
        )
        .unwrap();
        assert_eq!(call.operations[0].dir, Some(PathBuf::from("/r/a/sub")));
    }
}
