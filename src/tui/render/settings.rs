//! The Settings screen.

use super::list::{render_list, Item, List};
use crate::tui::app::App;
use crate::tui::settings::{KeyState, KEY_ORDER, SETTINGS};
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    Frame,
};

pub(super) fn render_settings(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let selected = app.settings.selected;
    let mut details = Vec::new();
    let settings = SETTINGS.iter().enumerate().map(|(index, setting)| {
        let locked = app.setting_locked_by(index);
        let chosen = index == selected;
        let value = app.setting_shown(index);
        let mut line = vec![Span::styled(format!("{:<18}", setting.label), t.text())];
        if chosen && locked.is_none() {
            line.push(Span::styled(format!("← {value} →"), t.bold(t.accent)));
        } else {
            line.push(Span::styled(format!("  {value}"), t.text()));
        }
        match &locked {
            Some(file) => line.push(Span::styled(format!("  set by {file}"), t.muted())),
            None if setting.next_start => line.push(Span::styled("  next start", t.muted())),
            None => {}
        }
        if chosen {
            details.push(Line::styled(setting.what, t.muted()));
        }
        Item {
            group: Some(match setting.section {
                "ui" => "Interface".to_string(),
                _ => "Agent".to_string(),
            }),
            lines: vec![Line::from(line)],
            ..Default::default()
        }
    });
    let mut items: Vec<_> = settings.collect();
    for row in app.key_rows() {
        let (mark, color) = match row.state {
            KeyState::Set => ("✓ set", t.success),
            KeyState::Refused => ("! refused", t.danger),
            KeyState::Absent => ("— absent", t.text_muted),
            KeyState::NotNeeded => ("no key needed", t.text_muted),
        };
        if items.len() == selected {
            details.push(Line::styled(row.advice, t.muted()));
            details.push(Line::styled(KEY_ORDER, t.muted()));
        }
        items.push(Item {
            group: Some("API keys".to_string()),
            lines: vec![Line::from(vec![
                Span::styled(format!("{:<18}  ", row.provider), t.text()),
                Span::styled(mark, t.fg(color)),
            ])],
            ..Default::default()
        });
    }
    let error = app.settings.error.iter();
    let list = List {
        items,
        selected,
        foot: error
            .map(|error| Line::styled(format!("! {error}"), t.fg(t.danger)))
            .collect(),
        details,
        ..Default::default()
    };
    render_list(f, app, area, list);
}
