//! The Model Info panel.

use super::header::{context_usage_color, provider_icon};
use crate::tui::app::App;
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
    Frame,
};

/// Render the Model Info panel (Ctrl+O): active provider/model, context
/// window, and the last response's performance metrics, if any.
pub(super) fn render_model_info(f: &mut Frame, app: &App, area: Rect) {
    let mut lines: Vec<Line> = Vec::new();

    lines.push(Line::from(vec![
        Span::styled("Provider: ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            format!(
                "{} {}",
                provider_icon(app.provider_name()),
                app.provider_name()
            ),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
    ]));
    lines.push(Line::from(vec![
        Span::styled("Model:    ", Style::default().fg(Color::DarkGray)),
        Span::styled(app.provider_model(), Style::default().fg(Color::White)),
    ]));
    let context_window = app
        .provider_context_window()
        .map(|n| format!("{n} tokens"))
        .unwrap_or_else(|| "unknown".to_string());
    lines.push(Line::from(vec![
        Span::styled("Context:  ", Style::default().fg(Color::DarkGray)),
        Span::styled(context_window, Style::default().fg(Color::White)),
    ]));
    if let Some(usage) = app.context_usage() {
        lines.push(Line::from(vec![
            Span::styled("Tools:    ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!(
                    "{} profile, {} tools",
                    if usage.core_tools_only {
                        "core"
                    } else {
                        "full"
                    },
                    usage.tool_count
                ),
                Style::default().fg(Color::White),
            ),
        ]));
        lines.push(Line::from(vec![
            Span::styled("Overhead: ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                format!(
                    "{} tokens per request (system prompt + tool schemas), {} used last",
                    usage.fixed_overhead, usage.used
                ),
                Style::default().fg(context_usage_color(&usage)),
            ),
        ]));
    }

    if let Some(details) = &app.model_details {
        lines.push(Line::from(vec![
            Span::styled("GPU:      ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                if details.n_gpu_layers > 0 {
                    format!("{} layers offloaded", details.n_gpu_layers)
                } else {
                    "CPU only".to_string()
                },
                Style::default().fg(Color::White),
            ),
        ]));
        lines.push(Line::from(vec![
            Span::styled("Quant:    ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                details
                    .quantization_hint
                    .clone()
                    .unwrap_or_else(|| "unknown".to_string()),
                Style::default().fg(Color::White),
            ),
        ]));
        if let Some(native_ctx) = details.context_length {
            lines.push(Line::from(vec![
                Span::styled("Nat. ctx: ", Style::default().fg(Color::DarkGray)),
                Span::styled(
                    format!("{native_ctx} tokens"),
                    Style::default().fg(Color::White),
                ),
            ]));
        }
        lines.push(Line::from(vec![
            Span::styled("Chat tmpl:", Style::default().fg(Color::DarkGray)),
            Span::styled(
                if details.has_chat_template {
                    " yes"
                } else {
                    " no"
                },
                Style::default().fg(Color::White),
            ),
        ]));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Last response performance",
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    )));

    // Look up the last assistant message once and reuse it, rather than
    // scanning app.messages twice (once for perf_metrics, once for
    // tokens_per_second) on every render.
    let last_msg = app.last_assistant_message();
    match last_msg.and_then(|m| m.perf_metrics.as_ref()) {
        Some(perf) => {
            // Matches the `{ms}ms` (no space) convention used by the
            // per-message performance footer in render_chat.
            let ms = |v: Option<u64>| {
                v.map(|ms| format!("{ms}ms"))
                    .unwrap_or_else(|| "n/a".to_string())
            };
            let start = match perf.model_was_loaded {
                Some(true) => " · 🔥 warm start",
                Some(false) => " · 🧊 cold start",
                None => "",
            };
            lines.push(Line::from(format!(
                "  Load: {}{}",
                ms(perf.load_duration_ms),
                start
            )));
            let mut prefill_detail = Vec::new();
            if let Some(n) = perf.prompt_eval_count {
                prefill_detail.push(format!("{n} tokens"));
            }
            if let Some(tps) = perf.prompt_tokens_per_second() {
                prefill_detail.push(format!("{tps:.0} tok/s"));
            }
            if let Some(cached) = perf.cached_prompt_tokens {
                prefill_detail.push(format!("{cached} cached"));
            }
            lines.push(Line::from(if prefill_detail.is_empty() {
                format!("  Prefill: {}", ms(perf.prompt_eval_duration_ms))
            } else {
                format!(
                    "  Prefill: {} ({})",
                    ms(perf.prompt_eval_duration_ms),
                    prefill_detail.join(", ")
                )
            }));
            if let Some(first) = perf.time_to_first_token_ms() {
                lines.push(Line::from(format!(
                    "  First token: {first}ms (server side)"
                )));
            }
            lines.push(Line::from(format!(
                "  Generation: {}",
                ms(perf.eval_duration_ms)
            )));
            lines.push(Line::from(format!(
                "  Total: {}",
                ms(perf.total_duration_ms)
            )));
            if let Some(tps) = last_msg.and_then(|m| m.tokens_per_second) {
                // Matches the integer-precision convention used by the
                // header and per-message footer for tokens/sec.
                lines.push(Line::from(format!("  Throughput: {tps:.0} tok/s")));
            }
        }
        None => {
            lines.push(Line::from(Span::styled(
                "  No performance metrics yet — send a message to see stats.",
                Style::default().fg(Color::DarkGray),
            )));
        }
    }

    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled(
            "[Esc]",
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Close", Style::default().fg(Color::White)),
    ]));

    let widget = Paragraph::new(lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Cyan))
                .title(Span::styled(
                    " Model Info ",
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                )),
        )
        .wrap(Wrap { trim: false });

    f.render_widget(widget, area);
}

#[cfg(test)]
mod tests {
    use crate::tui::app::DisplayMessage;
    use crate::tui::events::AppMode;
    use crate::tui::render::tests::{render_to_string, test_app};

    #[tokio::test]
    async fn model_info_panel_shows_provider_model_and_context_window() {
        let mut app = test_app().await;
        app.mode = AppMode::ModelInfo;

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("dummy"));
        assert!(screen.contains("dummy-model"));
        assert!(screen.contains("4096 tokens"));
        assert!(screen.contains("No performance metrics yet"));
    }

    #[tokio::test]
    async fn model_info_panel_shows_last_response_perf_metrics() {
        use crate::llm::provider::PerfMetrics;

        let mut app = test_app().await;
        app.mode = AppMode::ModelInfo;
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
            provider_name: Some("dummy".to_string()),
            perf_metrics: Some(PerfMetrics {
                load_duration_ms: Some(120),
                prompt_eval_duration_ms: Some(45),
                eval_duration_ms: Some(900),
                total_duration_ms: Some(1065),
                model_was_loaded: Some(true),
                ..Default::default()
            }),
            tokens_per_second: Some(43.0),
        });

        // Taller terminal than the other tests: the panel has enough lines
        // (provider/model/context + 5 perf metric rows) that a 20-row
        // frame clips the bottom of the content area.
        let screen = render_to_string(&app, 100, 30);
        assert!(screen.contains("120ms"));
        assert!(screen.contains("warm start"));
        assert!(screen.contains("45ms"));
        assert!(screen.contains("900ms"));
        assert!(screen.contains("1065ms"));
        assert!(screen.contains("43 tok/s"));
    }

    #[tokio::test]
    async fn prefill_speed_and_cached_tokens_are_shown_when_reported() {
        use crate::llm::provider::PerfMetrics;

        let perf = PerfMetrics {
            prompt_eval_duration_ms: Some(250),
            eval_duration_ms: Some(1_000),
            prompt_eval_count: Some(500),
            cached_prompt_tokens: Some(1_024),
            ..Default::default()
        };
        let message = |perf: PerfMetrics| DisplayMessage {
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
            provider_name: Some("strata".to_string()),
            perf_metrics: Some(perf),
            tokens_per_second: Some(40.0),
        };

        let mut app = test_app().await;
        app.messages.push(message(perf.clone()));
        let screen = render_to_string(&app, 120, 20);
        assert!(screen.contains("prefill 2000 tok/s"), "{screen}");
        assert!(screen.contains("1024 cached"), "{screen}");

        app.mode = AppMode::ModelInfo;
        let screen = render_to_string(&app, 120, 30);
        assert!(
            screen.contains("Prefill: 250ms (500 tokens, 2000 tok/s, 1024 cached)"),
            "{screen}"
        );
        assert!(
            screen.contains("First token: 250ms (server side)"),
            "{screen}"
        );

        // Without a prompt count nothing is guessed.
        let mut app = test_app().await;
        app.messages.push(message(PerfMetrics {
            prompt_eval_duration_ms: Some(250),
            ..Default::default()
        }));
        let screen = render_to_string(&app, 120, 20);
        assert!(!screen.contains("prefill"), "{screen}");
    }
}
