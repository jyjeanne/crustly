//! The header: session, model, tokens, cost, context.

use crate::tui::app::App;
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
    Frame,
};

/// The last `max_chars` characters of `text`, after an ellipsis, or all of
/// it if it fits. Cuts on a character boundary: slicing bytes panicked on a
/// long path with an accented letter near the cut.
fn tail_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let keep = max_chars.saturating_sub(3);
    let start = text
        .char_indices()
        .rev()
        .nth(keep.saturating_sub(1))
        .map_or(0, |(i, _)| i);
    format!("...{}", &text[start..])
}

/// Purely cosmetic icon shown next to the provider name in the header.
/// Unknown provider names fall back to a generic robot.
pub(super) fn provider_icon(provider_name: &str) -> &'static str {
    match provider_name {
        "ollama" => "🦙",
        "llama-cpp" => "⚙️",
        "openai" => "🏠",
        "anthropic" => "🤖",
        "qwen" => "🌀",
        "azure" => "☁️",
        _ => "🤖",
    }
}

/// Render the header with session info
/// `7607` -> `"7.6k"`, `585` -> `"585"`: header-sized token counts.
fn short_token_count(tokens: u32) -> String {
    if tokens < 1000 {
        tokens.to_string()
    } else {
        format!("{:.1}k", tokens as f64 / 1000.0)
    }
}

/// Green while the context window has room, yellow past 70%, red past 90%
/// or when the fixed overhead alone leaves a model almost nothing.
pub(super) fn context_usage_color(usage: &crate::llm::agent::ContextUsage) -> Color {
    let fill = usage.used as f64 / usage.window.max(1) as f64;
    if fill >= 0.9 || usage.overhead_is_tight() {
        Color::Red
    } else if fill >= 0.7 {
        Color::Yellow
    } else {
        Color::Green
    }
}

pub(super) fn render_header(f: &mut Frame, app: &App, area: Rect) {
    let session_name = app
        .current_session
        .as_ref()
        .and_then(|s| s.title.as_deref())
        .unwrap_or("No Session");

    let model = app
        .current_session
        .as_ref()
        .and_then(|s| s.model.as_deref())
        .unwrap_or("unknown");
    let provider = app
        .current_session
        .as_ref()
        .and_then(|s| s.provider.as_deref());
    let tokens = app.total_tokens();
    let cost = app.total_cost();
    // Throughput of the most recent assistant reply, if the active provider
    // exposes it (currently only the native Ollama provider). Omitted
    // entirely (not shown as "0 tok/s") when unavailable.
    let tokens_per_second = app.messages.iter().rev().find_map(|m| m.tokens_per_second);

    // Format working directory - show relative or full path
    let working_dir = app.working_directory.to_string_lossy();
    let display_dir = tail_chars(&working_dir, 60);

    let mut header_spans = vec![
        Span::styled(" 📝 Session: ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            session_name,
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("  │  ", Style::default().fg(Color::DarkGray)),
        Span::styled("🤖 Model: ", Style::default().fg(Color::DarkGray)),
    ];
    if let Some(provider) = provider {
        header_spans.push(Span::styled(
            format!("{} ", provider_icon(provider)),
            Style::default().fg(Color::Green),
        ));
    }
    header_spans.push(Span::styled(model, Style::default().fg(Color::Green)));
    header_spans.extend([
        Span::styled("  │  ", Style::default().fg(Color::DarkGray)),
        Span::styled("💬 Tokens: ", Style::default().fg(Color::DarkGray)),
        Span::styled(tokens.to_string(), Style::default().fg(Color::Yellow)),
        Span::styled("  │  ", Style::default().fg(Color::DarkGray)),
        Span::styled("💰 Cost: $", Style::default().fg(Color::DarkGray)),
        Span::styled(format!("{:.4}", cost), Style::default().fg(Color::Magenta)),
    ]);
    if let Some(usage) = app.context_usage() {
        header_spans.extend([
            Span::styled("  │  ", Style::default().fg(Color::DarkGray)),
            Span::styled("🧠 Ctx: ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!(
                    "{}/{}",
                    short_token_count(usage.used),
                    short_token_count(usage.window)
                ),
                Style::default().fg(context_usage_color(&usage)),
            ),
        ]);
    }
    if let Some(tps) = tokens_per_second {
        header_spans.extend([
            Span::styled("  │  ", Style::default().fg(Color::DarkGray)),
            Span::styled("⚡ ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!("{:.0} tok/s", tps),
                Style::default().fg(Color::Cyan),
            ),
        ]);
    }

    let header_line1 = Line::from(header_spans);

    let header_line2 = Line::from(vec![
        Span::styled(
            " 📁 Working Directory: ",
            Style::default().fg(Color::DarkGray),
        ),
        Span::styled(
            display_dir,
            Style::default()
                .fg(Color::Blue)
                .add_modifier(Modifier::BOLD),
        ),
    ]);

    let header = Paragraph::new(vec![header_line1, header_line2]).block(
        Block::default()
            .borders(Borders::ALL)
            .title(Span::styled(
                " 🦀 Crustly AI Assistant ",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ))
            .border_style(Style::default().fg(Color::Cyan)),
    );

    f.render_widget(header, area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::app::DisplayMessage;
    use crate::tui::events::AppMode;
    use crate::tui::render::tests::{render_to_string, test_app};

    #[tokio::test]
    async fn header_shows_ollama_provider_badge_and_tokens_per_second() {
        let mut app = test_app().await;
        app.mode = AppMode::Chat;
        app.current_session = Some(crate::db::models::Session {
            id: uuid::Uuid::new_v4(),
            title: Some("Test session".to_string()),
            model: Some("qwen2.5-coder:7b".to_string()),
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
            archived_at: None,
            token_count: 0,
            total_cost: 0.0,
            provider: Some("ollama".to_string()),
        });
        app.messages.push(DisplayMessage {
            id: uuid::Uuid::new_v4(),
            role: "assistant".to_string(),
            content: "hi".to_string(),
            earlier: Vec::new(),
            stored_id: None,
            thinking_text: None,
            thinking_expanded: false,
            timestamp: chrono::Utc::now(),
            token_count: Some(30),
            cost: Some(0.0),
            provider_name: Some("ollama".to_string()),
            perf_metrics: None,
            tokens_per_second: Some(42.0),
        });

        // Wide terminal: the header is a single un-wrapped line, so it must
        // be wide enough to fit session/model/tokens/cost/tok-per-sec.
        let screen = render_to_string(&app, 160, 20);
        assert!(screen.contains("qwen2.5-coder:7b"));
        assert!(screen.contains("🦙"));
        assert!(screen.contains("42 tok/s"));
    }

    #[tokio::test]
    async fn header_omits_tokens_per_second_when_unavailable() {
        // Non-Ollama providers (or providers without perf metrics) must not
        // show a fabricated "0 tok/s".
        let mut app = test_app().await;
        app.mode = AppMode::Chat;
        let screen = render_to_string(&app, 100, 20);
        assert!(!screen.contains("tok/s"));
    }

    #[test]
    fn long_paths_are_cut_on_a_character_boundary() {
        let path = format!("C:\\Users\\jérémy\\{}\\été", "dossier".repeat(10));
        let short = tail_chars(&path, 60);
        assert!(short.starts_with("..."));
        assert_eq!(short.chars().count(), 60);
        assert!(short.ends_with("été"));
        assert_eq!(tail_chars("short", 60), "short");
    }

    #[tokio::test]
    async fn a_new_session_costs_zero_not_minus_zero() {
        let mut app = test_app().await;
        app.mode = AppMode::Chat;
        let screen = render_to_string(&app, 120, 20);
        assert!(screen.contains("Cost: $0.0000"), "{screen}");
    }
}
