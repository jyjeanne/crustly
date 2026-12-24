//! The rows of a reply's tool calls (docs/tui-redesign.md §5.2).

use super::activity::format_elapsed;
use super::header::spinner;
use crate::llm::agent::{ToolOutcome, ToolStatus};
use crate::tui::app::{plural, App};
use crate::tui::text::cut;
use crate::tui::transcript::{ToolLine, ToolState};
use ratatui::text::{Line, Span};
use std::time::Duration;

/// More consecutive reads and searches than this take one row.
const MERGE_OVER: usize = 3;

/// The kind of a call that succeeded and only looked at something.
fn looked(tool: &ToolLine) -> Option<&'static str> {
    let ToolState::Done(outcome) = &tool.state else {
        return None;
    };
    match tool.name.as_str() {
        _ if outcome.status != ToolStatus::Ok => None,
        "read_file" => Some("read"),
        "grep" | "glob" | "ls" | "web_search" | "search_memory" => Some("search"),
        _ => None,
    }
}

/// One row for each call, and the end of the output of those that failed.
pub(super) fn tool_lines(tools: &[&ToolLine], app: &App, width: usize) -> Vec<Line<'static>> {
    let t = &app.theme;
    let mut lines = Vec::new();
    let mut rest = tools;
    while let Some(first) = rest.first() {
        let run = rest.iter().take_while(|tool| looked(tool).is_some());
        let run = run.count();
        if run > MERGE_OVER {
            let count = |kind| {
                let of_kind = rest[..run].iter().filter(|tool| looked(tool) == Some(kind));
                of_kind.count()
            };
            let mut parts = Vec::new();
            for (count, one, more) in [
                (count("read"), "read", "reads"),
                (count("search"), "search", "searches"),
            ] {
                if count > 0 {
                    let noun = if count == 1 { one } else { more };
                    parts.push(format!("{count} {noun}"));
                }
            }
            lines.push(Line::from(vec![
                Span::styled("✓ ", t.fg(t.success)),
                Span::styled(cut(&parts.join(" · "), width), t.muted()),
            ]));
            rest = &rest[run..];
            continue;
        }
        lines.extend(one_tool(first, app, width));
        rest = &rest[1..];
    }
    lines
}

/// The time, once it says something.
fn time(elapsed: Duration) -> Option<String> {
    (elapsed.as_secs() > 0).then(|| format_elapsed(elapsed))
}

fn result(outcome: &ToolOutcome) -> Vec<String> {
    let word = match outcome.status {
        ToolStatus::Denied => return vec!["denied".to_string()],
        ToolStatus::Cancelled => return vec!["cancelled".to_string()],
        ToolStatus::Failed => Some("failed".to_string()),
        ToolStatus::Ok => outcome.summary.clone(),
    };
    let diff = outcome.diff.map(|(added, removed)| counts(added, removed));
    [word, diff, time(outcome.elapsed)]
        .into_iter()
        .flatten()
        .collect()
}

fn one_tool(tool: &ToolLine, app: &App, width: usize) -> Vec<Line<'static>> {
    let t = &app.theme;
    let (symbol, style, result, tail): (_, _, _, &[String]) = match &tool.state {
        ToolState::Running { since } => {
            let session = app.current_session.as_ref().map(|session| session.id);
            let result = if !session.is_some_and(|id| app.approvals.waits_for(id)) {
                time(since.elapsed())
            } else {
                Some("waiting for you".to_string())
            };
            let result = result.into_iter().collect();
            (spinner(app), t.fg(t.accent), result, &[])
        }
        ToolState::Done(outcome) => {
            let (symbol, color) = match outcome.status {
                ToolStatus::Ok => ("✓", t.success),
                ToolStatus::Failed | ToolStatus::Denied => ("✗", t.danger),
                ToolStatus::Cancelled => ("✗", t.text_muted),
            };
            (symbol, t.fg(color), result(outcome), &outcome.tail)
        }
    };

    // The result keeps its place; what does not fit is the target's end.
    let mut result = result.join(" · ");
    if !result.is_empty() {
        result.insert_str(0, " · ");
    }
    let mut room = width.saturating_sub(2);
    let mut take = |text: &str, reserved: usize| {
        let text = cut(text, room.saturating_sub(reserved).max(1));
        room = room.saturating_sub(Span::raw(text.as_str()).width());
        text
    };
    let kept = Span::raw(result.as_str()).width();
    let name = tool.name.strip_suffix("_file").unwrap_or(&tool.name);
    let mut spans = vec![
        Span::styled(format!("{symbol} "), style),
        Span::styled(take(name, kept), t.fg(t.accent_soft)),
    ];
    if let Some(target) = &tool.target {
        // A path under the project says enough without the project.
        let here = app.working_directory.display().to_string();
        let target = target
            .strip_prefix(&here)
            .and_then(|rest| rest.strip_prefix(['/', '\\']))
            .unwrap_or(target);
        spans.push(Span::styled(take(&format!(" {target}"), kept), t.text()));
    }
    spans.push(Span::styled(cut(&result, room.max(1)), t.muted()));

    let mut lines = vec![Line::from(spans)];
    for line in tail {
        let line = cut(line, width.saturating_sub(2));
        lines.push(Line::styled(format!("  {line}"), t.muted()));
    }
    lines
}

/// The row that stands for the calls of a stored reply.
pub(super) fn log_line(log: &str, app: &App, width: usize) -> Line<'static> {
    Line::styled(cut(&format!("tools  {log}"), width), app.theme.muted())
}

/// "+6 −3".
pub(in crate::tui) fn counts(added: u32, removed: u32) -> String {
    format!("+{added} −{removed}")
}

/// "and 3 more files".
pub(super) fn and_more(count: usize, noun: &str) -> String {
    format!("and {}", plural(count, &format!("more {noun}")))
}
