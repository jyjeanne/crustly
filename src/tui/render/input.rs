//! The input box.

use crate::tui::app::App;
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::Span,
    widgets::{Block, Borders},
    Frame,
};

/// Rows the chat input box takes: its text, from 3 lines up to 10, plus
/// borders. It grows as a message gets longer, so a pasted block shows.
pub(super) fn input_box_height(app: &App) -> u16 {
    app.textarea.lines().len().clamp(3, 10) as u16 + 2
}

/// Render the input box. Clones `app.textarea` rather than mutating it in
/// place, since every other `render_*` function takes `app: &App` and this
/// keeps that read-only convention intact (`TextArea::set_block`/
/// `set_cursor_style` need `&mut self`, but only to apply per-frame
/// styling, not to change the actual buffer contents).
pub(super) fn render_input(f: &mut Frame, app: &App, area: Rect) {
    let title = if app.is_processing {
        Span::styled(
            " ⏸️  Input (waiting for response...) ",
            Style::default().fg(Color::DarkGray),
        )
    } else {
        let newline_hint = if app.kitty_keyboard_protocol_active {
            "Shift+Enter for newline"
        } else {
            "Alt+Enter for newline"
        };
        Span::styled(
            format!(
                " ✏️  Type your message (Enter to send, {newline_hint}, ↑ history, Esc to clear) "
            ),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )
    };

    let border_style = if app.is_processing {
        Style::default().fg(Color::DarkGray)
    } else {
        Style::default().fg(Color::Cyan)
    };

    let mut textarea = app.textarea.clone();
    textarea.set_style(Style::default().fg(Color::White));
    if app.is_processing {
        // No visible cursor while a response is in flight, matching the
        // previous behavior of not appending a cursor glyph.
        textarea.set_cursor_style(Style::default());
    }
    textarea.set_block(
        Block::default()
            .borders(Borders::ALL)
            .title(title)
            .border_style(border_style),
    );

    f.render_widget(&textarea, area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::events::AppMode;
    use crate::tui::render::tests::{render_to_string, test_app};

    #[tokio::test]
    async fn chat_input_renders_textarea_contents_and_hint() {
        let mut app = test_app().await;
        app.mode = AppMode::Chat;
        app.textarea.insert_str("hi");

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("hi"));
        assert!(screen.contains("Enter to send"));
    }

    #[tokio::test]
    async fn the_input_box_grows_with_its_text() {
        let mut app = test_app().await;
        assert_eq!(input_box_height(&app), 5);
        app.textarea.insert_str("1\n2\n3\n4\n5\n6");
        assert_eq!(input_box_height(&app), 8);
        app.textarea.insert_str("\nmore".repeat(30));
        assert_eq!(input_box_height(&app), 12);
    }
}
