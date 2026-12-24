//! What an empty chat shows.

use crate::tui::app::App;
use crate::tui::components::ferris;
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    Frame,
};

/// The empty chat: Ferris strolling above where to start.
pub(super) fn render_welcome(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    const WIDTH: u16 = 48;
    let width = area.width.min(WIDTH);
    // On a small terminal the text needs the rows more, and half blocks are
    // nothing without colour.
    let mut lines = if f.area().height < 20 || t.depth == crate::tui::theme::Depth::None {
        Vec::new()
    } else {
        ferris::walking_lines(app.animation_frame, width as usize, ferris::Mood::Idle)
    };
    if !lines.is_empty() {
        lines.push(Line::default());
    }
    lines.push(Line::from(vec![
        Span::styled("Welcome to Crustly ", t.bold(t.text)),
        Span::styled(format!("v{}", env!("CARGO_PKG_VERSION")), t.muted()),
    ]));
    lines.push(Line::styled(
        "Ask a question, or describe a change.",
        t.muted(),
    ));
    lines.push(Line::default());

    let init = ("/init", "write a guide to this project");
    let entries = [
        ("/", "every command"),
        ("/ask", "read-only: nothing is changed"),
        ("@", "attach an image or a path"),
        ("F1", "every key"),
    ];
    let entries = app.offers_init.then_some(init).into_iter().chain(entries);
    for (key, what) in entries {
        lines.push(Line::from(vec![
            Span::styled(format!("{key:<8}"), t.bold(t.accent)),
            Span::styled(what, t.text()),
        ]));
    }
    if let Some((title, at)) = &app.last_session {
        lines.push(Line::default());
        lines.push(Line::styled(
            format!("Last session: {title} · {} · Ctrl+L", app.ago(*at)),
            t.muted(),
        ));
    }

    let top = area.height.saturating_sub(lines.len() as u16) / 2;
    let x = area.x + (area.width - width) / 2;
    let buffer = f.buffer_mut();
    for (y, line) in (area.y + top..area.bottom()).zip(&lines) {
        buffer.set_line(x, y, line, area.right() - x);
    }
}

#[cfg(test)]
mod tests {
    use crate::tui::render::tests::{assistant_message, render_to_string, test_app};

    #[tokio::test]
    async fn an_empty_chat_shows_ferris_and_where_to_start() {
        let mut app = test_app().await;
        app.offers_init = true;
        app.last_session = Some((
            "Parser errors".into(),
            app.now() - chrono::Duration::hours(2),
        ));
        let screen = render_to_string(&app, 100, 30);
        for text in [
            "Welcome to Crustly",
            "/init",
            "attach an image",
            "/ask",
            "F1",
            "Last session: Parser errors · 2 h ago · Ctrl+L",
        ] {
            assert!(screen.contains(text), "{text}:\n{screen}");
        }
        assert!(screen.contains('▀'), "Ferris is on screen:\n{screen}");
        let small = render_to_string(&app, 100, 19);
        assert!(!small.contains('▀'), "no room for Ferris:\n{small}");
        assert!(small.contains("Welcome to Crustly"), "{small}");

        app.offers_init = false;
        assert!(!render_to_string(&app, 100, 30).contains("/init"));
        app.messages.push(assistant_message("hello"));
        let screen = render_to_string(&app, 100, 30);
        assert!(!screen.contains("Welcome to Crustly"));
    }
}
