//! What an empty chat shows.

use super::chat::chat_block;
use crate::tui::app::App;
use crate::tui::components::ferris;
use ratatui::{
    layout::{Alignment, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

/// The empty chat: Ferris strolling above a welcome and the shortcuts worth
/// knowing first.
pub(super) fn render_welcome(f: &mut Frame, app: &App, area: Rect) {
    let inner_width = area.width.saturating_sub(2) as usize;
    // On a small terminal the text needs the rows more.
    let mut lines = if f.area().height < 20 {
        Vec::new()
    } else {
        ferris::walking_lines(app.animation_frame, inner_width.min(40), ferris::Mood::Idle)
    };
    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled(
            "Welcome to Crustly ",
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("v{}", env!("CARGO_PKG_VERSION")),
            Style::default()
                .fg(ferris::SHELL)
                .add_modifier(Modifier::BOLD),
        ),
    ]));
    lines.push(Line::from(Span::styled(
        "Ask a question, or describe a change to make.",
        Style::default()
            .fg(Color::DarkGray)
            .add_modifier(Modifier::ITALIC),
    )));
    lines.push(Line::from(""));

    let newline_key = if app.kitty_keyboard_protocol_active {
        "Shift+Enter"
    } else {
        "Alt+Enter"
    };
    let tips = [
        ("Enter", "send your message"),
        (newline_key, "start a new line"),
        ("@", "attach a file"),
        ("/review /spec", "run a built-in skill"),
        ("Ctrl+Y", "copy the last answer"),
        ("Ctrl+H", "every shortcut"),
    ];
    // Padded to one width so the centered rows line up as a column.
    for (key, what) in tips {
        lines.push(Line::from(vec![
            Span::styled(
                format!("{key:<15}"),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("{what:<22}"), Style::default().fg(Color::Gray)),
        ]));
    }

    let free_rows = (area.height.saturating_sub(2) as usize).saturating_sub(lines.len());
    let mut centered = vec![Line::from(""); free_rows / 2];
    centered.extend(lines);

    let welcome = Paragraph::new(centered)
        .block(chat_block(false, false))
        .alignment(Alignment::Center);
    f.render_widget(welcome, area);
}

#[cfg(test)]
mod tests {
    use crate::tui::events::AppMode;
    use crate::tui::render::tests::{assistant_message, render_to_string, test_app};

    #[tokio::test]
    async fn an_empty_chat_shows_ferris_and_a_welcome() {
        let mut app = test_app().await;
        app.mode = AppMode::Chat;

        let screen = render_to_string(&app, 100, 30);
        assert!(screen.contains("Welcome to Crustly"));
        assert!(screen.contains('▀'), "Ferris is on screen:\n{screen}");
        let small = render_to_string(&app, 100, 19);
        assert!(!small.contains('▀'), "no room for Ferris:\n{small}");
        assert!(small.contains("Welcome to Crustly"), "{small}");
        assert!(screen.contains("attach a file"));

        app.messages.push(assistant_message("hello"));
        let screen = render_to_string(&app, 100, 30);
        assert!(!screen.contains("Welcome to Crustly"));
    }
}
