//! The Model info screen: the context first, then the model and its last
//! answer. What the engine does not measure is left out.

use super::header::{context_color, short_count};
use crate::tui::app::App;
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
    Frame,
};

/// The window, split between what every request carries, the messages and
/// what is left.
fn context(app: &App, width: usize) -> Vec<Line<'static>> {
    let t = &app.theme;
    let Some(usage) = app.context_usage() else {
        return Vec::new();
    };
    let messages = usage.used.saturating_sub(usage.fixed_overhead);
    let free = usage.window.saturating_sub(usage.used);
    let columns = width.clamp(10, 60);
    let part = |tokens: u32| {
        let part = f64::from(tokens) / f64::from(usage.window.max(1));
        // Little is not nothing.
        ((part * columns as f64).round() as usize).clamp(usize::from(tokens > 0), columns)
    };
    let fixed = part(usage.fixed_overhead);
    let said = part(messages).min(columns - fixed);
    let percent = 100.0 * f64::from(usage.used) / f64::from(usage.window.max(1));
    let profile = if usage.core_tools_only {
        "core"
    } else {
        "full"
    };
    let legend = |mark: &'static str, color, what: String| {
        Line::from(vec![
            Span::styled(mark, t.fg(color)),
            Span::styled(what, t.text()),
        ])
    };
    vec![
        Line::from(vec![
            Span::styled("Context  ", t.bold(t.accent_soft)),
            Span::styled(
                format!(
                    "{} of {} tokens, {percent:.0}%",
                    short_count(usage.used.into()),
                    short_count(usage.window.into())
                ),
                t.fg(context_color(t, &usage)),
            ),
        ]),
        Line::from(vec![
            Span::styled("█".repeat(fixed), t.fg(t.accent_soft)),
            Span::styled("▓".repeat(said), t.fg(t.accent)),
            Span::styled("░".repeat(columns - fixed - said), t.muted()),
        ]),
        legend(
            "█ ",
            t.accent_soft,
            format!(
                "{} fixed: instructions and {} tools ({profile} profile)",
                short_count(usage.fixed_overhead.into()),
                usage.tool_count
            ),
        ),
        legend(
            "▓ ",
            t.accent,
            match usage.image_tokens {
                0 => format!("{} messages", short_count(messages.into())),
                images => format!(
                    "{} messages, about {} of them images",
                    short_count(messages.into()),
                    short_count(images.into())
                ),
            },
        ),
        legend(
            "░ ",
            t.text_muted,
            format!("{} free", short_count(free.into())),
        ),
    ]
}

pub(super) fn render_model_info(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let row = |name: &str, value: String| {
        Line::from(vec![
            Span::styled(format!("{name:<14}"), t.muted()),
            Span::styled(value, t.text()),
        ])
    };
    let mut lines = context(app, area.width as usize);

    lines.push(Line::default());
    lines.push(Line::styled("Model", t.bold(t.accent_soft)));
    lines.push(row("Name", app.provider_model().to_string()));
    lines.push(row("Provider", app.provider_name().to_string()));
    if let Some(details) = &app.model_details {
        let gpu = match details.n_gpu_layers {
            0 => "none, CPU only".to_string(),
            n => format!("{n} layers"),
        };
        lines.push(row("On the GPU", gpu));
        if let Some(quantization) = &details.quantization_hint {
            lines.push(row("Quantization", quantization.clone()));
        }
        if let Some(trained) = details.context_length {
            lines.push(row("Trained for", format!("{trained} tokens")));
        }
        let template = if details.has_chat_template {
            "yes"
        } else {
            "no"
        };
        lines.push(row("Chat template", template.to_string()));
    }

    let message = app.last_assistant_message();
    if let Some((message, perf)) = message.and_then(|m| Some((m, m.perf_metrics.as_ref()?))) {
        lines.push(Line::default());
        lines.push(Line::styled("Last answer", t.bold(t.accent_soft)));
        let start = match perf.model_was_loaded {
            Some(true) => ", warm start",
            Some(false) => ", cold start",
            None => "",
        };
        let mut prefill = Vec::new();
        if let Some(n) = perf.prompt_eval_count {
            prefill.push(format!("{n} tokens"));
        }
        if let Some(speed) = perf.prompt_tokens_per_second() {
            prefill.push(format!("{speed:.0} tok/s"));
        }
        if let Some(cached) = perf.cached_prompt_tokens {
            prefill.push(format!("{cached} cached"));
        }
        let prefill = match prefill.is_empty() {
            true => String::new(),
            false => format!(" ({})", prefill.join(", ")),
        };
        for (name, time, more) in [
            ("Load", perf.load_duration_ms, start.to_string()),
            ("Prefill", perf.prompt_eval_duration_ms, prefill),
            (
                "First token",
                perf.time_to_first_token_ms(),
                " (server side)".to_string(),
            ),
            ("Generation", perf.eval_duration_ms, String::new()),
            ("Total", perf.total_duration_ms, String::new()),
        ] {
            if let Some(ms) = time {
                lines.push(row(name, format!("{ms}ms{more}")));
            }
        }
        if let Some(speed) = message.tokens_per_second {
            lines.push(row("Speed", format!("{speed:.0} tok/s")));
        }
    }
    if app.total_cost() > 0.0 {
        lines.push(Line::default());
        lines.push(row("Session cost", format!("${:.4}", app.total_cost())));
    }
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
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
        assert!(screen.contains("of 4.1k"));
        assert!(!screen.contains("n/a"));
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
            chat_mode: None,
            attachments: Vec::new(),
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
            chat_mode: None,
            attachments: Vec::new(),
        };

        let mut app = test_app().await;
        app.messages.push(message(perf.clone()));
        let screen = render_to_string(&app, 120, 20);
        assert!(screen.contains("prefill 2000 tok/s"), "{screen}");
        assert!(screen.contains("1024 cached"), "{screen}");

        app.mode = AppMode::ModelInfo;
        let screen = render_to_string(&app, 120, 30);
        assert!(
            screen.contains("250ms (500 tokens, 2000 tok/s, 1024 cached)"),
            "{screen}"
        );
        assert!(screen.contains("250ms (server side)"), "{screen}");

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
