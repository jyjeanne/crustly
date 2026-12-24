//! The question asked before anything is deleted for good.

use crate::tui::app::App;
use crate::tui::text::wrap;
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Padding, Paragraph},
    Frame,
};

fn rows(app: &App, width: u16) -> Vec<Line<'static>> {
    let t = &app.theme;
    let Some(confirm) = &app.confirm else {
        return Vec::new();
    };
    let width = width.saturating_sub(4) as usize;
    let lines = |text: &str, style| {
        let rows = wrap(&crate::tui::text::visible(text), width.max(1));
        rows.into_iter().map(move |row| Line::styled(row, style))
    };
    let mut question = lines(&confirm.question, t.bold(t.text)).collect::<Vec<_>>();
    question.truncate(2);
    question.extend(lines(&confirm.loses, t.muted()).take(2));
    let mut keys = vec![
        Span::styled("y", t.bold(t.danger)),
        Span::styled(format!(" {}   ", confirm.verb), t.text()),
    ];
    if let Some((verb, _)) = &confirm.keep {
        keys.push(Span::styled("k", t.bold(t.warning)));
        keys.push(Span::styled(format!(" {verb}   "), t.text()));
    }
    keys.push(Span::styled("n", t.bold(t.success)));
    keys.push(Span::styled(format!(" {}", confirm.no), t.text()));
    question.push(Line::from(keys));
    question
}

pub(super) fn confirm_height(app: &App, width: u16) -> u16 {
    rows(app, width).len() as u16 + 2
}

pub(super) fn render_confirm(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let mut rows = rows(app, area.width);
    // The keys keep the last row.
    let room = area.height.saturating_sub(2).max(1) as usize;
    while rows.len() > room {
        rows.remove(rows.len() - 2);
    }
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(t.fg(t.danger))
        .padding(Padding::horizontal(1));
    f.render_widget(Clear, area);
    f.render_widget(Paragraph::new(rows).block(block), area);
}
