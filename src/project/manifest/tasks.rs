//! Task files (Makefile, justfile, Taskfile) and what a command does.

use super::super::discovery::{Context, Facts};
use super::super::inventory::join;
use super::super::profile::{SourceRef, Stated};
use super::Ecosystem;
use regex::Regex;
use std::sync::LazyLock;

/// What `/init` looks for, in the order it is shown.
pub const ACTIONS: &[&str] = &["build", "test", "lint", "format", "run"];

/// Where a command candidate was stated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    Workflow,
    Script,
    TaskFile,
    Alias,
    Readme,
    Usual,
}

/// One spelling for the ways to call the same package script, to compare
/// commands. Not for `bun`, where `bun test` is not the script `test`.
pub fn script_call(command: &str) -> String {
    let mut words: Vec<&str> = command.split_whitespace().collect();
    let tool = words.first().copied().unwrap_or_default();
    if !["npm", "pnpm", "yarn"].contains(&tool) {
        return command.to_string();
    }
    if matches!(words.get(1), Some(&"run" | &"run-script")) {
        // Only these are also npm commands of their own; the other two run
        // any script that way, unless they have a command of that name.
        let short = match words.get(2) {
            Some(&("test" | "start" | "stop" | "restart")) => true,
            Some(name) => tool != "npm" && action_of(name).is_some(),
            None => false,
        };
        if short {
            words.remove(1);
        } else {
            words[1] = "run";
        }
    } else if tool != "yarn" && matches!(words.get(1), Some(&"t" | &"tst")) {
        words[1] = "test";
    }
    words.join(" ")
}

/// The action a script or target name stands for.
pub fn action_of(name: &str) -> Option<&'static str> {
    Some(match name {
        "build" => "build",
        "test" | "tests" => "test",
        "lint" => "lint",
        "format" | "fmt" => "format",
        "start" | "run" | "dev" => "run",
        _ => return None,
    })
}

static MAKE_TARGET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([A-Za-z][\w-]*)\s*:(?:[^=]|$)").expect("valid pattern"));
static JUST_RECIPE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^@?([A-Za-z][\w-]*)[^:=]*:(?:[^=]|$)").expect("valid pattern"));
static TASK_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^  ([A-Za-z][\w-]*):").expect("valid pattern"));

pub fn read(ctx: &Context, dir: &str, facts: &mut Facts) {
    for (names, tool, pattern) in [
        (
            &["Makefile", "makefile", "GNUmakefile"][..],
            "make",
            &*MAKE_TARGET,
        ),
        (&["justfile", "Justfile"][..], "just", &*JUST_RECIPE),
        (&["Taskfile.yml", "Taskfile.yaml"][..], "task", &*TASK_NAME),
    ] {
        let Some((path, text)) = names
            .iter()
            .map(|n| join(dir, n))
            .find_map(|p| ctx.read(&p).map(|t| (p, t)))
        else {
            continue;
        };
        for (i, line) in text.lines().enumerate() {
            let Some(target) = pattern.captures(line).map(|c| c[1].to_string()) else {
                continue;
            };
            if let Some(action) = action_of(&target) {
                facts.command(
                    dir,
                    action,
                    &format!("{tool} {target}"),
                    Stated::Declared,
                    SourceRef::line(&path, i + 1),
                    Origin::TaskFile,
                    None,
                );
            }
        }
    }
}

/// What a command line does, and the ecosystem of its tool (`None` for a
/// task runner such as `make`).
pub fn classify(command: &str) -> Option<(&'static str, Option<Ecosystem>)> {
    let words: Vec<&str> = command
        .split_whitespace()
        .skip_while(|w| {
            w.split_once('=').is_some_and(|(k, _)| {
                !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            })
        })
        .collect();
    classify_words(&words)
}

fn classify_words(words: &[&str]) -> Option<(&'static str, Option<Ecosystem>)> {
    use Ecosystem::*;
    let (tool, rest) = words.split_first()?;
    let plain: Vec<&str> = rest
        .iter()
        .copied()
        .take_while(|w| *w != "--")
        .filter(|w| !w.starts_with(['-', '+']))
        .collect();
    let first = plain.first().copied();
    let tool = tool.strip_prefix("./").unwrap_or(tool);
    match tool {
        "cargo" => Some((
            match first? {
                "build" => "build",
                "test" | "nextest" => "test",
                "clippy" => "lint",
                "fmt" => "format",
                "run" => "run",
                _ => return None,
            },
            Some(Cargo),
        )),
        "npm" | "pnpm" | "yarn" | "bun" => {
            let name = match first? {
                "run" => plain.get(1).copied()?,
                name => name,
            };
            Some((action_of(name)?, Some(Npm)))
        }
        "npx" => match first? {
            "eslint" => Some(("lint", Some(Npm))),
            "prettier" => Some(("format", Some(Npm))),
            "jest" | "vitest" => Some(("test", Some(Npm))),
            _ => None,
        },
        "gradlew" | "gradle" | "gradlew.bat" => Some((
            match first? {
                "build" | "assemble" => "build",
                "test" | "check" => "test",
                "spotlessApply" => "format",
                "run" | "bootRun" => "run",
                _ => return None,
            },
            Some(Gradle),
        )),
        "mvnw" | "mvn" => {
            let goal = plain.iter().rev().find_map(|g| match *g {
                "package" | "install" | "compile" => Some("build"),
                "verify" | "test" => Some("test"),
                _ => None,
            })?;
            Some((goal, Some(Maven)))
        }
        "go" => Some((
            match first? {
                "build" => "build",
                "test" => "test",
                "vet" => "lint",
                "run" => "run",
                _ => return None,
            },
            Some(Go),
        )),
        "golangci-lint" => Some(("lint", Some(Go))),
        "gofmt" | "gofumpt" => Some(("format", Some(Go))),
        "pytest" | "tox" | "nox" => Some(("test", Some(Python))),
        "ruff" => Some((
            if first? == "format" { "format" } else { "lint" },
            Some(Python),
        )),
        "black" => Some(("format", Some(Python))),
        "flake8" | "pylint" => Some(("lint", Some(Python))),
        "uv" | "poetry" | "pdm" | "hatch" if rest.first() == Some(&"run") => {
            classify_words(&rest[1..]).filter(|(_, eco)| *eco == Some(Python))
        }
        "python" | "python3" if rest.first() == Some(&"-m") => match *rest.get(1)? {
            "build" => Some(("build", Some(Python))),
            module => classify_words(&[module]).filter(|(_, eco)| *eco == Some(Python)),
        },
        "make" | "just" | "task" => Some((action_of(first?)?, None)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_calls_have_one_spelling() {
        for (a, b) in [
            ("npm run test", "npm test"),
            ("npm t", "npm test"),
            ("npm run-script build", "npm run build"),
            ("pnpm run test", "pnpm test"),
            ("pnpm run lint --fix", "pnpm lint --fix"),
            ("yarn run build", "yarn build"),
        ] {
            assert_eq!(script_call(a), script_call(b), "{a} / {b}");
        }
        for (a, b) in [
            ("bun run test", "bun test"),
            ("npm test", "pnpm test"),
            ("npm run build", "npm build"),
            ("pnpm test --ci", "pnpm test"),
        ] {
            assert_ne!(script_call(a), script_call(b), "{a} / {b}");
        }
    }

    #[test]
    fn commands_are_classified_by_what_they_do() {
        for (command, action) in [
            ("cargo test --features x", Some("test")),
            ("cargo +nightly fmt --all -- --check", Some("format")),
            ("RUSTFLAGS=-Dwarnings cargo clippy", Some("lint")),
            ("npm ci", None),
            ("npm run build", Some("build")),
            ("yarn test", Some("test")),
            ("./gradlew build", Some("build")),
            ("mvn -B clean verify", Some("test")),
            ("python -m pytest -q", Some("test")),
            ("uv run ruff check .", Some("lint")),
            ("make test", Some("test")),
            ("cargo publish", None),
            ("echo cargo test", None),
        ] {
            assert_eq!(classify(command).map(|c| c.0), action, "{command}");
        }
    }
}
