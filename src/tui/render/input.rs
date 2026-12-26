//! The input box.

use crate::llm::agent::ChatMode;
use crate::tui::app::App;
use crate::tui::chat_mode::mode_name;
use crate::tui::keymap;
use crate::tui::theme::Theme;
use ratatui::{
    layout::Rect,
    text::Span,
    widgets::{Block, BorderType, Borders},
    Frame,
};

/// The keys worth recalling, as many as fit in the border.
fn hints(app: &App, width: u16) -> String {
    let newline = if app.kitty_keyboard_protocol_active {
        keymap::NEWLINE_KITTY
    } else {
        keymap::NEWLINE
    };
    let hints = [
        "/ commands".to_string(),
        format!("@ {}", keymap::ATTACH.short),
        format!("{} {}", newline.first(), newline.short),
    ];
    let mut line = String::new();
    for hint in hints {
        if line.len() + hint.len() + 6 > width as usize {
            break;
        }
        line.push_str("  ");
        line.push_str(&hint);
    }
    if line.is_empty() {
        line
    } else {
        format!("{} ", &line[1..])
    }
}

pub(super) fn render_input(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    // Typing goes on during a reply, but what is sent waits for its end.
    let color = if app.is_processing {
        t.border
    } else {
        t.accent
    };
    let mode = app.session_mode();
    let mode_color = match mode {
        ChatMode::Ask => t.accent_soft,
        ChatMode::Code => color,
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(t.fg(color))
        // The mode of the next message, whatever the one in flight runs in.
        .title_top(Span::styled(
            format!(" {} ", mode_name(mode)),
            t.bold(mode_color),
        ))
        .title_bottom(Span::styled(hints(app, area.width), t.muted()));
    let inner = block.inner(area);
    f.render_widget(block, area);
    let typed = Theme::verbatim(t.text());
    f.buffer_mut().set_style(inner, typed);
    // Itself, not a clone: it learns its width, by which ↑ and ↓ move.
    f.render_widget(&app.textarea, inner);
}

#[cfg(test)]
mod tests {
    use crate::tui::render::tests::{render_to_string, test_app};
    use ratatui::style::Modifier;

    #[tokio::test]
    async fn chat_input_renders_textarea_contents_and_hint() {
        let mut app = test_app().await;
        app.textarea.insert_str("hi");
        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("│hi"), "{screen}");
        assert!(screen.contains("Alt+Enter newline"), "{screen}");
        app.kitty_keyboard_protocol_active = true;
        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("Shift+Enter newline"), "{screen}");
    }

    /// Regression: on Windows the hint named Alt+Enter, which makes Windows
    /// Terminal full screen, although Shift+Enter works.
    #[tokio::test]
    async fn the_newline_hint_names_a_key_that_works() {
        let mut app = test_app().await;
        app.set_kitty_keyboard_protocol_active(false);
        let screen = render_to_string(&app, 100, 20);
        let key = if cfg!(windows) { "Shift" } else { "Alt" };
        assert!(screen.contains(&format!("{key}+Enter newline")), "{screen}");
    }

    #[tokio::test]
    async fn at_23_a_long_line_enlarges_the_input_and_keeps_the_cursor() {
        let mut app = test_app().await;
        app.textarea.insert_str("word ".repeat(80) + "THE-END");
        for (width, height, rows) in [(80, 24, 6), (40, 10, 1), (140, 42, 3), (60, 16, 3)] {
            let mut terminal =
                ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
            let frame = terminal
                .draw(|f| crate::tui::render::render(f, &app))
                .unwrap();
            let boxed = (0..height).filter(|y| {
                frame.buffer[(0, *y)].symbol() == "│"
                    && frame.buffer[(width - 1, *y)].symbol() == "│"
            });
            assert_eq!(boxed.count(), rows, "{width}×{height}");
            let cursor = |cell: &ratatui::buffer::Cell| cell.modifier.contains(Modifier::REVERSED);
            assert!(frame.buffer.content.iter().any(cursor), "{width}×{height}");
            let screen = render_to_string(&app, width, height);
            assert!(screen.contains("THE-END"), "{screen}");
        }
    }
}
