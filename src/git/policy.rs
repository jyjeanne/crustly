//! What a git operation is allowed to do (docs/git-checkpoints.md §8.1).
//!
//! The policy looks at an operation - subcommand, arguments, repository - and
//! not at the tool or the shell text it came from. Only what is recognised as
//! reading or as an ordinary write is treated as such: an unknown subcommand,
//! an unknown option and whatever cannot be read here is destructive.

use std::path::{Path, PathBuf};

/// Ordered from harmless to worst: a command line is as bad as its worst
/// operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GitClass {
    Read,
    Write,
    Destructive,
    ForcedPush,
}

/// One word of a command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    /// The shell fills in part of it, so what git will get is not known.
    pub dynamic: bool,
    /// ... and it may become several words.
    pub splits: bool,
}

impl Word {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            dynamic: false,
            splits: false,
        }
    }
}

/// One classified operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitOperation {
    pub class: GitClass,
    /// Subcommand and its arguments, global options and aliases resolved.
    pub args: Vec<String>,
    /// Where it runs, `None` when that is not known.
    pub dir: Option<PathBuf>,
    /// The shell fills in some of `args`: what is meant is not known.
    pub dynamic: bool,
}

impl GitOperation {
    pub fn subcommand(&self) -> &str {
        self.args.first().map_or("", String::as_str)
    }

    /// As the user would type it.
    pub fn display(&self) -> String {
        format!("git {}", self.args.join(" "))
    }
}

/// Answer of the execution layer for this command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Execution {
    Run,
    Ask,
    Deny,
}

/// The user's yes to one operation. Built only from the answer to the prompt
/// that states the loss.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DestructiveApproval {
    operation: String,
}

impl DestructiveApproval {
    /// The user said yes to the operation whose fingerprint is `operation`.
    pub(crate) fn answered(operation: &str) -> Self {
        Self {
            operation: operation.to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    Run,
    /// The usual prompt.
    Ask,
    /// The prompt that states the loss. It also answers the execution
    /// question.
    ConfirmLoss,
    Refuse,
}

/// Combine the two authorizations: may the command run at all, and did the
/// user accept this particular loss.
pub fn git_gate(
    class: GitClass,
    execution: Execution,
    operation: &str,
    approval: Option<&DestructiveApproval>,
    forced_push_allowed: bool,
    user_present: bool,
) -> Gate {
    let ask = |gate| if user_present { gate } else { Gate::Refuse };
    match (class, execution) {
        (_, Execution::Deny) => Gate::Refuse,
        (GitClass::ForcedPush, _) if !forced_push_allowed => Gate::Refuse,
        (GitClass::Destructive | GitClass::ForcedPush, _) => match approval {
            Some(a) if a.operation == operation => Gate::Run,
            _ => ask(Gate::ConfirmLoss),
        },
        (_, Execution::Run) => Gate::Run,
        (_, Execution::Ask) => ask(Gate::Ask),
    }
}

/// Classify `git <args>` started in `dir` with `env` set in front of it.
pub fn classify(args: &[Word], env: &[(String, Word)], dir: Option<&Path>) -> GitOperation {
    let mut op = classify_with(args, dir, 0);
    if !env.iter().all(|(name, value)| harmless_env(name, value)) {
        op.class = op.class.max(GitClass::Destructive);
    }
    op
}

/// The same for arguments that are known exactly.
pub fn classify_args(args: &[String], dir: Option<&Path>) -> GitOperation {
    let words: Vec<Word> = args.iter().map(Word::plain).collect();
    classify(&words, &[], dir)
}

/// Whether a variable set for the command leaves its meaning alone.
fn harmless_env(name: &str, value: &Word) -> bool {
    let inert = !value.dynamic && matches!(value.text.as_str(), "" | "cat" | "true" | ":");
    match name {
        "GIT_PAGER"
        | "PAGER"
        | "GIT_EDITOR"
        | "EDITOR"
        | "VISUAL"
        | "GIT_SEQUENCE_EDITOR"
        | "GIT_ASKPASS" => inert,
        "GIT_TERMINAL_PROMPT" | "GIT_OPTIONAL_LOCKS" | "GIT_LITERAL_PATHSPECS" => true,
        _ if name.starts_with("GIT_AUTHOR_") || name.starts_with("GIT_COMMITTER_") => true,
        "LANG" | "LANGUAGE" | "TZ" | "TERM" | "NO_COLOR" | "FORCE_COLOR" | "CLICOLOR"
        | "CLICOLOR_FORCE" | "COLUMNS" | "LINES" | "CI" => true,
        // Any other can load code (`LD_PRELOAD`) or lead git elsewhere
        // (`PATH`, `HOME`).
        _ => name.starts_with("LC_"),
    }
}

fn classify_with(args: &[Word], dir: Option<&Path>, depth: usize) -> GitOperation {
    let mut dir = dir.map(Path::to_path_buf);
    let mut floor = GitClass::Read;
    let mut i = 0;
    let destructive = |args: &[Word], dir: Option<PathBuf>| GitOperation {
        class: GitClass::Destructive,
        args: args.iter().map(|w| w.text.clone()).collect(),
        dir,
        dynamic: args.iter().any(|w| w.dynamic),
    };
    while let Some(arg) = args.get(i) {
        if !arg.text.starts_with('-') && !arg.dynamic {
            break;
        }
        let (name, attached) = match arg.text.split_once('=') {
            Some((name, value)) => (name, Some(value.to_string())),
            None => (arg.text.as_str(), None),
        };
        let next = args.get(i + 1);
        match name {
            _ if arg.dynamic => return destructive(&args[i..], None),
            "--no-pager"
            | "-P"
            | "-p"
            | "--paginate"
            | "--no-optional-locks"
            | "--literal-pathspecs"
            | "--no-replace-objects"
            | "--no-advice" => i += 1,
            "--version" | "-v" | "--help" | "-h" => {
                return GitOperation {
                    class: floor,
                    args: vec![name.to_string()],
                    dir,
                    dynamic: false,
                }
            }
            "-C" => {
                let Some(to) = next.filter(|w| !w.dynamic) else {
                    return destructive(&args[i..], None);
                };
                dir = dir.map(|d| d.join(&to.text));
                i += 2;
            }
            "-c" => {
                let safe = next.is_some_and(|w| !w.splits && harmless_setting(&w.text));
                floor = floor.max(if safe {
                    GitClass::Write
                } else {
                    GitClass::Destructive
                });
                i += 2;
            }
            // Another repository than the directory says: what is lost there
            // is not computed.
            "--git-dir" | "--work-tree" => {
                dir = None;
                i += if attached.is_some() { 1 } else { 2 };
            }
            _ => return destructive(&args[i..], dir),
        }
    }
    let Some(subcommand) = args.get(i) else {
        return GitOperation {
            class: floor,
            args: Vec::new(),
            dir,
            dynamic: false,
        };
    };
    let rest = &args[i + 1..];
    let class = match of_subcommand(&subcommand.text, rest, dir.as_deref()) {
        Some(class) => class,
        None => {
            // Not known here: an alias, or something to ask about.
            if let Some(words) = (depth < 10)
                .then(|| alias(&subcommand.text, dir.as_deref()))
                .flatten()
            {
                let words: Vec<Word> = words
                    .into_iter()
                    .map(Word::plain)
                    .chain(rest.iter().cloned())
                    .collect();
                let mut op = classify_with(&words, dir.as_deref(), depth + 1);
                op.class = op.class.max(floor);
                return op;
            }
            GitClass::Destructive
        }
    };
    GitOperation {
        class: class.max(floor),
        args: args[i..].iter().map(|w| w.text.clone()).collect(),
        dir,
        dynamic: args[i..].iter().any(|w| w.dynamic),
    }
}

/// `-c key=value` that names no program and changes no safety setting.
fn harmless_setting(setting: &str) -> bool {
    let key = setting.split('=').next().unwrap_or_default();
    let key = key.to_ascii_lowercase();
    matches!(
        key.as_str(),
        "user.name" | "user.email" | "core.quotepath" | "init.defaultbranch" | "commit.gpgsign"
    ) || key.starts_with("color.")
        || key.starts_with("advice.")
        || setting.eq_ignore_ascii_case("core.pager=cat")
}

/// The words an alias stands for. `None` when there is none, or when it runs
/// a shell command (`!...`), which nothing here can read.
fn alias(name: &str, dir: Option<&Path>) -> Option<Vec<String>> {
    let valid = |c: char| c.is_ascii_alphanumeric() || c == '-';
    if name.is_empty() || !name.chars().all(valid) {
        return None;
    }
    let config = dir
        .and_then(|d| git2::Repository::discover(d).ok())
        .and_then(|r| r.config().ok())
        .or_else(|| git2::Config::open_default().ok())?
        .snapshot()
        .ok()?;
    let text = config.get_string(&format!("alias.{name}")).ok()?;
    if text.trim_start().starts_with('!') {
        return None;
    }
    shell_words::split(&text).ok().filter(|w| !w.is_empty())
}

/// The options a subcommand is known to take. A long option written `name=`
/// may carry an attached value; one in `values` takes the next word when it
/// has none attached.
struct Syntax {
    short: &'static str,
    short_values: &'static str,
    long: &'static [&'static str],
    values: &'static [&'static str],
}

#[derive(Default)]
struct Parsed {
    /// Short options as `-x`, long ones as `--name`.
    options: Vec<String>,
    operands: Vec<Word>,
    /// Index of the first operand after `--`.
    after_dashes: Option<usize>,
}

impl Parsed {
    fn has(&self, names: &[&str]) -> bool {
        self.options.iter().any(|o| names.contains(&o.as_str()))
    }

    /// An operand whose text the shell decides could be an option.
    fn is_uncertain(&self) -> bool {
        let sure = self.after_dashes.unwrap_or(self.operands.len());
        self.operands[..sure].iter().any(|w| w.dynamic)
    }
}

/// `None` when an option is not in `syntax`, or its text is not known.
fn parse(args: &[Word], syntax: &Syntax) -> Option<Parsed> {
    let mut parsed = Parsed::default();
    let mut words = args.iter();
    while let Some(word) = words.next() {
        let text = word.text.as_str();
        if text == "--" && !word.dynamic {
            parsed.after_dashes = Some(parsed.operands.len());
            parsed.operands.extend(words.cloned());
            break;
        }
        if text == "-" || !text.starts_with('-') {
            parsed.operands.push(word.clone());
            continue;
        }
        if word.splits {
            return None;
        }
        if let Some(long) = text.strip_prefix("--") {
            let (name, attached) = match long.split_once('=') {
                Some((name, _)) => (name, true),
                None => (long, false),
            };
            // `"--$x"`; a value may hold anything.
            if word.dynamic && !attached {
                return None;
            }
            let takes = syntax.values.contains(&name);
            let known = takes
                || syntax
                    .long
                    .iter()
                    .any(|l| *l == name || (l.strip_suffix('=') == Some(name)));
            if !known {
                return None;
            }
            if takes && !attached && words.next().is_none_or(|value| value.splits) {
                return None;
            }
            parsed.options.push(format!("--{name}"));
            continue;
        }
        let letters = text[1..].char_indices();
        for (at, letter) in letters {
            if syntax.short_values.contains(letter) {
                parsed.options.push(format!("-{letter}"));
                let attached = at + letter.len_utf8() < text.len() - 1;
                if !attached && words.next().is_none_or(|value| value.splits) {
                    return None;
                }
                break;
            }
            if word.dynamic || !syntax.short.contains(letter) {
                return None;
            }
            parsed.options.push(format!("-{letter}"));
        }
    }
    Some(parsed)
}

/// Subcommands that only read, with [`READ_OPTIONS`].
const READERS: &[&str] = &[
    "annotate",
    "blame",
    "cat-file",
    "check-ignore",
    "cherry",
    "count-objects",
    "describe",
    "diff",
    "diff-files",
    "diff-index",
    "diff-tree",
    "for-each-ref",
    "grep",
    "log",
    "ls-files",
    "ls-tree",
    "merge-base",
    "name-rev",
    "rev-list",
    "rev-parse",
    "shortlog",
    "show",
    "show-branch",
    "show-ref",
    "status",
    "version",
    "whatchanged",
];

/// Long options of the reading subcommands. Left out on purpose: `--output`
/// writes a file; `--ext-diff`, `--textconv`, `--filters`, `--show-signature`
/// and `--open-files-in-pager` run programs.
const READ_OPTIONS: &str = " \
    abbrev abbrev-commit abbrev-ref absolute-git-dir after after-context ahead-behind all \
    all-match always anchored ancestry-path and author author-date-order base basic-regexp batch \
    batch-all-objects batch-check before before-context binary bisect boundary branch branches \
    break break-rewrites broken build-options cached candidates cc check cherry cherry-mark \
    cherry-pick children clear-decorations color color-moved color-moved-ws color-words column \
    combined-all-paths committer compact-summary contains contents context count cumulative date \
    date-order debug decorate decorate-refs decorate-refs-exclude deduplicate default \
    default-prefix deleted dense dereference diff-algorithm diff-filter diff-merges directory \
    dirstat dirty disambiguate do-walk dst-prefix email encoding eol error-unmatch exact-match \
    exclude exclude-first-parent-only exclude-from exclude-hidden exclude-per-directory \
    exclude-standard exists exit-code expand-tabs extended-regexp files-with-matches \
    files-without-match find-copies find-copies-harder find-object find-renames first-parent \
    fixed-strings flags follow fork-point format full-diff full-history full-index full-name \
    full-tree function-context git-common-dir git-dir git-path glob graph grep grep-reflog group \
    hash head heading heads histogram human-readable ignore-all-space ignore-blank-lines \
    ignore-case ignore-cr-at-eol ignore-matching-lines ignore-missing ignore-rev \
    ignore-revs-file ignore-space-at-eol ignore-space-change ignore-submodules ignored \
    incremental indent-heuristic independent inter-hunk-context invert-grep invert-match \
    irreversible-delete is-ancestor is-bare-repository is-inside-git-dir is-inside-work-tree \
    is-shallow-repository ita-invisible-in-index killed left-only left-right line-number \
    line-porcelain line-prefix local-env-vars log-size long mailmap match max-count max-depth \
    max-parents merge merge-base merged merges min-parents minimal modified name-only name-status \
    no-abbrev no-abbrev-commit no-ahead-behind no-color no-color-moved no-column no-contains \
    no-decorate no-diff-merges no-empty-directory no-exclude-standard no-expand-tabs no-ext-diff \
    no-flags no-graph no-indent-heuristic no-index no-mailmap no-max-parents no-merged no-merges \
    no-min-parents no-notes no-patch no-prefix no-progress no-recursive no-relative \
    no-rename-empty no-renames no-revs no-textconv no-walk non-matching not notes null numbered \
    numstat object-only objects octopus omit-empty oneline only-matching or others ours parents \
    patch patch-with-raw patch-with-stat path-format patience perl-regexp pickaxe-all \
    pickaxe-regex points-at porcelain pretty progress quiet raw recurse-submodules recursive \
    reflog refs regexp-ignore-case relative relative-date remerge-diff remotes remove-empty \
    renames reverse revs-only right-only root score-debug shortstat short show-cdup show-email \
    show-function show-linear-break show-name show-notes show-number show-object-format \
    show-prefix show-pulls show-stash show-stats show-superproject-working-tree show-toplevel \
    simplify-by-decoration simplify-merges since skip skip-to rotate-to sort source sparse \
    src-prefix sq stage staged stat stdin submodule summary symbolic symbolic-full-name tags \
    text theirs threads timestamp topo-order unified unmerged unordered until untracked \
    untracked-files use-mailmap verbose verify walk-reflogs with-tree word-diff word-diff-regex \
    word-regexp ws-error-highlight ";

fn reads(args: &[Word], refused_short: &str) -> bool {
    let end = args.iter().position(|w| w.text == "--" && !w.dynamic);
    args[..end.unwrap_or(args.len())].iter().all(|word| {
        if word.dynamic {
            return false;
        }
        let Some(option) = word.text.strip_prefix('-') else {
            return true;
        };
        match option.strip_prefix('-') {
            Some(long) => {
                let name = long.split('=').next().unwrap_or_default();
                !name.is_empty() && READ_OPTIONS.contains(&format!(" {name} "))
            }
            None => !option.contains(|c| refused_short.contains(c)),
        }
    })
}

/// `None` for a subcommand that is not known.
fn of_subcommand(name: &str, args: &[Word], dir: Option<&Path>) -> Option<GitClass> {
    use GitClass::*;
    let when = |read: bool| if read { Read } else { Destructive };
    if READERS.contains(&name) {
        // `git grep -O` opens a pager of the caller's choice.
        let refused = if name == "grep" { "O" } else { "" };
        return Some(when(reads(args, refused)));
    }
    let first = args.first().map_or("", |w| w.text.as_str());
    let tail = args.get(1..).unwrap_or_default();
    Some(match name {
        "branch" => branch(args),
        "tag" => tag(args),
        "remote" => when(match first {
            "" => args.is_empty(),
            "-v" | "--verbose" => tail.is_empty(),
            "get-url" => reads_only(tail, &["--push", "--all"]),
            _ => false,
        }),
        "reflog" => when(match first {
            "expire" | "delete" | "drop" | "write" => false,
            _ => reads(args, ""),
        }),
        "stash" => stash(args),
        "worktree" => {
            when(first == "list" && reads_only(tail, &["--porcelain", "-v", "--verbose", "-z"]))
        }
        "submodule" => when(first == "status" && reads_only(tail, &["--cached", "--recursive"])),
        "config" => when(config_reads(args)),
        "var" | "help" => Read,
        // Without `--upload-pack`, and without a helper (`ext::...`): they
        // run programs.
        "ls-remote" => {
            const OPTIONS: &[&str] = &[
                "-h",
                "--heads",
                "-b",
                "--branches",
                "-t",
                "--tags",
                "--refs",
                "-q",
                "--quiet",
                "--exit-code",
                "--get-url",
                "--symref",
                "--",
            ];
            let mut words = args.iter();
            when(words.all(|w| {
                reads_only(std::slice::from_ref(w), OPTIONS) && !w.text.contains("::")
                    || !w.dynamic && w.text.starts_with("--sort=")
            }))
        }
        "symbolic-ref" => when(
            args.iter().filter(|w| !w.text.starts_with('-')).count() == 1
                && reads_only(args, &["-q", "--quiet", "--short"]),
        ),
        "hash-object" => when(reads_only(args, &["--stdin", "--no-filters", "-t"])),
        "clean" => when(clean_is_dry(args)),
        "add" => write_if(args, &ADD, |_| true),
        "commit" => write_if(args, &COMMIT, |_| true),
        "switch" => write_if(args, &SWITCH, |_| true),
        "checkout" => checkout(args, dir),
        "fetch" => write_if(args, &FETCH, |p| {
            // `+a:b` and `a:b` write local refs.
            !p.operands.iter().any(|w| w.text.starts_with('+'))
        }),
        "merge" => write_if(args, &MERGE, |_| true),
        "init" => write_if(args, &INIT, |_| true),
        "clone" => write_if(args, &CLONE, |p| {
            !p.operands.iter().any(|w| w.text.starts_with("ext::"))
        }),
        "push" => push(args),
        "reset" | "restore" | "rebase" | "rm" | "gc" | "prune" | "update-ref" | "filter-branch"
        | "pull" | "mv" | "cherry-pick" | "revert" | "am" | "apply" => Destructive,
        _ => return None,
    })
}

fn reads_only(args: &[Word], options: &[&str]) -> bool {
    args.iter()
        .all(|w| !w.dynamic && (!w.text.starts_with('-') || options.contains(&w.text.as_str())))
}

fn write_if(args: &[Word], syntax: &Syntax, more: impl Fn(&Parsed) -> bool) -> GitClass {
    match parse(args, syntax) {
        Some(parsed) if !parsed.is_uncertain() && more(&parsed) => GitClass::Write,
        _ => GitClass::Destructive,
    }
}

const ADD: Syntax = Syntax {
    short: "nvAuNifep",
    short_values: "",
    long: &[
        "dry-run",
        "verbose",
        "all",
        "no-ignore-removal",
        "no-all",
        "ignore-removal",
        "update",
        "intent-to-add",
        "force",
        "refresh",
        "ignore-errors",
        "ignore-missing",
        "renormalize",
        "chmod=",
        "patch",
        "interactive",
        "pathspec-file-nul",
    ],
    values: &["pathspec-from-file"],
};

/// Without `--amend`, and without `--no-verify`: skipping the user's hooks is
/// theirs to decide.
const COMMIT: Syntax = Syntax {
    short: "aqvsoieSuz",
    short_values: "mFtCc",
    long: &[
        "all",
        "quiet",
        "verbose",
        "signoff",
        "no-signoff",
        "gpg-sign=",
        "no-gpg-sign",
        "only",
        "include",
        "allow-empty",
        "allow-empty-message",
        "dry-run",
        "short",
        "porcelain",
        "long",
        "branch",
        "no-edit",
        "edit",
        "no-post-rewrite",
        "status",
        "no-status",
        "untracked-files=",
        "pathspec-file-nul",
        "reset-author",
    ],
    values: &[
        "message",
        "file",
        "author",
        "date",
        "trailer",
        "template",
        "cleanup",
        "reuse-message",
        "reedit-message",
        "fixup",
        "squash",
        "pathspec-from-file",
    ],
};

/// Without `-C`, `-f`, `--discard-changes` and `--merge`.
const SWITCH: Syntax = Syntax {
    short: "dqt",
    short_values: "c",
    long: &[
        "detach",
        "quiet",
        "progress",
        "no-progress",
        "track=",
        "no-track",
        "guess",
        "no-guess",
    ],
    values: &["create", "orphan"],
};

const CHECKOUT: Syntax = Syntax {
    short: "dqtl",
    short_values: "b",
    long: &[
        "detach",
        "quiet",
        "progress",
        "no-progress",
        "track=",
        "no-track",
        "guess",
        "no-guess",
    ],
    values: &["orphan"],
};

const FETCH: Syntax = Syntax {
    short: "aqvtnj46",
    short_values: "",
    long: &[
        "all",
        "append",
        "quiet",
        "verbose",
        "progress",
        "no-progress",
        "tags",
        "no-tags",
        "unshallow",
        "depth=",
        "deepen=",
        "jobs=",
        "multiple",
        "dry-run",
        "ipv4",
        "ipv6",
        "no-recurse-submodules",
        "atomic",
        "porcelain",
    ],
    values: &["shallow-since", "shallow-exclude", "filter"],
};

const MERGE: Syntax = Syntax {
    short: "nqveS",
    short_values: "mFX",
    long: &[
        "ff",
        "no-ff",
        "ff-only",
        "commit",
        "no-commit",
        "edit",
        "no-edit",
        "squash",
        "no-squash",
        "stat",
        "no-stat",
        "log=",
        "no-log",
        "signoff",
        "no-signoff",
        "quiet",
        "verbose",
        "progress",
        "no-progress",
        "allow-unrelated-histories",
        "continue",
        "gpg-sign=",
        "no-gpg-sign",
    ],
    values: &["message", "file", "into-name", "strategy-option"],
};

const INIT: Syntax = Syntax {
    short: "q",
    short_values: "b",
    long: &["quiet", "bare", "shared="],
    values: &["initial-branch", "object-format"],
};

const CLONE: Syntax = Syntax {
    short: "qvn",
    short_values: "bo",
    long: &[
        "quiet",
        "verbose",
        "progress",
        "no-checkout",
        "bare",
        "mirror",
        "single-branch",
        "no-single-branch",
        "no-tags",
        "shallow-submodules",
        "sparse",
    ],
    values: &["branch", "origin", "depth", "filter", "shallow-since"],
};

const LIST: Syntax = Syntax {
    short: "arvliqn0123456789",
    short_values: "",
    long: &[
        "all",
        "remotes",
        "list",
        "verbose",
        "show-current",
        "ignore-case",
        "color=",
        "no-color",
        "column=",
        "no-column",
        "abbrev=",
        "no-abbrev",
        "omit-empty",
        "contains=",
        "no-contains=",
        "merged=",
        "no-merged=",
    ],
    values: &["sort", "format", "points-at"],
};

/// Options after which the operands of `branch` and `tag` are patterns.
const LISTING: &[&str] = &[
    "-l",
    "--list",
    "-a",
    "--all",
    "-r",
    "--remotes",
    "-n",
    "--show-current",
    "--contains",
    "--no-contains",
    "--merged",
    "--no-merged",
    "--points-at",
];

fn lists(args: &[Word]) -> bool {
    parse(args, &LIST)
        .is_some_and(|p| !p.is_uncertain() && (p.operands.is_empty() || p.has(LISTING)))
}

fn branch(args: &[Word]) -> GitClass {
    const CREATE: Syntax = Syntax {
        short: "tq",
        short_values: "",
        long: &["track=", "no-track", "quiet"],
        values: &[],
    };
    if lists(args) {
        return GitClass::Read;
    }
    write_if(args, &CREATE, |p| !p.operands.is_empty())
}

fn tag(args: &[Word]) -> GitClass {
    const CREATE: Syntax = Syntax {
        short: "as",
        short_values: "mFu",
        long: &["annotate", "sign", "no-sign", "edit"],
        values: &["message", "file", "local-user", "cleanup"],
    };
    if lists(args) {
        return GitClass::Read;
    }
    write_if(args, &CREATE, |p| !p.operands.is_empty())
}

fn stash(args: &[Word]) -> GitClass {
    const PUSH: Syntax = Syntax {
        short: "ukaqSp",
        short_values: "m",
        long: &[
            "include-untracked",
            "no-include-untracked",
            "keep-index",
            "no-keep-index",
            "all",
            "quiet",
            "staged",
            "patch",
            "pathspec-file-nul",
        ],
        values: &["message", "pathspec-from-file"],
    };
    let push = |args: &[Word]| write_if(args, &PUSH, |_| true);
    match args.first().map(|w| w.text.as_str()) {
        None => GitClass::Write,
        Some("list" | "show") if reads(&args[1..], "") => GitClass::Read,
        Some("push" | "save") => push(&args[1..]),
        // `git stash -u`: the same as `push`, without operands.
        Some(option) if option.starts_with('-') => push(args),
        _ => GitClass::Destructive,
    }
}

fn config_reads(args: &[Word]) -> bool {
    const SCOPES: &[&str] = &[
        "--global",
        "--local",
        "--system",
        "--worktree",
        "--show-origin",
        "--show-scope",
        "--name-only",
        "-z",
        "--null",
        "--includes",
        "--no-includes",
        "--bool",
        "--int",
        "--path",
    ];
    const READS: &[&str] = &["--get", "--get-all", "--get-regexp", "-l", "--list"];
    if args.iter().any(|w| w.dynamic) {
        return false;
    }
    let rest: Vec<&str> = args
        .iter()
        .map(|w| w.text.as_str())
        .filter(|t| !SCOPES.contains(t))
        .collect();
    match rest.as_slice() {
        [verb, rest @ ..] if READS.contains(verb) || matches!(*verb, "get" | "list") => rest
            .iter()
            .all(|t| !t.starts_with('-') || matches!(*t, "--all" | "--regexp")),
        // `git config user.name` prints it.
        [name] => !name.starts_with('-') && name.contains('.'),
        _ => false,
    }
}

/// `git clean -n` only says what it would delete.
fn clean_is_dry(args: &[Word]) -> bool {
    const CLEAN: Syntax = Syntax {
        short: "ndfqxX",
        short_values: "e",
        long: &["dry-run", "force", "quiet"],
        values: &["exclude"],
    };
    parse(args, &CLEAN).is_some_and(|p| !p.is_uncertain() && p.has(&["-n", "--dry-run"]))
}

/// Changing branch keeps local edits; naming a path discards them, without a
/// word.
fn checkout(args: &[Word], dir: Option<&Path>) -> GitClass {
    write_if(args, &CHECKOUT, |p| {
        if p.after_dashes.is_some_and(|at| at < p.operands.len()) {
            return false;
        }
        let creates = p.has(&["-b", "--orphan"]);
        match p.operands.as_slice() {
            [] => true,
            [target] if target.text == "-" => true,
            [_] if creates => true,
            [target] => is_only_a_revision(&target.text, dir),
            _ => false,
        }
    })
}

/// Whether `name` is a branch or a commit, and no file.
fn is_only_a_revision(name: &str, dir: Option<&Path>) -> bool {
    let Some(dir) = dir else {
        return false;
    };
    if dir.join(name).symlink_metadata().is_ok() {
        return false;
    }
    let Ok(repository) = git2::Repository::discover(dir) else {
        return false;
    };
    // A deleted file can still be named, and is then restored.
    let tracked = repository.workdir().is_some_and(|top| {
        let inside = dir
            .canonicalize()
            .ok()
            .and_then(|d| Some(d.strip_prefix(top.canonicalize().ok()?).ok()?.join(name)));
        let index = repository.index().ok();
        inside
            .zip(index)
            .is_some_and(|(path, index)| index.get_path(&path, 0).is_some())
    });
    let commit = |spec: &str| {
        repository
            .revparse_single(spec)
            .is_ok_and(|o| o.peel_to_commit().is_ok())
    };
    // `git checkout topic` creates `topic` from `origin/topic`.
    let on_a_remote = || {
        repository.remotes().is_ok_and(|remotes| {
            remotes
                .iter()
                .filter_map(|remote| remote.ok().flatten())
                .any(|remote| commit(&format!("refs/remotes/{remote}/{name}")))
        })
    };
    !tracked && (commit(name) || on_a_remote())
}

fn push(args: &[Word]) -> GitClass {
    let end = args.iter().position(|w| w.text == "--");
    let mut words = args.iter().enumerate();
    let forced = words.any(|(i, word)| {
        let text = word.text.as_str();
        let option = end.is_none_or(|end| i < end);
        // `"$REF"` may hold `+main`, or an option.
        if word.splits || (word.dynamic && text.starts_with(['$', '-', '+', ':'])) {
            return true;
        }
        if option && text.starts_with("--") {
            // Git accepts any unambiguous beginning.
            let name = text[2..].split('=').next().unwrap_or_default();
            let begins = |full: &str, least: usize| name.len() >= least && full.starts_with(name);
            return begins("force", 2)
                || begins("force-with-lease", 2)
                || begins("force-if-includes", 2)
                || begins("mirror", 1)
                || begins("delete", 2)
                || begins("prune", 3);
        }
        if option && text.starts_with('-') {
            // `-o` takes the rest of the word as its value.
            let flags = text.split('o').next().unwrap_or_default();
            return flags.contains(['f', 'd']);
        }
        text.starts_with('+') || text.starts_with(':')
    });
    if forced {
        GitClass::ForcedPush
    } else {
        GitClass::Destructive
    }
}

#[cfg(test)]
mod tests;
