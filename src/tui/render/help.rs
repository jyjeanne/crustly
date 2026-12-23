//! The help screen.

use crate::tui::app::App;
use ratatui::{
    layout::{Alignment, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

/// A single "key → description" row, the recurring building block of the help screen.
fn help_row(key: &'static str, desc: impl Into<String>, key_color: Color) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            key,
            Style::default().fg(key_color).add_modifier(Modifier::BOLD),
        ),
        Span::styled("→ ", Style::default().fg(Color::DarkGray)),
        Span::styled(desc.into(), Style::default().fg(Color::White)),
    ])
}

/// A single "✓ Name - description" row used in the FEATURES section.
fn feature_row(name: &'static str, desc: &'static str) -> Line<'static> {
    Line::from(vec![
        Span::styled("  ✓ ", Style::default().fg(Color::Green)),
        Span::styled(
            name,
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(desc, Style::default().fg(Color::DarkGray)),
    ])
}

/// Blank line + boxed section title + blank line, shared by every help section.
fn help_section_header(title: &'static str) -> [Line<'static>; 3] {
    [
        Line::from(""),
        Line::from(Span::styled(title, Style::default().fg(Color::Cyan))),
        Line::from(""),
    ]
}

fn help_global_commands() -> Vec<Line<'static>> {
    let mut lines =
        help_section_header("╭─ GLOBAL COMMANDS ─────────────────────────────────────────╮")
            .to_vec();
    lines.extend([
        help_row(
            "  Ctrl+C       ",
            "Cancel the request or clear the input; press twice to quit",
            Color::Yellow,
        ),
        help_row("  Ctrl+N       ", "Create new chat session", Color::Yellow),
        help_row(
            "  Ctrl+L       ",
            "List all sessions (switch sessions)",
            Color::Yellow,
        ),
        help_row("  Ctrl+H, F1   ", "Show or leave this help", Color::Yellow),
        help_row(
            "  Ctrl+K       ",
            "Delete the session's messages; press twice",
            Color::Yellow,
        ),
        help_row(
            "  Ctrl+O       ",
            "Show Model Info panel (provider, model, context, perf)",
            Color::Yellow,
        ),
        help_row(
            "  Ctrl+W       ",
            "Switch to a different local Ollama model",
            Color::Yellow,
        ),
        help_row(
            "  Ctrl+G       ",
            "Local llama.cpp models: switch, download, or delete",
            Color::Yellow,
        ),
        help_row(
            "  Shift+Tab    ",
            "Cycle Auto Mode: Interactive → AutoPlan → FullAuto",
            Color::Yellow,
        ),
    ]);
    lines
}

fn help_chat_mode(app: &App) -> Vec<Line<'static>> {
    let newline_key = if app.kitty_keyboard_protocol_active {
        "  Shift+Enter  "
    } else {
        "  Alt+Enter    "
    };

    let mut lines =
        help_section_header("╭─ CHAT MODE ───────────────────────────────────────────────╮")
            .to_vec();
    lines.extend([
        help_row("  Enter        ", "Send message to LLM", Color::Green),
        help_row(
            newline_key,
            "New line in message (multi-line input)",
            Color::Green,
        ),
        help_row(
            "  ↑ / ↓        ",
            "Recall previous messages (edit and resend; moves the cursor in a multi-line draft)",
            Color::Green,
        ),
        help_row(
            "  Ctrl+Enter   ",
            "Send message (legacy alias)",
            Color::Green,
        ),
        help_row(
            "  ←/→/↑/↓      ",
            "Move cursor (Ctrl+←/→ jumps by word)",
            Color::Green,
        ),
        help_row("  Home/End     ", "Jump to start/end of line", Color::Green),
        help_row(
            "  Backspace    ",
            "Delete character at cursor (Ctrl+Backspace/Delete: whole word)",
            Color::Green,
        ),
        help_row(
            "  Ctrl+Y       ",
            "Copy last response (or its code block) to clipboard",
            Color::Green,
        ),
        help_row(
            "  Ctrl+V       ",
            "Paste from system clipboard at cursor",
            Color::Green,
        ),
        help_row(
            "  Ctrl+Z       ",
            "Undo the last edit to the input (Ctrl+Shift+Z: redo)",
            Color::Green,
        ),
        help_row(
            "  /init        ",
            "Write a project guide to AGENTS.md, after a review",
            Color::Green,
        ),
        help_row(
            "  /architect   ",
            "Design a change for review, then apply it: /architect <request>",
            Color::Green,
        ),
        help_row(
            "  /map [focus] ",
            "Outline of the repository, around files or symbols",
            Color::Green,
        ),
        help_row(
            "  Escape       ",
            "Clear input buffer, or cancel the request in flight",
            Color::Green,
        ),
        help_row("  Page Up      ", "Scroll chat history up", Color::Green),
        help_row(
            "  Page Down    ",
            "Scroll chat history down, back to the newest output",
            Color::Green,
        ),
        help_row("  Ctrl+End     ", "Back to the newest output", Color::Green),
        help_row(
            "  @            ",
            "Attach a file to the message",
            Color::Green,
        ),
        help_row(
            "  Alt+T        ",
            "Expand or collapse the last reply's thinking (or /thinking)",
            Color::Green,
        ),
    ]);
    lines
}

fn help_session_list() -> Vec<Line<'static>> {
    let mut lines =
        help_section_header("╭─ SESSION LIST ────────────────────────────────────────────╮")
            .to_vec();
    lines.extend([
        help_row(
            "  ↑/↓          ",
            "Navigate through sessions",
            Color::Magenta,
        ),
        help_row("  Enter        ", "Load selected session", Color::Magenta),
        help_row("  Escape       ", "Return to chat", Color::Magenta),
    ]);
    lines
}

fn help_plan_mode() -> Vec<Line<'static>> {
    let mut lines =
        help_section_header("╭─ PLAN MODE ───────────────────────────────────────────────╮")
            .to_vec();
    lines.extend([
        help_row("  Ctrl+P       ", "Toggle Plan Mode view", Color::Blue),
        help_row(
            "  Ctrl+A       ",
            "Approve plan and start execution",
            Color::Blue,
        ),
        help_row(
            "  Ctrl+R       ",
            "Reject plan and return to chat",
            Color::Blue,
        ),
        help_row("  ↑/↓          ", "Scroll through plan tasks", Color::Blue),
        help_row("  Page Up/Down ", "Scroll plan tasks faster", Color::Blue),
    ]);
    lines
}

fn help_features() -> Vec<Line<'static>> {
    let mut lines =
        help_section_header("╭─ FEATURES ────────────────────────────────────────────────╮")
            .to_vec();
    lines.extend([
        feature_row(
            "Markdown Rendering",
            " - Rich text with headings, lists, code",
        ),
        feature_row("Syntax Highlighting", " - 100+ languages supported"),
        feature_row("Multi-line Input", " - Write long messages with ease"),
        feature_row("Session Management", " - Persistent conversation history"),
        feature_row(
            "Streaming Responses",
            " - See responses as they're generated",
        ),
        feature_row("Token & Cost Tracking", " - Monitor usage in real-time"),
        feature_row("Plan Mode", " - Structured task planning with approval"),
    ]);
    lines
}

/// "About" section: version, author, and tagline that used to live on the
/// startup splash screen (removed - it just delayed getting to the chat).
fn help_about() -> Vec<Line<'static>> {
    let mut lines =
        help_section_header("╭─ ABOUT ───────────────────────────────────────────────────╮")
            .to_vec();
    lines.extend([
        Line::from(vec![
            Span::styled("  🥐 Crustly ", Style::default().fg(Color::White)),
            Span::styled(
                format!("v{}", env!("CARGO_PKG_VERSION")),
                Style::default()
                    .fg(Color::Rgb(184, 134, 11))
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("  Author: ", Style::default().fg(Color::DarkGray)),
            Span::styled("Jeremy JEANNE", Style::default().fg(Color::White)),
        ]),
        Line::from(vec![Span::styled(
            "  High-performance terminal AI assistant",
            Style::default()
                .fg(Color::DarkGray)
                .add_modifier(Modifier::ITALIC),
        )]),
    ]);
    lines
}

fn help_footer() -> Vec<Line<'static>> {
    vec![
        Line::from(""),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                "                    Press ",
                Style::default().fg(Color::DarkGray),
            ),
            Span::styled(
                "Esc",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                " to return to chat, ↑/↓ or Page Up/Down to scroll",
                Style::default().fg(Color::DarkGray),
            ),
        ]),
    ]
}

/// Render the help screen
pub(super) fn render_help(f: &mut Frame, app: &App, area: Rect) {
    let mut help_text = vec![
        Line::from(vec![
            Span::styled("🥐 ", Style::default().fg(Color::Rgb(218, 165, 32))),
            Span::styled(
                "Crustly Help",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
            ),
        ]),
        Line::from(""),
    ];
    help_text.extend(help_global_commands());
    help_text.extend(help_chat_mode(app));
    help_text.extend(help_session_list());
    help_text.extend(help_plan_mode());
    help_text.extend(help_features());
    help_text.extend(help_about());
    help_text.extend(help_footer());

    // Taller than most terminals: scroll with ↑/↓ and Page Up/Down, never
    // past the last row.
    let visible = area.height.saturating_sub(2) as usize;
    let max_scroll = help_text.len().saturating_sub(visible);
    app.help_max_scroll.set(max_scroll);
    let scroll = app.help_scroll.min(max_scroll).min(u16::MAX as usize) as u16;

    let help = Paragraph::new(help_text)
        .scroll((scroll, 0))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(Span::styled(
                    " 📚 Help & Commands ",
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ))
                .border_style(Style::default().fg(Color::Cyan)),
        )
        .alignment(Alignment::Left);

    f.render_widget(help, area);
}

#[cfg(test)]
mod tests {
    use crate::tui::events::AppMode;
    use crate::tui::render::tests::{render_to_string, test_app};

    #[tokio::test]
    async fn help_screen_lists_commands_from_every_section() {
        let mut app = test_app().await;
        app.mode = AppMode::Help;

        let screen = render_to_string(&app, 100, 100);
        // GLOBAL COMMANDS
        assert!(screen.contains("Ctrl+C"));
        assert!(screen.contains("press twice to quit"));
        // CHAT MODE (non-kitty terminal falls back to Alt+Enter)
        assert!(screen.contains("Alt+Enter"));
        assert!(screen.contains("New line in message"));
        // SESSION LIST
        assert!(screen.contains("Navigate through sessions"));
        // PLAN MODE
        assert!(screen.contains("Approve plan and start execution"));
        // FEATURES
        assert!(screen.contains("Syntax Highlighting"));
        // Footer
        assert!(screen.contains("to return to chat"));
    }

    #[tokio::test]
    async fn help_screen_shows_shift_enter_when_kitty_protocol_active() {
        let mut app = test_app().await;
        app.mode = AppMode::Help;
        app.kitty_keyboard_protocol_active = true;

        let screen = render_to_string(&app, 100, 100);
        assert!(screen.contains("Shift+Enter"));
    }
}
