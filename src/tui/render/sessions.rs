//! The sessions screen.

use super::header::short_count;
use super::list::{filter_line, nothing, render_list, Item, List};
use crate::tui::app::App;
use crate::tui::layout::Size;
use crate::tui::text::{cut, fit};
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    Frame,
};

pub(super) fn render_sessions(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let size = Size::of(f.area());
    let today = app.local(app.now()).date_naive();
    let current = app.current_session.as_ref().map(|s| s.id);
    let mut items = Vec::new();
    for (index, session) in app.shown_sessions().into_iter().enumerate() {
        let at = app.local(session.updated_at);
        let days = (today - at.date_naive()).num_days();
        let (group, at) = match days {
            ..=0 => ("Today", at.format("%H:%M")),
            1 => ("Yesterday", at.format("%H:%M")),
            _ => ("Older", at.format("%Y-%m-%d")),
        };
        let mut about = format!("{:>10}", at.to_string());
        if size != Size::Small {
            let tokens = short_count(session.token_count.into());
            about = format!("{tokens:>7} tok  {about}");
        }
        // The title comes first.
        if area.width >= 78 {
            let model = session.model.as_deref().unwrap_or_default();
            about = format!("{}  {about}", fit(model, 20));
        }
        let renaming = app.session_view.renaming.as_ref();
        let renaming = renaming.filter(|_| index == app.selected_session_index);
        let mark = if Some(session.id) == current {
            "● "
        } else {
            "  "
        };
        let room = (area.width as usize)
            .saturating_sub(about.chars().count() + 7)
            .max(4);
        let title = match renaming {
            Some(title) => {
                // The end is where the user types.
                let skip = title.chars().count().saturating_sub(room - 1);
                let end: String = title.chars().skip(skip).collect();
                Span::styled(format!("{end}{}", t.cursor().content), t.bold(t.accent))
            }
            None => {
                let title = session.title.as_deref().unwrap_or("Untitled");
                Span::styled(cut(title, room), t.text())
            }
        };
        let gap = " ".repeat(room.saturating_sub(title.width()) + 2);
        items.push(Item {
            group: Some(group.to_string()),
            lines: vec![Line::from(vec![
                Span::styled(mark, t.fg(t.success)),
                title,
                Span::raw(gap),
                Span::styled(about, t.muted()),
            ])],
            ..Default::default()
        });
    }
    let mut head = filter_line(app);
    if items.is_empty() {
        head.push(nothing(
            app,
            if app.session_view.archived {
                "No archived sessions."
            } else {
                "No sessions yet. Press n to start one."
            },
        ));
    }
    let list = List {
        head,
        items,
        selected: app.selected_session_index,
        ..Default::default()
    };
    render_list(f, app, area, list);
}
