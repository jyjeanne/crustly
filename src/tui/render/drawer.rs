//! The drawer: what the header has no room for. It informs and never asks.

use super::header::{context_color, short_count};
use super::tools::{and_more, counts};
use crate::llm::tools::SubAgentStatus;
use crate::tui::app::App;
use crate::tui::layout::Drawer;
use crate::tui::session_log::SessionLog;
use crate::tui::text::{cut, cut_start, fit};
use ratatui::{
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Padding, Paragraph},
    Frame,
};
use unicode_width::UnicodeWidthStr;

pub(super) fn render_drawer(f: &mut Frame, app: &App, drawer: Drawer) {
    let t = &app.theme;
    let area: Rect = match drawer {
        Drawer::Docked(area) | Drawer::Over(area) => area,
    };
    f.render_widget(Clear, area);
    let block = Block::new()
        .borders(Borders::LEFT)
        .border_style(t.fg(t.border))
        .padding(Padding::horizontal(1))
        .style(Style::new().fg(t.text).bg(t.surface));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let width = inner.width as usize;
    let row = |name: &str, value: String, style: Style| {
        let value = cut(&value, width.saturating_sub(10));
        Line::from(vec![
            Span::styled(format!("{name:<10}"), t.muted()),
            Span::styled(value, style),
        ])
    };
    let mut lines = Vec::new();
    if let Some(usage) = app.context_usage() {
        lines.push(Line::styled("Context", t.bold(t.accent_soft)));
        let percent = 100.0 * usage.used as f64 / usage.window.max(1) as f64;
        lines.push(row(
            "Used",
            format!("{} · {percent:.0}%", short_count(usage.used.into())),
            t.fg(context_color(t, &usage)),
        ));
        lines.push(row("Window", short_count(usage.window.into()), t.text()));
        let profile = if usage.core_tools_only {
            "core"
        } else {
            "full"
        };
        let tools = format!("{profile} · {}", usage.tool_count);
        lines.push(row("Tools", tools, t.text()));
        lines.push(Line::default());
    }
    lines.push(Line::styled("Session", t.bold(t.accent_soft)));
    let directory = app.directory_shown(&app.working_directory);
    let directory = cut_start(&directory, width.saturating_sub(10));
    lines.push(row("Directory", directory, t.text()));
    lines.push(row(
        "Tokens",
        short_count(app.total_tokens().into()),
        t.text(),
    ));
    if app.total_cost() > 0.0 {
        let cost = format!("${:.4}", app.total_cost());
        lines.push(row("Cost", cost, t.text()));
    }
    if let Some(log) = app.session_log() {
        lines.extend(log_lines(log, app, width));
    }
    f.render_widget(Paragraph::new(lines), inner);
}

/// What the runs of the session did. An empty section is not shown.
fn log_lines(log: &SessionLog, app: &App, width: usize) -> Vec<Line<'static>> {
    const ROWS: usize = 6;
    let t = &app.theme;
    // `value` keeps its place, then as much of `name` as fits.
    let row = |name: &str, value: &str, style: Style| {
        let name = fit(name, width.saturating_sub(value.width() + 1));
        Line::from(vec![
            Span::styled(name, t.text()),
            Span::raw(" "),
            Span::styled(value.to_string(), style),
        ])
    };
    let mut lines = Vec::new();
    let mut section = |title: &str, count: usize, noun: &str, rows: Vec<Line<'static>>| {
        if count == 0 {
            return;
        }
        lines.push(Line::default());
        lines.push(Line::styled(title.to_string(), t.bold(t.accent_soft)));
        let left_out = count - rows.len();
        lines.extend(rows);
        if left_out > 0 {
            lines.push(Line::styled(and_more(left_out, noun), t.muted()));
        }
    };

    // The newest of each.
    let compactions = log.compactions.iter().rev().take(ROWS);
    let compactions = compactions.map(|(before, after)| {
        let (before, after) = (short_count(*before as i64), short_count(*after as i64));
        Line::styled(format!("{before} → {after} tokens"), t.text())
    });
    section(
        "Compactions",
        log.compactions.len(),
        "compaction",
        compactions.collect(),
    );

    let agents = log.agents.iter().rev().take(ROWS).map(|agent| {
        let (state, color) = match agent.status {
            SubAgentStatus::Queued => ("queued", t.text_muted),
            SubAgentStatus::Running => ("running", t.accent),
            SubAgentStatus::Completed => ("done", t.success),
            SubAgentStatus::Failed => ("failed", t.danger),
            SubAgentStatus::Cancelled => ("cancelled", t.text_muted),
        };
        row(&agent.description, state, t.fg(color))
    });
    section(
        "Sub-agents",
        log.agents.len(),
        "sub-agent",
        agents.collect(),
    );

    let files = log.files.iter().rev().take(ROWS).map(|file| {
        let path = file.path.strip_prefix(&app.working_directory);
        let path = path.unwrap_or(&file.path).display().to_string();
        let counts = counts(file.added, file.removed);
        let path = cut_start(&path, width.saturating_sub(counts.width() + 1));
        row(&path, &counts, t.muted())
    });
    section("Changed files", log.files.len(), "file", files.collect());
    lines
}
