//! `run:` steps of GitHub workflows, and command lines of a README.
//!
//! A line scanner, not a YAML parser: it only needs the `run:` steps, their
//! `if:` and `working-directory:`, literal `env:` values, and line numbers.

use super::discovery::{Context, Facts};
use super::inventory::{join, parent_dir};
use super::manifest::tasks::{classify, Origin};
use super::manifest::Ecosystem;
use super::profile::{SourceRef, Stated};
use super::text_filter::{command_line, has_shell_operator, safe_path};
use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq)]
struct Step {
    line: usize,
    command: String,
    directory: Option<String>,
    windows: bool,
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// Column of the key on a line, past any `- ` marker.
fn key_column(line: &str) -> usize {
    let mut column = indent(line);
    while line[column..].starts_with("- ") {
        column += 2;
        column += indent(&line[column..]);
    }
    column
}

fn unquote(text: &str) -> &str {
    let text = text.trim();
    for quote in ['"', '\''] {
        if let Some(inner) = text.strip_prefix(quote).and_then(|t| t.strip_suffix(quote)) {
            return inner;
        }
    }
    text
}

/// Literal values of the workflow's top-level `env:`.
fn top_level_env(lines: &[&str]) -> BTreeMap<String, String> {
    let mut env = BTreeMap::new();
    let mut inside = false;
    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if indent(line) == 0 {
            inside = trimmed == "env:";
        } else if inside {
            if let Some((key, value)) = trimmed.split_once(':') {
                let value = unquote(value.split(" #").next().unwrap_or_default());
                if !value.is_empty() && !value.contains("${{") {
                    env.insert(key.trim().to_string(), value.to_string());
                }
            }
        }
    }
    env
}

/// `${{ env.X }}` replaced by its literal value. Everything else, matrix
/// expressions included, is kept as text.
fn expand_env(command: &str, env: &BTreeMap<String, String>) -> String {
    let mut out = String::new();
    let mut rest = command;
    while let Some(start) = rest.find("${{") {
        let Some(len) = rest[start..].find("}}") else {
            break;
        };
        let expression = rest[start + 3..start + len].trim();
        out.push_str(&rest[..start]);
        match expression.strip_prefix("env.").and_then(|k| env.get(k)) {
            Some(value) => out.push_str(value),
            None => out.push_str(&rest[start..start + len + 2]),
        }
        rest = &rest[start + len + 2..];
    }
    out.push_str(rest);
    out
}

fn steps(text: &str) -> Vec<Step> {
    let lines: Vec<&str> = text.lines().collect();
    let env = top_level_env(&lines);
    let mut found = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let column = key_column(line);
        let Some(value) = line[column..].strip_prefix("run:").map(str::trim) else {
            i += 1;
            continue;
        };
        // The other keys of this step: up to the `- ` that starts it, and
        // down to the first line that is less indented.
        let same_step = |l: &str| l.trim().is_empty() || indent(l) >= column;
        let mut first = i;
        while first > 0 && !lines[first].trim_start().starts_with("- ") {
            if !same_step(lines[first - 1]) && !lines[first - 1].trim_start().starts_with("- ") {
                break;
            }
            first -= 1;
        }
        let last = (i + 1..lines.len())
            .find(|&n| !same_step(lines[n]))
            .unwrap_or(lines.len());
        let key = |name: &str| {
            lines[first..last]
                .iter()
                .filter(|l| key_column(l) == column)
                .find_map(|l| l[column..].strip_prefix(name))
                .map(unquote)
        };
        let directory = key("working-directory:").map(String::from);
        let windows = key("if:").is_some_and(|c| {
            let c = c.to_ascii_lowercase();
            c.contains("windows") && !c.contains("!=")
        });
        let mut push = |line: usize, command: &str| {
            found.push(Step {
                line,
                command: expand_env(command, &env),
                directory: directory.clone(),
                windows,
            });
        };
        if value.starts_with(['|', '>']) {
            let folded = value.starts_with('>');
            let end = (i + 1..lines.len())
                .find(|&n| !lines[n].trim().is_empty() && indent(lines[n]) <= column)
                .unwrap_or(lines.len());
            let mut pending: Option<(usize, String)> = None;
            for (n, line) in lines.iter().enumerate().take(end).skip(i + 1) {
                let line = line.trim();
                let (continues, part) = match line.strip_suffix('\\') {
                    Some(part) => (true, part.trim_end()),
                    None => (folded, line),
                };
                let (_, text) = pending.get_or_insert((n + 1, String::new()));
                if !text.is_empty() && !part.is_empty() {
                    text.push(' ');
                }
                text.push_str(part);
                if !continues {
                    if let Some((line, text)) = pending.take() {
                        push(line, &text);
                    }
                }
            }
            if let Some((line, text)) = pending {
                push(line, &text);
            }
            i = end;
        } else {
            push(i + 1, unquote(value));
            i += 1;
        }
    }
    found
}

/// The sub-project that owns directory `cwd`: the deepest one containing it.
fn owner<'a>(projects: &'a [String], cwd: &str) -> &'a str {
    projects
        .iter()
        .filter(|p| *p == "." || cwd == p.as_str() || cwd.starts_with(&format!("{p}/")))
        .max_by_key(|p| if *p == "." { 0 } else { p.len() })
        .map_or(".", String::as_str)
}

/// CI steps, each a `declared` command of the project it runs in.
pub fn read_workflows(ctx: &Context, projects: &[String], facts: &mut Facts) {
    let files: Vec<String> = ctx
        .inventory
        .under(".github/workflows")
        .map(|f| f.path.clone())
        .filter(|p| p.ends_with(".yml") || p.ends_with(".yaml"))
        .collect();
    for path in files {
        let Some(text) = ctx.read(&path) else {
            continue;
        };
        // A command of the main workflow is preferred over the same action
        // in a release or nightly one.
        let secondary = ["release", "publish", "deploy", "nightly"]
            .iter()
            .any(|w| path.to_ascii_lowercase().contains(w));
        for step in steps(&text) {
            let Some(command) = command_line(&step.command) else {
                continue;
            };
            let unexpanded = command.contains("${{");
            if has_shell_operator(&command) {
                continue;
            }
            let Some((action, ecosystem)) = classify(&command) else {
                continue;
            };
            let cwd = match &step.directory {
                None => ".".to_string(),
                Some(d) => {
                    let d = d.trim_start_matches("./").trim_end_matches('/');
                    if !safe_path(d) || d.contains("..") || !ctx.inventory.has_dir(d) {
                        continue;
                    }
                    d.to_string()
                }
            };
            let source = SourceRef::line(&path, step.line);
            let subject = owner(projects, &cwd);
            if action == "format" && ecosystem == Some(Ecosystem::Cargo) {
                super::convention::add(facts, subject, "formatter", "rustfmt", source.clone());
            }
            if action == "lint" && ecosystem == Some(Ecosystem::Cargo) {
                super::convention::add(facts, subject, "linter", "clippy", source.clone());
            }
            facts.commands.push(super::discovery::Candidate {
                subject: subject.to_string(),
                action,
                run: command,
                cwd,
                level: Stated::Declared,
                source,
                origin: Origin::Workflow,
                ecosystem,
                penalty: 4 * u8::from(unexpanded)
                    + 2 * u8::from(step.windows)
                    + u8::from(secondary),
            });
        }
    }
}

/// Whether a workflow says how releases are made.
pub fn has_release_workflow(ctx: &Context) -> bool {
    ctx.inventory.under(".github/workflows").any(|f| {
        ["release", "publish", "deploy"]
            .iter()
            .any(|w| f.name().to_ascii_lowercase().contains(w))
    })
}

/// Commands in the code blocks of README and CONTRIBUTING: those that start
/// with a tool of a detected ecosystem and have no shell operator. No other
/// README text is ever kept (§12.2).
pub fn read_readme(ctx: &Context, dir: &str, ecosystems: &[Ecosystem], facts: &mut Facts) {
    use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};
    for name in ["README.md", "CONTRIBUTING.md"] {
        let path = join(dir, name);
        debug_assert_eq!(parent_dir(&path), dir);
        let Some(text) = ctx.read(&path) else {
            continue;
        };
        let mut shell_block = false;
        for (event, range) in Parser::new(&text).into_offset_iter() {
            match event {
                Event::Start(Tag::CodeBlock(kind)) => {
                    shell_block = match &kind {
                        CodeBlockKind::Fenced(lang) => {
                            matches!(&**lang, "" | "sh" | "bash" | "shell" | "console" | "zsh")
                        }
                        CodeBlockKind::Indented => true,
                    };
                }
                Event::End(TagEnd::CodeBlock) => shell_block = false,
                Event::Text(block) if shell_block => {
                    let first = text[..range.start].matches('\n').count() + 1;
                    for (i, line) in block.lines().enumerate() {
                        let line = line.trim();
                        let line = line.strip_prefix("$ ").unwrap_or(line);
                        let Some(command) = command_line(line) else {
                            continue;
                        };
                        if has_shell_operator(&command) || command.contains('$') {
                            continue;
                        }
                        let Some((action, Some(ecosystem))) = classify(&command) else {
                            continue;
                        };
                        if ecosystems.contains(&ecosystem) {
                            facts.command(
                                dir,
                                action,
                                &command,
                                Stated::Documented,
                                SourceRef::line(&path, first + i),
                                Origin::Readme,
                                Some(ecosystem),
                            );
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_have_their_line_directory_and_condition() {
        let text = r#"
env:
  FEATURES: a,b   # why
  DYNAMIC: ${{ github.ref }}
jobs:
  test:
    steps:
      - name: Windows
        if: runner.os == 'Windows'
        run: cargo test
      - run: cargo test --features ${{ env.FEATURES }} ${{ matrix.x }}
        if: runner.os != 'Windows'
      - name: Front
        working-directory: frontend
        run: |
          npm ci
          npm test -- \
            --coverage

      - run: >-
          cargo clippy
          --all
"#;
        let steps = steps(text);
        let got: Vec<_> = steps
            .iter()
            .map(|s| {
                (
                    s.line,
                    s.command.as_str(),
                    s.directory.as_deref(),
                    s.windows,
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                (10, "cargo test", None, true),
                (11, "cargo test --features a,b ${{ matrix.x }}", None, false),
                (16, "npm ci", Some("frontend"), false),
                (17, "npm test -- --coverage", Some("frontend"), false),
                (19, "", Some("frontend"), false),
                (21, "cargo clippy --all", None, false),
            ]
        );
    }
}
