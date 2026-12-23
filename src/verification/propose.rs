//! `verify init` (VER-22): a `verification.toml` from the commands the
//! project uses, with the options that make their output readable. It is
//! shown first and written only when the user accepts it.

use super::check::{Check, Kind};
use super::config::{self, Checks};
use super::diagnostics::Parser;
use crate::project::write::{self, Change};
use crate::project::ProjectError;
use std::fmt::Write as _;
use std::path::Path;

const IGNORE: &str = ".crustly/.gitignore";

/// A file to review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub text: String,
    /// Things to know before accepting it.
    pub warnings: Vec<String>,
}

impl Proposal {
    /// `Err` says why there is nothing to propose.
    pub fn new(root: &Path) -> Result<Self, String> {
        if root.join(config::FILE).exists() {
            return Err(format!("{} exists already; edit it", config::FILE));
        }
        let mut checks = Checks::default();
        let mut left_out = Vec::new();
        for (name, kind, command, cwd) in config::profile_commands(root) {
            let (env, run) = match config::split(&command) {
                Ok(parts) => parts,
                Err(why) => {
                    left_out.push((command, why));
                    continue;
                }
            };
            let mut check = Check::new(checks.free_id(&name, &cwd), kind, run);
            check.env = env;
            check.cwd = cwd;
            if let Err(why) = improve(&mut check, root) {
                left_out.push((command, why));
                continue;
            }
            let same = |c: &Check| (&c.run, &c.cwd) == (&check.run, &check.cwd);
            if !checks.all.iter().any(same) {
                checks.all.push(check);
            }
        }
        if checks.all.is_empty() && left_out.is_empty() {
            checks = Checks::load(root, None);
            for check in &mut checks.all {
                let _ = improve(check, root);
            }
        }
        if checks.all.is_empty() {
            return Err("no command was found; run /init first, or write the file".to_string());
        }
        checks.all.sort_by_key(|c| c.kind);
        let text = render(&checks.all, &left_out);
        // What is written must be what is read.
        config::parse(&text)?;
        let mut warnings = Vec::new();
        if write::is_hidden_from_git(root) {
            warnings
                .push("a .gitignore above hides .crustly/: git will not see this file".to_string());
        }
        Ok(Self { text, warnings })
    }

    /// Write it, and let git see it (VER-18). The paths written.
    pub fn commit(&self, root: &Path) -> Result<Vec<String>, ProjectError> {
        let lock = write::lock(root)?;
        let mut changes = vec![Change {
            path: config::FILE.to_string(),
            before: None,
            after: self.text.clone().into_bytes(),
        }];
        let ignore = write::read_target(root, IGNORE)?;
        let text = ignore.as_deref().map(String::from_utf8_lossy);
        if let Some(after) = write::gitignore_with(text.as_deref(), "verification.toml") {
            changes.push(Change {
                path: IGNORE.to_string(),
                before: ignore,
                after: after.into_bytes(),
            });
        }
        write::commit(root, &changes, &lock)
    }
}

/// Add the options for readable output, and what a formatter writes with.
/// `Err` when the command changes files and nothing is known to only check.
fn improve(check: &mut Check, root: &Path) -> Result<(), String> {
    let directory = check.directory(root);
    let run = &mut check.run;
    let words: Vec<String> = run.iter().map(|w| w.to_ascii_lowercase()).collect();
    let word = |i: usize| words.get(i).map_or("", String::as_str);
    let has = |w: &str| words.iter().any(|a| a == w);
    let program = match word(0) {
        "npx" | "bunx" => word(1),
        "python" | "python3" if word(1) == "-m" => word(2),
        "uv" | "poetry" if word(1) == "run" => word(2),
        first => first.rsplit('/').next().unwrap_or(first),
    };
    // Before `--`: what follows is for another program.
    let insert = |run: &mut Vec<String>, option: &str| {
        let at = run.iter().position(|a| a == "--").unwrap_or(run.len());
        run.insert(at, option.to_string());
    };
    let globs = |all: &[&str]| all.iter().map(|g| g.to_string()).collect::<Vec<_>>();
    let rust = globs(&["**/*.rs", "**/Cargo.toml", "**/Cargo.lock"]);
    let script = globs(&[
        "**/*.ts",
        "**/*.tsx",
        "**/*.js",
        "**/*.jsx",
        "**/*.mjs",
        "**/*.cjs",
        "**/package.json",
    ]);
    if has("--fix") {
        return Err("it changes files, and a check only reads".to_string());
    }
    match (program, word(1)) {
        ("cargo", "fmt") => {
            run.retain(|a| a != "--check");
            let mut check_only = run.clone();
            if run.last().is_some_and(|a| a == "--") {
                run.pop();
            }
            check.fix = Some(run.clone());
            if !check_only.iter().any(|a| a == "--") {
                check_only.push("--".to_string());
            }
            check_only.extend(["--check", "-l"].map(String::from));
            check.run = check_only;
            check.parser = Parser::FileList;
            check.files = globs(&["**/*.rs"]);
        }
        ("cargo", "clippy" | "check" | "build") => {
            if !words.iter().any(|a| a.starts_with("--message-format")) {
                insert(run, "--message-format=json");
            }
            check.parser = Parser::CargoJson;
            check.files = rust;
            check.timeout_secs = 900;
        }
        ("cargo", "test") => {
            check.parser = Parser::CargoTest;
            check.files = rust;
            check.timeout_secs = 1_800;
        }
        ("tsc", _) => {
            if !has("--pretty") {
                run.extend(["--pretty", "false"].map(String::from));
            }
            check.parser = Parser::Tsc;
            check.files = script;
        }
        ("eslint", _) => {
            if !has("-f") && !words.iter().any(|a| a.starts_with("--format")) {
                run.extend(["-f", "json"].map(String::from));
            }
            check.parser = Parser::EslintJson;
            check.files = script;
        }
        ("prettier", _) => {
            let rest = |option: &str| -> Vec<String> {
                let options = ["--check", "-c", "--write", "-w", "-l", "--list-different"];
                let mut argv = run.clone();
                argv.retain(|a| !options.contains(&a.as_str()));
                let at = argv
                    .iter()
                    .position(|a| a == "prettier")
                    .map_or(1, |i| i + 1);
                argv.insert(at, option.to_string());
                argv
            };
            let (list, write) = (rest("--list-different"), rest("--write"));
            check.run = list;
            check.fix = Some(write);
            check.parser = Parser::FileList;
        }
        ("pytest", _) => {
            for option in ["-q", "--tb=short", "-rf"] {
                if !has(option) {
                    run.push(option.to_string());
                }
            }
            check.parser = Parser::Pytest;
            check.files = globs(&["**/*.py", "**/pyproject.toml"]);
        }
        ("mvn" | "mvnw" | "gradle" | "gradlew", _) if check.kind == Kind::Test => {
            check.parser = Parser::JunitXml;
            check.timeout_secs = 900;
        }
        _ if config::writes_files(run, &directory, root) => {
            return Err("it changes files, and a check only reads".to_string());
        }
        _ => {}
    }
    if check.fix.is_some() && check.kind != Kind::Format {
        // A lint task that is a formatter.
        check.kind = Kind::Format;
    }
    check.auto = check.kind.is_automatic();
    Ok(())
}

fn render(checks: &[Check], left_out: &[(String, String)]) -> String {
    let string = |s: &str| toml::Value::String(s.to_string()).to_string();
    let list = |items: &[String]| {
        let items: Vec<String> = items.iter().map(|i| string(i)).collect();
        format!("[{}]", items.join(", "))
    };
    let mut text = String::from(
        "# The checks Crustly runs after changes. Keys: docs/guides/VERIFICATION_GUIDE.md\n\
         # of Crustly. Each user approves the commands once; changing one asks again.\n\
         version = 1\n",
    );
    for check in checks {
        let _ = write!(
            text,
            "\n[[check]]\nid = {}\nkind = {}\nrun = {}\n",
            string(&check.id),
            string(check.kind.as_str()),
            list(&check.run)
        );
        if let Some(fix) = &check.fix {
            let _ = writeln!(text, "fix = {}", list(fix));
        }
        if check.cwd != "." {
            let _ = writeln!(text, "cwd = {}", string(&check.cwd));
        }
        if !check.files.is_empty() {
            let _ = writeln!(text, "files = {}", list(&check.files));
        }
        if !check.auto {
            text.push_str("auto = false  # run with /verify, or set to true\n");
        }
        if check.parser != Parser::Raw {
            let parser = serde_json::to_value(check.parser).unwrap_or_default();
            let _ = writeln!(
                text,
                "parser = {}",
                string(parser.as_str().unwrap_or("raw"))
            );
        }
        if check.timeout_secs != 300 {
            let _ = writeln!(text, "timeout_secs = {}", check.timeout_secs);
        }
        if !check.env.is_empty() {
            let pairs: Vec<String> = check
                .env
                .iter()
                .map(|(k, v)| format!("{k} = {}", string(v)))
                .collect();
            let _ = writeln!(text, "env = {{ {} }}", pairs.join(", "));
        }
    }
    if !left_out.is_empty() {
        text.push_str("\n# Not included:\n");
        for (command, why) in left_out {
            let line = format!("{command}: {why}").replace(char::is_control, " ");
            let _ = writeln!(text, "# - {line}");
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn improved(kind: Kind, command: &str) -> Result<Check, String> {
        let (_, run) = config::split(command)?;
        let mut check = Check::new("x", kind, run);
        improve(&mut check, Path::new("/nowhere")).map(|()| check)
    }

    #[test]
    fn known_commands_get_readable_output() {
        for (kind, command, run, parser) in [
            (
                Kind::Lint,
                "cargo clippy --tests -- -D warnings",
                "cargo clippy --tests --message-format\\=json -- -D warnings",
                Parser::CargoJson,
            ),
            (
                Kind::Format,
                "cargo fmt --all",
                "cargo fmt --all -- --check -l",
                Parser::FileList,
            ),
            (
                Kind::Format,
                "cargo fmt -- --check",
                "cargo fmt -- --check -l",
                Parser::FileList,
            ),
            (
                Kind::Lint,
                "npx tsc --noEmit",
                "npx tsc --noEmit --pretty false",
                Parser::Tsc,
            ),
            (
                Kind::Format,
                "npx prettier --write .",
                "npx prettier --list-different .",
                Parser::FileList,
            ),
            (Kind::Test, "npm test", "npm test", Parser::Raw),
        ] {
            let check = improved(kind, command).unwrap();
            assert_eq!(check.run, shell_words::split(run).unwrap(), "{command}");
            assert_eq!(check.parser, parser, "{command}");
        }
        let fix = improved(Kind::Format, "cargo fmt --all --check")
            .unwrap()
            .fix;
        assert_eq!(fix.unwrap(), ["cargo", "fmt", "--all"]);
        assert!(improved(Kind::Lint, "eslint . --fix").is_err());
        assert!(improved(Kind::Lint, "cargo clippy --fix --allow-dirty").is_err());
    }

    #[test]
    fn a_proposal_is_a_valid_file_git_sees() {
        let dir = tempfile::tempdir().unwrap();
        assert!(Proposal::new(dir.path()).is_err());
        std::fs::write(dir.path().join("Cargo.toml"), "[package]\n").unwrap();
        let proposal = Proposal::new(dir.path()).unwrap();
        assert!(proposal.text.contains("cargo-json"));
        proposal.commit(dir.path()).unwrap();
        let checks = Checks::load(dir.path(), None);
        assert_eq!(checks.all[0].source, config::FILE);
        let ignore = std::fs::read_to_string(dir.path().join(IGNORE)).unwrap();
        assert!(ignore.contains("\n!verification.toml\n"));
        assert!(Proposal::new(dir.path()).is_err(), "never replaced");
    }
}
