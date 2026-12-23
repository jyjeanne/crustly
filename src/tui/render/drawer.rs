//! The drawer: what the header has no room for. It informs and never asks.

use super::header::{context_color, short_count};
use crate::tui::app::App;
use crate::tui::layout::Drawer;
use crate::tui::text::cut;
use ratatui::{
    layout::Rect,
    style::Style,
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Padding, Paragraph},
    Frame,
};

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
    // The end of a path says the most.
    let directory = app.directory_shown(&app.working_directory);
    let skip = directory.chars().count().saturating_sub(width - 10);
    let directory = if skip == 0 {
        directory
    } else {
        let end: String = directory.chars().skip(skip + 1).collect();
        format!("…{end}")
    };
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
    f.render_widget(Paragraph::new(lines), inner);
}
