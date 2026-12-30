//! Project memory kept in files: notes the project gives the agent, and a
//! log of the agent's own past work.
//!
//! - [`load_project_notes`] reads the project's notes files (`AGENTS.md`,
//!   `CLAUDE.md`, `.crustly/memory.md` where the `save_memory` tool writes...)
//!   when a request starts, within a token budget, for the system prompt.
//!   They change between requests, so they are read just in time, never
//!   cached.
//! - [`append_progress`] adds an entry to `.crustly/progress.md` after a
//!   request that changed files or ran several tool rounds. The notes point
//!   the model at the log; it reads the log on demand instead of carrying it
//!   in every prompt.
//! - [`summarize_tool_calls`] condenses a request's tool calls into one line,
//!   for that log and for the message history.

use super::context::token_count;
use super::middleware::ToolCallRecord;
use crate::memory::secret_scan::redact_line;
use serde_json::Value;
use std::path::Path;

/// Notes files, in the order they are read. A file that does not fit the
/// remaining budget is truncated; the files after it are skipped.
pub const NOTE_FILES: &[&str] = &["CRUSTLY.md", "AGENTS.md", "CLAUDE.md", ".crustly/memory.md"];

/// Where finished work is logged, relative to the working directory.
pub const PROGRESS_FILE: &str = ".crustly/progress.md";

/// The progress log is trimmed, oldest entries first, past this size.
const MAX_PROGRESS_BYTES: usize = 20_000;

/// Below this many tokens of budget left, no further notes file is read.
const MIN_FILE_BUDGET: u32 = 64;

/// Token budget for notes on a model with `window` tokens: an eighth of the
/// window, at most 2,000.
pub fn notes_budget(window: u32) -> u32 {
    (window / 8).min(2000)
}

/// The text of a notes file as the model gets it: without the marker lines
/// of `/init`'s block, and when the whole does not fit `budget`, with that
/// block first, since it holds the build and test commands.
fn arrange(name: &str, text: &str, budget: u32) -> String {
    let block = crate::project::block::find(name, text).ok().flatten();
    let without_markers = |text: &str| {
        let lines: Vec<&str> = text
            .lines()
            .filter(|l| !crate::project::block::is_marker_line(l))
            .collect();
        lines.join("\n").trim().to_string()
    };
    match block {
        None => text.trim().to_string(),
        Some(block) if token_count(text) > budget => {
            let rest = format!(
                "{}\n{}",
                text[..block.span.start].trim_end(),
                &text[block.span.end..]
            );
            format!("{}\n\n{}", block.content.trim(), rest.trim())
                .trim()
                .to_string()
        }
        Some(_) => without_markers(text),
    }
}

/// How much of a notes file is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoadedShare {
    pub percent: u32,
    /// `/init`'s block does not fit whole.
    pub block_cut: bool,
}

/// What of `text`, the future content of `path` in `dir`, would be read
/// within `max_tokens`, after the files that come before it.
pub fn loaded_share(dir: &Path, path: &str, text: &str, max_tokens: u32) -> LoadedShare {
    let mut remaining = max_tokens;
    for name in NOTE_FILES.iter().take_while(|n| **n != path) {
        if let Ok(before) = std::fs::read_to_string(dir.join(name)) {
            let (kept, _) = take_tokens(&arrange(name, &before, remaining), remaining);
            remaining = remaining.saturating_sub(token_count(&kept));
        }
    }
    if remaining < MIN_FILE_BUDGET {
        return LoadedShare {
            percent: 0,
            block_cut: true,
        };
    }
    let arranged = arrange(path, text, remaining);
    let (kept, truncated) = take_tokens(&arranged, remaining);
    let block = crate::project::block::find(path, text).ok().flatten();
    let percent = if truncated {
        (kept.len() * 100 / arranged.len().max(1)).min(99) as u32
    } else {
        100
    };
    LoadedShare {
        percent,
        block_cut: truncated && block.is_some_and(|b| !kept.contains(b.content.trim())),
    }
}

/// The "Project notes" section for the system prompt, from the notes files
/// in `dir`, or `None` when there are none. When `dir` is inside a project,
/// a file that `dir` does not have is taken from the project's root.
pub fn load_project_notes(dir: &Path, max_tokens: u32) -> Option<String> {
    let mut sections = Vec::new();
    let mut remaining = max_tokens;
    let root = repository_root(dir);
    for name in NOTE_FILES {
        if remaining < MIN_FILE_BUDGET {
            break;
        }
        let Some(text) = [Some(dir), root.as_deref()]
            .into_iter()
            .flatten()
            .find_map(|d| std::fs::read_to_string(d.join(name)).ok())
        else {
            continue;
        };
        let text = arrange(name, &text, remaining);
        let text = text.as_str();
        if text.is_empty() {
            continue;
        }
        let (kept, truncated) = take_tokens(text, remaining);
        remaining = remaining.saturating_sub(token_count(&kept));
        let mut section = format!("### {name}\n\n{kept}");
        if truncated {
            section.push_str(&format!("\n\n(Truncated - read {name} for the rest.)"));
        }
        sections.push(section);
    }

    let has_progress = dir.join(PROGRESS_FILE).is_file();
    if sections.is_empty() && !has_progress {
        return None;
    }
    let mut notes = String::from("## Project notes\n\nFrom files in the project. Follow them.");
    for section in sections {
        notes.push_str("\n\n");
        notes.push_str(&section);
    }
    if has_progress {
        notes.push_str(&format!(
            "\n\nA log of earlier work in this project is in {PROGRESS_FILE}; read it when \
             continuing a task."
        ));
    }
    Some(notes)
}

/// The nearest ancestor of `dir` with a `.git`, when it is not `dir`. The
/// home directory is no project.
fn repository_root(dir: &Path) -> Option<std::path::PathBuf> {
    let dir = std::fs::canonicalize(dir).ok()?;
    let home = dirs::home_dir().and_then(|h| std::fs::canonicalize(h).ok());
    let root = dir.ancestors().find(|a| a.join(".git").exists())?;
    (root != dir && Some(root) != home.as_deref()).then(|| root.to_path_buf())
}

/// The longest prefix of `text`, cut at a line end, that fits `max_tokens`,
/// and whether anything was cut.
fn take_tokens(text: &str, max_tokens: u32) -> (String, bool) {
    if token_count(text) <= max_tokens {
        return (text.to_string(), false);
    }
    let mut kept = String::new();
    let mut used = 0u32;
    for line in text.lines() {
        let cost = token_count(line) + 1;
        if used + cost > max_tokens {
            break;
        }
        kept.push_str(line);
        kept.push('\n');
        used += cost;
    }
    (kept.trim_end().to_string(), true)
}

/// One request's tool calls as one line: tool, target, and whether it
/// failed, without secrets since it is stored, for example `read_file src/main.rs; bash cargo check (failed)`.
/// Long requests keep their first calls and a count of the rest.
pub fn summarize_tool_calls(records: &[ToolCallRecord]) -> Option<String> {
    const MAX_CALLS: usize = 12;
    if records.is_empty() {
        return None;
    }
    let mut parts: Vec<String> = records
        .iter()
        .take(MAX_CALLS)
        .map(|r| {
            let mut part = r.name.clone();
            if let Some(target) =
                target_text(&r.input).map(|t| shorten(&redact_line(first_of(t)), t))
            {
                part.push(' ');
                part.push_str(&target);
            }
            if !r.success {
                part.push_str(" (failed)");
            }
            part
        })
        .collect();
    if records.len() > MAX_CALLS {
        parts.push(format!("and {} more", records.len() - MAX_CALLS));
    }
    Some(parts.join("; "))
}

/// What a call acted on: its path, command, pattern or URL, shortened.
pub(super) fn call_target(input: &Value) -> Option<String> {
    target_text(input).map(|text| shorten(first_of(text), text))
}

/// The argument that says what a call acts on, whole.
fn target_text(input: &Value) -> Option<&str> {
    const KEYS: &[&str] = &[
        "path",
        "file_path",
        "command",
        "pattern",
        "url",
        "query",
        "operation",
        "description",
    ];
    KEYS.iter()
        .find_map(|k| input.get(*k).and_then(Value::as_str))
}

/// The first line of a call's target.
fn first_of(text: &str) -> &str {
    text.lines().next().unwrap_or_default().trim()
}

/// `line`, the first line of `text`, at most 60 characters long, with a mark
/// when something is left out.
fn shorten(line: &str, text: &str) -> String {
    let mut target: String = line.chars().take(60).collect();
    if line.chars().count() > 60 || text.lines().nth(1).is_some() {
        target.push('…');
    }
    target
}

/// One finished request, for the progress log.
#[derive(Debug, Clone, Copy)]
pub struct ProgressEntry<'a> {
    /// What the user asked.
    pub request: &'a str,
    /// The request's tool calls (see [`summarize_tool_calls`]).
    pub tools: &'a str,
    /// The answer given.
    pub result: &'a str,
}

/// Append `entry` to the progress log in `dir`, creating it if needed and
/// dropping the oldest entries once it grows past its size cap.
pub fn append_progress(dir: &Path, entry: &ProgressEntry) -> std::io::Result<()> {
    let path = dir.join(PROGRESS_FILE);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut log = std::fs::read_to_string(&path).unwrap_or_default();
    if log.trim().is_empty() {
        log = "# Crustly progress log\n\nWork done by the agent in this project, newest last.\n"
            .to_string();
    }
    if !log.ends_with('\n') {
        log.push('\n');
    }
    log.push_str(&format!(
        "\n## {} - {}\n\n- Tools: {}\n- Result: {}\n",
        chrono::Local::now().format("%Y-%m-%d %H:%M"),
        first_line(entry.request, 100),
        entry.tools,
        first_line(entry.result, 200),
    ));

    while log.len() > MAX_PROGRESS_BYTES {
        let Some(first) = log.find("\n## ") else {
            break;
        };
        let Some(second) = log[first + 1..].find("\n## ").map(|i| first + 1 + i) else {
            break;
        };
        log.replace_range(first..second, "");
    }

    std::fs::write(path, log)
}

/// The first non-empty line of `text`, at most `max_chars` long, redacted when
/// it holds a secret.
fn first_line(text: &str, max_chars: usize) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or_default();
    let line = redact_line(line);
    let mut short: String = line.chars().take(max_chars).collect();
    if line.chars().count() > max_chars {
        short.push('…');
    }
    short
}

/// The last `entries` entries of the progress log in `dir`, one line each
/// (`date: request. Result: ...`), oldest first, within `max_tokens`. When
/// they do not all fit, the oldest are dropped first. Feeds the "Recent work"
/// section of the recall block (docs/improve-memory.md §9.3).
pub fn recent_work(dir: &Path, entries: usize, max_tokens: u32) -> Vec<String> {
    let Ok(log) = std::fs::read_to_string(dir.join(PROGRESS_FILE)) else {
        return Vec::new();
    };
    // Each entry starts with "## <date> - <request>" and has a "- Result:" line.
    let mut parsed: Vec<(String, String, String)> = Vec::new();
    let mut header: Option<String> = None;
    for line in log.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            header = Some(rest.to_string());
        } else if let Some(result) = line.strip_prefix("- Result: ") {
            if let Some(h) = header.take() {
                let (date, request) = h.split_once(" - ").unwrap_or(("", h.as_str()));
                parsed.push((
                    // The file can come from an older version, or from a
                    // cloned repository.
                    redact_line(date),
                    redact_line(request.trim_end_matches('.')),
                    redact_line(result),
                ));
            }
        }
    }

    let start = parsed.len().saturating_sub(entries);
    let mut kept: Vec<String> = Vec::new();
    let mut used = 0u32;
    for (date, request, result) in parsed[start..].iter().rev() {
        let line = if date.is_empty() {
            format!("{request}. Result: {result}")
        } else {
            format!("{date}: {request}. Result: {result}")
        };
        let cost = token_count(&line);
        if used + cost > max_tokens {
            break;
        }
        used += cost;
        kept.push(line);
    }
    kept.reverse();
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
    fn notes_come_from_the_files_present_in_order() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load_project_notes(dir.path(), 1000).is_none());

        std::fs::write(dir.path().join("CLAUDE.md"), "Use cargo nextest.").unwrap();
        std::fs::write(dir.path().join("AGENTS.md"), "Never push to main.").unwrap();
        let notes = load_project_notes(dir.path(), 1000).unwrap();
        assert!(notes.starts_with("## Project notes"));
        let agents = notes.find("### AGENTS.md").unwrap();
        let claude = notes.find("### CLAUDE.md").unwrap();
        assert!(agents < claude, "AGENTS.md is read before CLAUDE.md");
        assert!(notes.contains("Use cargo nextest."));
        assert!(!notes.contains(PROGRESS_FILE));
    }

    #[test]
    fn notes_are_truncated_to_the_budget_at_line_ends() {
        let dir = tempfile::tempdir().unwrap();
        let long = (0..400)
            .map(|i| format!("Rule number {i}: keep functions small."))
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(dir.path().join("AGENTS.md"), &long).unwrap();
        std::fs::write(dir.path().join("CLAUDE.md"), "Never reached.").unwrap();

        let notes = load_project_notes(dir.path(), 200).unwrap();
        assert!(notes.contains("Rule number 0:"));
        assert!(!notes.contains("Rule number 399:"));
        assert!(notes.contains("(Truncated - read AGENTS.md for the rest.)"));
        assert!(token_count(&notes) < 300, "{} tokens", token_count(&notes));
        assert!(
            !notes.contains("Never reached."),
            "files after an exhausted budget are skipped"
        );
    }

    #[test]
    fn notes_point_at_the_progress_log_when_there_is_one() {
        let dir = tempfile::tempdir().unwrap();
        append_progress(
            dir.path(),
            &ProgressEntry {
                request: "fix the bug",
                tools: "edit_file src/lib.rs",
                result: "Fixed.",
            },
        )
        .unwrap();
        let notes = load_project_notes(dir.path(), 1000).unwrap();
        assert!(notes.contains(PROGRESS_FILE));
    }

    #[test]
    fn notes_budget_is_an_eighth_of_the_window_up_to_2000() {
        assert_eq!(notes_budget(8192), 1024);
        assert_eq!(notes_budget(200_000), 2000);
    }

    #[test]
    fn tool_calls_are_summarized_with_their_targets() {
        let summary = summarize_tool_calls(&[
            record("read_file", json!({"path": "src/main.rs"}), true),
            record("bash", json!({"command": "cargo check\nmore"}), false),
            record("plan", json!({"operation": "create"}), true),
        ])
        .unwrap();
        assert_eq!(
            summary,
            "read_file src/main.rs; bash cargo check… (failed); plan create"
        );
        assert_eq!(summarize_tool_calls(&[]), None);
    }

    #[test]
    fn long_requests_keep_the_first_calls_and_count_the_rest() {
        let records: Vec<_> = (0..15)
            .map(|i| record("ls", json!({ "path": format!("d{i}") }), true))
            .collect();
        let summary = summarize_tool_calls(&records).unwrap();
        assert!(summary.ends_with("and 3 more"), "{summary}");
    }

    #[test]
    fn the_progress_log_grows_and_drops_its_oldest_entries() {
        let dir = tempfile::tempdir().unwrap();
        let result = "x".repeat(150);
        for i in 0..200 {
            append_progress(
                dir.path(),
                &ProgressEntry {
                    request: &format!("request {i}\nsecond line"),
                    tools: "edit_file a.rs",
                    result: &result,
                },
            )
            .unwrap();
        }
        let log = std::fs::read_to_string(dir.path().join(PROGRESS_FILE)).unwrap();
        assert!(log.starts_with("# Crustly progress log"));
        assert!(log.len() <= MAX_PROGRESS_BYTES);
        assert!(log.contains("request 199"));
        assert!(!log.contains("request 0\n") && !log.contains(" - request 0 "));
        assert!(!log.contains("second line"), "only the first line is kept");
    }

    fn log_entry(dir: &Path, request: &str, result: &str) {
        append_progress(
            dir,
            &ProgressEntry {
                request,
                tools: "edit_file src/lib.rs",
                result,
            },
        )
        .unwrap();
    }

    #[test]
    fn recent_work_gives_the_last_entries_oldest_first() {
        let dir = tempfile::tempdir().unwrap();
        for i in 1..=5 {
            log_entry(dir.path(), &format!("Task {i}"), &format!("Done {i}"));
        }
        let lines = recent_work(dir.path(), 3, 150);
        assert_eq!(lines.len(), 3);
        assert!(
            lines[0].contains("Task 3"),
            "oldest of the last three first: {lines:?}"
        );
        assert!(lines[2].contains("Task 5"));
        assert!(lines[2].ends_with("Result: Done 5"));
    }

    /// A fake key, built at runtime so no key-shaped literal is in the source.
    fn fake_key() -> String {
        ["sk-", "ant-", &"a1B2c3D4".repeat(5)].concat()
    }

    #[test]
    fn a_secret_never_reaches_the_progress_log() {
        let dir = tempfile::tempdir().unwrap();
        let key = fake_key();
        // Far enough along that the cut would leave only a piece of the key.
        let request = format!("{} {key}", "x".repeat(88));
        let command = format!("curl https://example.com/a/rather/long/path?key={key}");
        let tools =
            summarize_tool_calls(&[record("bash", json!({ "command": command }), true)]).unwrap();
        append_progress(
            dir.path(),
            &ProgressEntry {
                request: &request,
                tools: &tools,
                result: &format!("Stored {key} in the config"),
            },
        )
        .unwrap();
        let log = std::fs::read_to_string(dir.path().join(PROGRESS_FILE)).unwrap();
        assert!(!log.contains("sk-"), "{log}");
        assert_eq!(log.matches("[redacted]").count(), 3, "{log}");
    }

    #[test]
    fn a_secret_already_in_the_log_is_not_recalled() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(PROGRESS_FILE);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let key = fake_key();
        std::fs::write(
            path,
            format!("## 2026-12-01 10:00 - Use {key}\n\n- Tools: x\n- Result: Wrote {key}\n"),
        )
        .unwrap();
        assert_eq!(
            recent_work(dir.path(), 3, 150),
            ["2026-12-01 10:00: [redacted]. Result: [redacted]"]
        );
    }

    #[test]
    fn recent_work_is_empty_without_a_log() {
        let dir = tempfile::tempdir().unwrap();
        assert!(recent_work(dir.path(), 3, 150).is_empty());
    }

    #[test]
    fn recent_work_drops_the_oldest_entries_first_past_the_cap() {
        let dir = tempfile::tempdir().unwrap();
        for i in 1..=3 {
            log_entry(
                dir.path(),
                &format!("Request number {i} with some extra words"),
                "ok",
            );
        }
        let one_line = token_count(&recent_work(dir.path(), 1, 10_000)[0]);
        let lines = recent_work(dir.path(), 3, one_line * 2 + 2);
        assert!(lines.len() < 3, "the cap must drop something: {lines:?}");
        assert!(
            lines.last().unwrap().contains("number 3"),
            "the newest is kept"
        );
    }
}
