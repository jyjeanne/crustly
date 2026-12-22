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

/// Lines under the mapping key on line `start`.
fn children(lines: &[&str], start: usize) -> std::ops::Range<usize> {
    let end = (start + 1..lines.len())
        .find(|&n| !is_blank(lines[n]) && indent(lines[n]) <= indent(lines[start]))
        .unwrap_or(lines.len());
    start + 1..end
}

fn is_blank(line: &str) -> bool {
    let line = line.trim();
    line.is_empty() || line.starts_with('#')
}

/// Line of `key:` among the direct entries of a mapping.
fn entry(lines: &[&str], range: std::ops::Range<usize>, key: &str) -> Option<usize> {
    let column = range.clone().find(|&n| !is_blank(lines[n]))?;
    let column = indent(lines[column]);
    range.into_iter().find(|&n| {
        indent(lines[n]) == column
            && lines[n][column..]
                .strip_prefix(key)
                .is_some_and(|rest| rest.starts_with(':'))
    })
}

/// A scalar without its comment and quotes.
fn scalar(value: &str) -> &str {
    unquote(value.split(" #").next().unwrap_or_default())
}

/// `defaults.run.working-directory` of the mapping in `range`: the workflow
/// or one job.
fn default_directory(lines: &[&str], range: std::ops::Range<usize>) -> Option<String> {
    const KEY: &str = "working-directory";
    let defaults = entry(lines, range, "defaults")?;
    // `defaults: { run: { working-directory: x } }`
    let inline = |n: usize| {
        let (_, value) = lines[n].split_once(KEY)?;
        let value = value.trim_start().strip_prefix(':')?;
        Some(scalar(value.split(['}', ',']).next()?).to_string())
    };
    if let Some(directory) = inline(defaults) {
        return Some(directory);
    }
    let run = entry(lines, children(lines, defaults), "run")?;
    if let Some(directory) = inline(run) {
        return Some(directory);
    }
    let line = entry(lines, children(lines, run), KEY)?;
    let (_, value) = lines[line].split_once(':')?;
    Some(scalar(value).to_string())
}

/// `(lines of the job, its default directory)`.
fn job_directories(lines: &[&str]) -> Vec<(std::ops::Range<usize>, String)> {
    let mut found = Vec::new();
    let Some(jobs) = entry(lines, 0..lines.len(), "jobs") else {
        return found;
    };
    let jobs = children(lines, jobs);
    let mut at = jobs.start;
    while at < jobs.end {
        if is_blank(lines[at]) {
            at += 1;
            continue;
        }
        let job = children(lines, at);
        at = job.end;
        if let Some(directory) = default_directory(lines, job.clone()) {
            found.push((job, directory));
        }
    }
    found
}

/// `directory` followed from `base`, both relative to the repository. `None`
/// when it is not known: absolute, computed, or outside.
fn follow(base: Option<&str>, directory: &str) -> Option<String> {
    if !safe_path(directory) || directory.starts_with(['/', '-']) {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in base
        .unwrap_or_default()
        .split('/')
        .chain(directory.split('/'))
    {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// Where the lines of one `run: |` block run, as its `cd` lines move.
struct Place {
    /// `None`: not known any more.
    directory: Option<Option<String>>,
    /// A line opened a condition, a loop or a subshell: whether a later
    /// `cd` applies to the rest is not known.
    nested: bool,
}

impl Place {
    fn new(directory: Option<String>) -> Self {
        Self {
            directory: Some(directory),
            nested: false,
        }
    }

    fn after(&mut self, line: &str) {
        let line = line.trim();
        if line.starts_with('#') {
            return;
        }
        let separators = |c: char| c.is_whitespace() || ";&|(){}".contains(c);
        let mut words = line.split(separators).filter(|w| !w.is_empty());
        self.nested |= line.starts_with(['(', '{'])
            || words
                .clone()
                .next()
                .is_some_and(|w| ["if", "for", "while", "until", "case", "function"].contains(&w));
        let moves = |w: &str| ["cd", "pushd", "popd", "chdir", "Set-Location"].contains(&w);
        if !words.any(moves) {
            return;
        }
        if line.starts_with('(') && line.ends_with(')') {
            return; // only for itself
        }
        let end = line.find(['&', '|', ';']).unwrap_or(line.len());
        let (first, rest) = line.split_at(end);
        let target = first
            .trim()
            .strip_prefix("cd ")
            .map(unquote)
            .filter(|_| !self.nested && !rest.split(separators).any(moves));
        self.directory = match (&self.directory, target) {
            (Some(base), Some(target)) => follow(base.as_deref(), target).map(Some),
            _ => None,
        };
    }
}

fn steps(text: &str) -> Vec<Step> {
    let lines: Vec<&str> = text.lines().collect();
    let env = top_level_env(&lines);
    let default = default_directory(&lines, 0..lines.len());
    let job_defaults = job_directories(&lines);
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
        let directory = key("working-directory:")
            .map(|d| scalar(d).to_string())
            .or_else(|| {
                let job = job_defaults.iter().find(|(job, _)| job.contains(&i));
                job.map(|(_, d)| d.clone()).or_else(|| default.clone())
            })
            .map(|d| expand_env(&d, &env));
        let windows = key("if:").is_some_and(|c| {
            let c = c.to_ascii_lowercase();
            c.contains("windows") && !c.contains("!=")
        });
        let mut place = Place::new(directory);
        let mut push = |line: usize, command: &str| {
            let command = expand_env(command, &env);
            let directory = place.directory.clone();
            place.after(&command);
            if let Some(directory) = directory {
                found.push(Step {
                    line,
                    command,
                    directory,
                    windows,
                });
            }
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
                    if d.is_empty() || d == "." {
                        ".".to_string()
                    } else if !safe_path(d) || d.contains("..") || !ctx.inventory.has_dir(d) {
                        continue;
                    } else {
                        d.to_string()
                    }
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
    fn places(text: &str) -> Vec<(String, Option<String>)> {
        steps(text)
            .into_iter()
            .filter(|s| classify(&s.command).is_some())
            .map(|s| (s.command, s.directory))
            .collect()
    }

    fn at(command: &str, directory: Option<&str>) -> (String, Option<String>) {
        (command.to_string(), directory.map(String::from))
    }

    #[test]
    fn default_directories_apply_from_the_workflow_and_the_job() {
        let text = r#"
defaults:
  run:
    shell: bash
    working-directory: ./app # all jobs
jobs:
  web:
    defaults:
      run:
        working-directory: frontend
    steps:
      - run: npm test
      - run: npm run lint
        working-directory: tools
  # another
  api:
    runs-on: ubuntu-latest
    steps:
      - run: cargo test
  docs:
    defaults: { run: { working-directory: "docs" } }
    steps:
    - run: npm run build
"#;
        assert_eq!(
            places(text),
            [
                at("npm test", Some("frontend")),
                at("npm run lint", Some("tools")),
                at("cargo test", Some("./app")),
                at("npm run build", Some("docs")),
            ]
        );
    }

    #[test]
    fn cd_is_followed_or_ends_what_is_known() {
        let block = |lines: &str| {
            let lines: String = lines
                .lines()
                .map(|l| format!("          {}\n", l.trim_start()))
                .collect();
            places(&format!(
                "jobs:\n  a:\n    steps:\n      - run: |\n{lines}      - run: cargo build\n"
            ))
        };
        let last = at("cargo build", None);
        assert_eq!(
            block("cargo test\ncd frontend\nnpm test\ncd ../api\nnpm run lint"),
            [
                at("cargo test", None),
                at("npm test", Some("frontend")),
                at("npm run lint", Some("api")),
                last.clone(),
            ]
        );
        assert_eq!(
            block("cd web && npm ci\nnpm test"),
            [at("npm test", Some("web")), last.clone()]
        );
        assert_eq!(
            block("(cd web && npm ci)\ncargo test")[0],
            at("cargo test", None)
        );
        for lost in [
            "cd $DIR\nnpm test",
            "cd /srv\nnpm test",
            "cd ..\nnpm test",
            "pushd web\nnpm test",
            "if [ -d web ]; then\ncd web\nfi\nnpm test",
            "mkdir x; cd x\nnpm test",
        ] {
            assert_eq!(block(lost), std::slice::from_ref(&last), "{lost}");
        }
    }
}
