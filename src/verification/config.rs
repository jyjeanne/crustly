//! Which checks a project has (§5): `.crustly/verification.toml`, or what
//! the user's configuration, the project profile or the build files say.

use super::check::{self, Check, Kind};
use super::diagnostics::Parser;
use super::output::plain;
use crate::project::profile::Profile;
use crate::project::{dangerous, text_filter};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Component, Path};
use toml::Spanned;

pub const FILE: &str = ".crustly/verification.toml";

/// The checks of a project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Checks {
    /// In the order they run.
    pub all: Vec<Check>,
    /// Commands that were found and cannot be used, with the reason.
    pub unusable: Vec<(String, String)>,
    /// The file has a mistake: nothing is checked (VER-16).
    pub error: Option<String>,
}

impl Checks {
    /// The first source that exists (§5.3). `command` is the one configured
    /// in `[verification]`, with where it was.
    pub fn load(root: &Path, command: Option<(&str, &str)>) -> Self {
        let mut checks = Self::from_first_source(root, command);
        // Stable: within a kind, the order of the file.
        checks.all.sort_by_key(|c| c.kind);
        checks
    }

    fn from_first_source(root: &Path, command: Option<(&str, &str)>) -> Self {
        let mut checks = Self::default();
        if let Some((command, source)) = command {
            checks.add(root, "command", Kind::Custom, command, ".", source);
            for check in &mut checks.all {
                check.auto = true;
            }
            return checks;
        }
        match std::fs::read_to_string(root.join(FILE)) {
            Ok(text) => {
                match parse(&text) {
                    Ok(all) => checks.all = all,
                    Err(error) => checks.error = Some(plain(&error)),
                }
                return checks;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                checks.error = Some(format!("{FILE}: {e}"));
                return checks;
            }
        }
        if checks.add_profile(root) {
            return checks;
        }
        let inferred = [
            ("Cargo.toml", Kind::Typecheck, "cargo check"),
            ("go.mod", Kind::Build, "go build ./..."),
            ("tsconfig.json", Kind::Typecheck, "npx tsc --noEmit"),
        ];
        for (file, kind, command) in inferred {
            if root.join(file).is_file() {
                checks.add(root, kind.as_str(), kind, command, ".", file);
                break;
            }
        }
        checks
    }

    /// The commands `/init` found. Whether there were any.
    fn add_profile(&mut self, root: &Path) -> bool {
        let found = profile_commands(root);
        for (name, kind, run, cwd) in &found {
            let id = self.free_id(name, cwd);
            self.add(root, &id, *kind, run, cwd, PROFILE);
        }
        !found.is_empty()
    }

    /// An id for `name` that no check has.
    pub(super) fn free_id(&self, name: &str, cwd: &str) -> String {
        let mut id = slug(name);
        if cwd != "." {
            id = format!("{}-{id}", slug(cwd));
        }
        let taken = |id: &String| self.all.iter().any(|c| c.id == *id);
        let numbered = (2..).map(|n| format!("{id}-{n}"));
        let mut ids = std::iter::once(id.clone()).chain(numbered);
        ids.find(|id| !taken(id)).unwrap_or(id)
    }

    /// Add a command written as text (VER-21).
    fn add(&mut self, root: &Path, id: &str, kind: Kind, command: &str, cwd: &str, source: &str) {
        let checked = split(command).and_then(|(env, run)| {
            let mut check = Check::new(id, kind, run);
            if !inside(cwd) {
                return Err(format!("its directory `{cwd}` is outside the project"));
            }
            if writes_files(&check.run, &root.join(cwd), root) {
                return Err("it changes files, and a check only reads".to_string());
            }
            check.env = env;
            check.cwd = cwd.to_string();
            check.auto = kind.is_automatic();
            check.source = source.to_string();
            Ok(check)
        });
        match checked {
            Ok(check) => self.all.push(check),
            // Shown in a terminal, and nobody trusted it.
            Err(why) => self
                .unusable
                .push((one_line(&format!("{id} (`{command}`)")), one_line(&why))),
        }
    }
}

const PROFILE: &str = ".crustly/project.json";

/// Name, kind, command and directory of the checks in the project profile.
pub(super) fn profile_commands(root: &Path) -> Vec<(String, Kind, String, String)> {
    let Ok(text) = std::fs::read_to_string(root.join(PROFILE)) else {
        return Vec::new();
    };
    let profile = match Profile::parse(&text) {
        Ok(profile) => profile,
        Err(e) => {
            tracing::warn!("{e}");
            return Vec::new();
        }
    };
    let commands = profile.findings.iter().filter(|f| f.category == "command");
    commands
        .filter_map(|finding| {
            let kind = match finding.name().split('.').next().unwrap_or_default() {
                "build" => Kind::Build,
                "test" => Kind::Test,
                "lint" => Kind::Lint,
                "format" => Kind::Format,
                _ => return None,
            };
            let cwd = finding.text("cwd").unwrap_or(".").to_string();
            let run = finding.text("run")?.to_string();
            Some((finding.name().to_string(), kind, run, cwd))
        })
        .collect()
}

/// `text` of the repository, to show.
pub(super) fn one_line(text: &str) -> String {
    plain(text).replace('\n', "⏎")
}

/// `text` with only the characters an id may have.
pub fn slug(text: &str) -> String {
    let text: String = text
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    text.trim_matches('-').to_string()
}

type Env = BTreeMap<String, String>;

/// The variables, program and arguments of a command written for a shell,
/// when it does without one.
pub fn split(command: &str) -> Result<(Env, Vec<String>), String> {
    if command.contains("${{") {
        return Err("it has a workflow expression".to_string());
    }
    // `$` and globs mean something else without a shell.
    if text_filter::has_shell_operator(command) || command.contains(['$', '*']) {
        return Err(format!(
            "it needs a shell; write it in {FILE} as run = [\"sh\", \"-c\", \"...\"]"
        ));
    }
    if dangerous::is_dangerous(command) {
        return Err("it looks like it publishes, deploys or deletes something".to_string());
    }
    let words = shell_words::split(command).map_err(|e| e.to_string())?;
    let mut env = Env::new();
    let mut words = words.into_iter().peekable();
    while let Some((name, value)) = words.peek().and_then(|w| w.split_once('=')) {
        let is_name = !name.is_empty()
            && !name.starts_with(|c: char| c.is_ascii_digit())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !is_name {
            break;
        }
        env.insert(name.to_string(), value.to_string());
        words.next();
    }
    let run: Vec<String> = words.collect();
    if run.is_empty() {
        return Err("it is empty".to_string());
    }
    Ok((env, run))
}

/// Whether a command found by itself is one that rewrites files: formatters
/// do unless told to only check. `dir` is where it runs.
pub(super) fn writes_files(run: &[String], dir: &Path, root: &Path) -> bool {
    rewrites(run, dir, root, 0)
}

const FORMATTERS: &[&str] = &[
    "fmt",
    "format",
    "prettier",
    "black",
    "gofmt",
    "rustfmt",
    "spotlessApply",
];

fn rewrites(run: &[String], dir: &Path, root: &Path, depth: usize) -> bool {
    let has = |words: &[&str]| run.iter().any(|a| words.contains(&a.as_str()));
    if has(&["--fix", "--write"]) {
        return true;
    }
    let only_checks = has(&[
        "--check",
        "-c",
        "-l",
        "--list-different",
        "--diff",
        "-d",
        "--dry-run",
    ]);
    if run.first().is_some_and(|p| check::runs_node_scripts(p)) {
        return script_rewrites(run, dir, root, depth, only_checks);
    }
    let name = |a: &String| FORMATTERS.contains(&a.rsplit('/').next().unwrap_or(a));
    run.iter().take(4).any(name) && !only_checks
}

/// Whether the script that `npm run ...` names changes files. The name alone
/// decides when its text is not found.
fn script_rewrites(
    run: &[String],
    dir: &Path,
    root: &Path,
    depth: usize,
    only_checks: bool,
) -> bool {
    // Scripts that run each other in a circle: nothing is known.
    if depth > 5 {
        return true;
    }
    let scripts: Vec<_> = check::packages(run, dir, root)
        .into_iter()
        .filter_map(|file| Some((file.parent()?.to_path_buf(), check::scripts(&file)?)))
        .collect();
    let mut found = false;
    for (at, name) in run.iter().enumerate().skip(1) {
        for (directory, scripts) in &scripts {
            if !scripts.contains_key(name) {
                continue;
            }
            found = true;
            for hook in ["pre", "", "post"] {
                let Some(text) = scripts.get(&format!("{hook}{name}")) else {
                    continue;
                };
                let separate = ["&&", "||", ";", "|", "&"]
                    .iter()
                    .fold(text.clone(), |text, mark| text.replace(mark, "\n"));
                let mut commands: Vec<Vec<String>> = separate
                    .lines()
                    .map(|line| {
                        shell_words::split(line)
                            .unwrap_or_else(|_| line.split_whitespace().map(Into::into).collect())
                    })
                    .collect();
                // Further arguments go to the last command of the script.
                if let (true, Some(last)) = (hook.is_empty(), commands.last_mut()) {
                    let more = run[at + 1..].iter().filter(|a| *a != "--");
                    last.extend(more.cloned());
                }
                let writes = |c: &Vec<String>| rewrites(c, directory, root, depth + 1);
                if commands.iter().any(writes) {
                    return true;
                }
            }
        }
    }
    let formats = |name: &String| {
        let mut parts = name.split([':', '-', '_']);
        !name.starts_with('-')
            && parts.clone().any(|p| FORMATTERS.contains(&p) || p == "fix")
            && !parts.any(|p| matches!(p, "check" | "verify" | "ci"))
    };
    !found && !only_checks && run.iter().skip(1).any(formats)
}

/// Whether a relative directory stays in the project.
fn inside(cwd: &str) -> bool {
    Path::new(cwd)
        .components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: Spanned<u32>,
    #[serde(default)]
    check: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: Spanned<String>,
    kind: Kind,
    run: Spanned<Vec<String>>,
    fix: Option<Spanned<Vec<String>>>,
    cwd: Option<Spanned<String>>,
    #[serde(default)]
    files: Vec<Spanned<String>>,
    auto: Option<bool>,
    #[serde(default = "yes")]
    required: bool,
    #[serde(default)]
    writes: Vec<Spanned<String>>,
    #[serde(default)]
    parser: Parser,
    timeout_secs: Option<Spanned<u64>>,
    #[serde(default)]
    env: Env,
}

fn yes() -> bool {
    true
}

/// Read `verification.toml`. An error names the file and the line.
pub fn parse(text: &str) -> Result<Vec<Check>, String> {
    let at = |offset: usize, why: String| {
        let line = text[..offset.min(text.len())].matches('\n').count() + 1;
        format!("{FILE}:{line}: {why}")
    };
    let file: File = toml::from_str(text)
        .map_err(|e| at(e.span().map_or(0, |s| s.start), e.message().to_string()))?;
    if *file.version.get_ref() != 1 {
        let why = "this Crustly reads version 1".to_string();
        return Err(at(file.version.span().start, why));
    }
    let mut checks: Vec<Check> = Vec::new();
    for entry in file.check {
        let id = entry.id.get_ref();
        let bad_id = |why: String| Err(at(entry.id.span().start, why));
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return bad_id(format!("id `{id}`: use letters, digits and `-`"));
        }
        if checks.iter().any(|c| c.id == *id) {
            return bad_id(format!("id `{id}` is used twice"));
        }
        for command in std::iter::once(&entry.run).chain(&entry.fix) {
            if command
                .get_ref()
                .first()
                .is_none_or(|p| p.trim().is_empty())
            {
                return Err(at(command.span().start, "the command is empty".into()));
            }
        }
        if let (Some(fix), true) = (&entry.fix, entry.kind != Kind::Format) {
            let why = "`fix` is for checks of kind \"format\"".to_string();
            return Err(at(fix.span().start, why));
        }
        if let Some(cwd) = entry.cwd.as_ref().filter(|c| !inside(c.get_ref())) {
            let why = format!("cwd `{}` is outside the project", cwd.get_ref());
            return Err(at(cwd.span().start, why));
        }
        let timeout = entry.timeout_secs.as_ref();
        if let Some(t) = timeout.filter(|t| !(1..=3600).contains(t.get_ref())) {
            let why = "timeout_secs is from 1 to 3600".to_string();
            return Err(at(t.span().start, why));
        }
        for pattern in entry.files.iter().chain(&entry.writes) {
            if let Err(e) = glob::Pattern::new(pattern.get_ref()) {
                let why = format!("glob `{}`: {e}", pattern.get_ref());
                return Err(at(pattern.span().start, why));
            }
        }
        let texts = |items: Vec<Spanned<String>>| -> Vec<String> {
            items.into_iter().map(Spanned::into_inner).collect()
        };
        checks.push(Check {
            kind: entry.kind,
            auto: entry.auto.unwrap_or(entry.kind.is_automatic()),
            cwd: match entry.cwd.map(Spanned::into_inner) {
                Some(cwd) if !cwd.is_empty() => cwd,
                _ => ".".to_string(),
            },
            timeout_secs: timeout.map_or(300, |t| *t.get_ref()),
            id: entry.id.into_inner(),
            run: entry.run.into_inner(),
            fix: entry.fix.map(Spanned::into_inner),
            files: texts(entry.files),
            required: entry.required,
            writes: texts(entry.writes),
            parser: entry.parser,
            env: entry.env,
            source: FILE.to_string(),
        });
    }
    Ok(checks)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = r#"version = 1

[[check]]
id = "tests"
kind = "test"
run = ["cargo", "test"]

[[check]]
id = "format"
kind = "format"
run = ["cargo", "fmt", "--all", "--", "--check", "-l"]
fix = ["cargo", "fmt", "--all"]
files = ["**/*.rs"]
parser = "file-list"
"#;

    /// AT-5.
    #[test]
    fn a_file_is_read_or_refused_with_its_line() {
        let checks = parse(VALID).unwrap();
        assert_eq!(checks.len(), 2);
        assert!(!checks[0].auto && checks[0].required);
        assert!(checks[1].auto && checks[1].fix.is_some());
        assert_eq!(checks[1].parser, Parser::FileList);

        let line = VALID.matches('\n').count() + 1;
        let check = |rest: &str| format!("{VALID}[[check]]\nid = \"x\"\nkind = \"lint\"\n{rest}");
        for (text, line, why) in [
            (check("run = [\"x\"]\nshell = true\n"), line + 4, "shell"),
            (format!("{VALID}trust = true\n"), line, "trust"),
            (
                format!("{VALID}[[check]]\nid = \"tests\"\nkind = \"lint\"\nrun = [\"x\"]\n"),
                line + 1,
                "twice",
            ),
            (check("run = [\"x\"]\ncwd = \"..\"\n"), line + 4, "outside"),
            (
                check("run = [\"x\"]\ncwd = \"/tmp\"\n"),
                line + 4,
                "outside",
            ),
            (check("run = []\n"), line + 3, "empty"),
            (check("run = [\"x\"]\nfix = [\"y\"]\n"), line + 4, "format"),
            (
                check("run = [\"x\"]\nparser = \"nope\"\n"),
                line + 4,
                "nope",
            ),
            (check("run = [\"x\"]\ntimeout_secs = 0\n"), line + 4, "3600"),
            (VALID.replace("\"test\"", "\"tset\""), 5, "tset"),
            (VALID.replace("version = 1", "version = 2"), 1, "version"),
        ] {
            let error = parse(&text).unwrap_err();
            assert!(error.starts_with(&format!("{FILE}:{line}: ")), "{error}");
            assert!(error.contains(why), "{error}");
        }
    }

    #[test]
    fn the_first_source_is_used_alone() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let ids = |c: &Checks| c.all.iter().map(|c| c.id.clone()).collect::<Vec<_>>();
        assert_eq!(Checks::load(root, None), Checks::default());

        std::fs::write(root.join("Cargo.toml"), "").unwrap();
        let inferred = Checks::load(root, None);
        assert_eq!(inferred.all[0].command(), "cargo check");

        std::fs::create_dir(root.join(".crustly")).unwrap();
        std::fs::write(root.join(FILE), VALID).unwrap();
        assert_eq!(ids(&Checks::load(root, None)), ["format", "tests"]);

        let configured = Checks::load(root, Some(("CI=1 make check", "your configuration")));
        assert_eq!(ids(&configured), ["command"]);
        assert_eq!(configured.all[0].run, ["make", "check"]);
        assert_eq!(configured.all[0].env["CI"], "1");
        assert!(configured.all[0].auto && configured.all[0].required);

        std::fs::write(root.join(FILE), "version = 1\nx = 2\n").unwrap();
        let broken = Checks::load(root, None);
        assert!(broken.all.is_empty());
        assert!(broken.error.unwrap().contains(":2: "));
    }

    #[test]
    fn a_text_command_that_needs_a_shell_is_not_used() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for bad in [
            "cargo test && x",
            "echo $HOME",
            "ls *.rs",
            "cargo test ${{ matrix.x }}",
            "cargo publish",
            "cargo fmt --all",
            "eslint --fix .",
            "npm run format",
            "yarn lint:fix",
            "",
        ] {
            let mut checks = Checks::default();
            checks.add(root, "x", Kind::Lint, bad, ".", "test");
            assert!(checks.all.is_empty(), "{bad}");
            assert_eq!(checks.unusable.len(), 1);
        }
        let mut checks = Checks::default();
        for ok in [
            "cargo fmt --all -- --check",
            "npm run format:check",
            "go vet ./...",
        ] {
            checks.add(root, "x", Kind::Lint, ok, ".", "test");
        }
        assert_eq!(checks.all.len(), 3);
    }

    #[test]
    fn an_unusable_command_has_no_terminal_sequence() {
        let mut checks = Checks::default();
        let command = "x\u{1b}[2K\r\n | y";
        checks.add(Path::new("."), "lint", Kind::Lint, command, ".", "test");
        checks.add(Path::new("."), "b", Kind::Lint, "x", "../\u{1b}[2J", "test");
        for (command, why) in &checks.unusable {
            assert!(!command.contains(char::is_control), "{command:?}");
            assert!(!why.contains(char::is_control), "{why:?}");
        }
        assert_eq!(checks.unusable.len(), 2);
    }

    #[test]
    fn a_script_is_judged_by_its_text() {
        let dir = tempfile::tempdir().unwrap();
        let web = dir.path().join("web");
        std::fs::create_dir(&web).unwrap();
        let scripts = r#"{"scripts":{
            "format": "prettier --check .", "style": "tsc && prettier --write .",
            "all": "npm run style", "lint": "eslint .", "prelint": "gofmt -w .",
            "ring": "npm run ring", "test": "jest"}}"#;
        std::fs::write(web.join("package.json"), scripts).unwrap();
        let writes = |command: &str, dir: &Path, root: &Path| {
            let run: Vec<String> = command.split(' ').map(String::from).collect();
            writes_files(&run, dir, root)
        };
        for (command, expected) in [
            ("npm run format", false),
            ("npm run format -- --write", true),
            ("yarn style", true),
            ("npm run all", true),
            ("npm run lint", true),
            ("npm run ring", true),
            ("npm test", false),
        ] {
            assert_eq!(writes(command, &web, dir.path()), expected, "{command}");
        }
        assert!(writes("npm --prefix web run style", dir.path(), dir.path()));
    }

    #[test]
    fn the_profile_gives_checks() {
        use crate::project::profile::{Finding, SourceRef, Stated};
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join(".crustly")).unwrap();
        let finding = |key: &str, run: &str, cwd: &str| {
            let value = serde_json::json!({ "run": run, "cwd": cwd });
            let source = vec![SourceRef::file("Makefile")];
            Finding::stated("command", cwd, key, value, Stated::Declared, source)
        };
        let profile = Profile {
            findings: vec![
                finding("command.test", "make test", "."),
                finding("command.lint", "npm run lint", "web"),
                finding("command.format", "cargo fmt", "."),
                finding("command.run", "make run", "."),
            ],
            ..Default::default()
        };
        let text = serde_json::to_string(&profile).unwrap();
        std::fs::write(dir.path().join(".crustly/project.json"), text).unwrap();
        let checks = Checks::load(dir.path(), None);
        let found: Vec<_> = checks
            .all
            .iter()
            .map(|c| (c.id.as_str(), c.cwd.as_str(), c.auto))
            .collect();
        assert_eq!(found, [("web-lint", "web", true), ("test", ".", false)]);
        assert_eq!(checks.unusable.len(), 1);
    }
}
