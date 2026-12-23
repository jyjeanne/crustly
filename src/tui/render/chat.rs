//! The chat transcript: messages, the live reply, the activity indicator.

use super::welcome::render_welcome;
use crate::tui::app::{App, DisplayMessage};
use crate::tui::components::ferris;
use crate::tui::markdown::{parse_markdown, parse_plain_text};
use crate::tui::transcript::{ChatView, LiveReply, Rendered, TranscriptBlock};
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
    Frame,
};
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use uuid::Uuid;

/// A fingerprint of everything a message's rendering depends on.
fn render_key(msg: &DisplayMessage, model_name: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    msg.role.hash(&mut hasher);
    msg.content.hash(&mut hasher);
    msg.earlier.hash(&mut hasher);
    msg.thinking_text.hash(&mut hasher);
    msg.thinking_expanded.hash(&mut hasher);
    msg.timestamp.hash(&mut hasher);
    msg.token_count.hash(&mut hasher);
    msg.tokens_per_second.map(f64::to_bits).hash(&mut hasher);
    model_name.hash(&mut hasher);
    hasher.finish()
}

/// Banner shown above the chat log while a plan is awaiting approval.
fn render_pending_plan_banner(app: &App) -> Vec<Line<'static>> {
    let Some(ref plan) = app.current_plan else {
        return Vec::new();
    };
    if !matches!(plan.status, crate::plan::PlanStatus::PendingApproval) {
        return Vec::new();
    }

    vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  ⚠️  ", Style::default().fg(Color::Yellow)),
            Span::styled(
                "Plan Pending Approval",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("  ", Style::default()),
            Span::styled("Press ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                "Ctrl+P",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                " to review the plan, or switch to Plan Mode to approve/reject.",
                Style::default().fg(Color::DarkGray),
            ),
        ]),
        Line::from(Span::styled(
            "  ─".repeat(30),
            Style::default().fg(Color::Yellow),
        )),
        Line::from(""),
    ]
}

/// The runtime performance footer (currently Ollama only) shown under a
/// message, when the provider actually reported timing metrics.
fn render_perf_footer(msg: &crate::tui::app::DisplayMessage) -> Option<Line<'static>> {
    let perf = msg.perf_metrics.as_ref()?;

    let mut spans = vec![Span::styled("  ⏱ ", Style::default().fg(Color::DarkGray))];
    if let Some(eval_ms) = perf.eval_duration_ms {
        spans.push(Span::styled(
            format!("{}ms generation", eval_ms),
            Style::default().fg(Color::DarkGray),
        ));
    }
    if let Some(tps) = msg.tokens_per_second {
        spans.push(Span::styled(
            format!(" · {:.0} tok/s", tps),
            Style::default().fg(Color::DarkGray),
        ));
    }
    if let Some(prefill) = perf.prompt_tokens_per_second() {
        spans.push(Span::styled(
            format!(" · prefill {prefill:.0} tok/s"),
            Style::default().fg(Color::DarkGray),
        ));
    }
    if let Some(cached) = perf.cached_prompt_tokens.filter(|n| *n > 0) {
        spans.push(Span::styled(
            format!(" · {cached} cached"),
            Style::default().fg(Color::DarkGray),
        ));
    }
    match perf.model_was_loaded {
        Some(false) => {
            let load_ms = perf.load_duration_ms.unwrap_or(0);
            spans.push(Span::styled(
                format!(" · 🧊 cold start (model loaded in {}ms)", load_ms),
                Style::default().fg(Color::DarkGray),
            ));
        }
        Some(true) => {
            spans.push(Span::styled(
                " · 🔥 warm",
                Style::default().fg(Color::DarkGray),
            ));
        }
        None => {}
    }
    Some(Line::from(spans))
}

/// Render the collapsed/expanded "thinking" block for a message, if present.
fn render_thinking_block(msg: &crate::tui::app::DisplayMessage) -> Vec<Line<'static>> {
    let Some(ref thinking) = msg.thinking_text else {
        return Vec::new();
    };

    if !msg.thinking_expanded {
        return vec![Line::from(vec![
            Span::styled(
                "[Thinking ▸] ",
                Style::default()
                    .fg(Color::Magenta)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("(Alt+T to expand)", Style::default().fg(Color::DarkGray)),
        ])];
    }

    let mut lines = vec![Line::from(vec![
        Span::styled(
            "[Thinking ▾] ",
            Style::default()
                .fg(Color::Magenta)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("(Alt+T to collapse)", Style::default().fg(Color::DarkGray)),
    ])];
    for thinking_line in thinking.lines() {
        lines.push(Line::from(vec![
            Span::styled("  │ ", Style::default().fg(Color::Magenta)),
            Span::styled(thinking_line.to_string(), Style::default().fg(Color::Gray)),
        ]));
    }
    lines
}

/// Render one full message: role/timestamp header, thinking block, body, perf
/// footer, and the trailing separator. Also returns how many lines are above
/// the body.
fn render_message_lines(
    msg: &crate::tui::app::DisplayMessage,
    model_name: &str,
) -> (Vec<Line<'static>>, usize) {
    // Timestamps are stored in UTC; show them in the user's local timezone so
    // the clock in the transcript matches the wall clock on their machine.
    let timestamp = msg
        .timestamp
        .with_timezone(&chrono::Local)
        .format("%H:%M:%S");
    let (role_text, role_style, prefix) = if msg.role == "user" {
        (
            "You".to_string(),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
            "  ",
        )
    } else {
        (
            format!("🤖 {}", model_name),
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
            "",
        )
    };

    let mut lines = vec![Line::from(vec![
        Span::styled(prefix, Style::default()),
        Span::styled(role_text, role_style),
        Span::styled(
            format!(" ({})", timestamp),
            Style::default().fg(Color::DarkGray),
        ),
    ])];

    lines.extend(render_thinking_block(msg));
    let head = lines.len();
    for block in &msg.earlier {
        lines.extend(render_block(block));
        lines.push(Line::from(""));
    }

    // Assistant replies are markdown and are rendered as such. The user's own
    // message is not - it is literal text, and parsing it as CommonMark eats
    // the backslashes out of any Windows path they typed or pasted.
    if msg.role == "user" {
        lines.extend(parse_plain_text(&msg.content));
    } else {
        lines.extend(parse_markdown(&msg.content));
    };

    lines.extend(render_perf_footer(msg));

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "─".repeat(60),
        Style::default().fg(Color::DarkGray),
    )));
    lines.push(Line::from(""));

    (lines, head)
}

fn render_block(block: &TranscriptBlock) -> Vec<Line<'static>> {
    match block {
        TranscriptBlock::Text(text) => parse_markdown(text),
    }
}

/// The in-progress assistant reply, streamed token-by-token.
fn render_live_reply(reply: &LiveReply, model_name: &str) -> Vec<Line<'static>> {
    let mut lines = vec![Line::from(vec![
        Span::styled(
            format!("🤖 {} ", model_name),
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("[streaming]", Style::default().fg(Color::DarkGray)),
    ])];
    for (i, block) in reply.blocks.iter().enumerate() {
        if i > 0 {
            lines.push(Line::from(""));
        }
        lines.extend(render_block(block));
    }
    lines
}

/// `95s` -> `"1m 35s"`, `12s` -> `"12s"`.
pub(super) fn format_elapsed(elapsed: std::time::Duration) -> String {
    let secs = elapsed.as_secs();
    if secs < 60 {
        format!("{secs}s")
    } else {
        format!("{}m {:02}s", secs / 60, secs % 60)
    }
}

/// Ferris at work, with a spinner and how long the request has run, shown
/// while waiting for the first streamed token.
fn render_processing_indicator(app: &App, model_name: &str) -> Vec<Line<'static>> {
    if !app.is_processing || app.live_reply.as_ref().is_some_and(|r| !r.is_blank()) {
        return Vec::new();
    }
    let asks = app.approvals.front().is_some_and(|request| {
        app.current_session.as_ref().map(|s| s.id) == Some(request.requester.session_id)
    });

    let spinner_frames = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
    let frame = spinner_frames[app.animation_frame % spinner_frames.len()];
    let elapsed = app
        .processing_elapsed()
        .map(|d| format!(" {}", format_elapsed(d)))
        .unwrap_or_default();

    let mut lines = vec![Line::from("")];
    // Still while the user has something to read.
    let (tick, mood) = if asks {
        (3, ferris::Mood::Asking)
    } else {
        (app.animation_frame, ferris::Mood::Working)
    };
    lines.extend(ferris::walking_lines(tick, 36, mood));
    lines.push(Line::from(vec![
        Span::styled(
            format!("{} ", frame),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            if asks {
                "Waiting for your permission".to_string()
            } else {
                format!("{model_name} is thinking...")
            },
            Style::default().fg(Color::Yellow),
        ),
        Span::styled(
            if asks {
                elapsed
            } else {
                format!("{elapsed} · Esc to cancel")
            },
            Style::default().fg(Color::DarkGray),
        ),
    ]));
    lines
}

/// The chat panel's border, with a reminder of how to get back to the
/// newest output while scrolled up.
pub(super) fn chat_block(scrolled_up: bool, unseen: bool) -> Block<'static> {
    let title = if scrolled_up {
        " 💬 Chat · scrolled up, Ctrl+End for the newest "
    } else {
        " 💬 Chat "
    };
    let below = if scrolled_up && unseen {
        " ↓ new output "
    } else {
        ""
    };
    Block::default()
        .title_bottom(Span::styled(below, Style::default().fg(Color::Yellow)))
        .borders(Borders::ALL)
        .title(Span::styled(
            title,
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ))
        .border_style(Style::default().fg(Color::Cyan))
}

/// Render the chat messages
pub(super) fn render_chat(f: &mut Frame, app: &App, area: Rect) {
    let live = app.live_reply.as_ref().filter(|reply| !reply.is_blank());
    let banner = render_pending_plan_banner(app);
    if app.messages.is_empty() && !app.is_processing && live.is_none() && banner.is_empty() {
        render_welcome(f, app, area);
        return;
    }

    // Get the model name from the current session
    let model_name = app
        .current_session
        .as_ref()
        .and_then(|s| s.model.as_deref())
        .unwrap_or("AI");

    app.message_lines.retain(&app.messages);

    // Rows are counted after wrapping, and only the lines on screen are
    // given to the paragraph: a long session costs no more than a short one.
    let width = area.width.saturating_sub(2);
    let height = area.height.saturating_sub(2) as usize;
    let mut entries: Vec<(Uuid, Arc<Rendered>)> = Vec::new();
    if !banner.is_empty() {
        entries.push((Uuid::nil(), Rendered::new(banner, 0, width)));
    }
    for msg in &app.messages {
        let rendered = app
            .message_lines
            .get(msg.id, render_key(msg, model_name), width, || {
                render_message_lines(msg, model_name)
            });
        entries.push((msg.id, rendered));
    }
    if let Some(reply) = live {
        let lines = render_live_reply(reply, model_name);
        entries.push((reply.id, Rendered::new(lines, 1, width)));
    }
    let indicator = render_processing_indicator(app, model_name);
    if !indicator.is_empty() {
        entries.push((Uuid::max(), Rendered::new(indicator, 0, width)));
    }

    let view = ChatView::new(entries, height, app.scroll);
    let (lines, skip) = view.visible();
    let chat = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .scroll((skip, 0))
        .block(chat_block(!view.following, app.unseen_output));
    f.render_widget(chat, area);
    app.chat_view.replace(view);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::app::DisplayMessage;
    use crate::tui::events::AppMode;
    use crate::tui::render::tests::{assistant_message, line_text, render_to_string, test_app};
    use crate::tui::transcript::LiveReply;

    /// Regression: message timestamps are stored in UTC but were formatted
    /// with `%H:%M:%S` directly, so the transcript showed UTC clock time - two
    /// hours off from the user's wall clock in a UTC+2 zone. The header must
    /// render the timestamp in the local timezone.
    #[test]
    fn message_header_timestamp_is_shown_in_local_time() {
        // A fixed UTC instant. What the header must show is this instant
        // converted to whatever local zone the test host is in - computed the
        // same way, so the assertion holds in every timezone (including UTC,
        // where local == UTC and the test still passes).
        let utc = chrono::DateTime::parse_from_rfc3339("2026-07-19T13:07:04Z")
            .unwrap()
            .with_timezone(&chrono::Utc);
        let expected_local = utc
            .with_timezone(&chrono::Local)
            .format("%H:%M:%S")
            .to_string();

        let msg = DisplayMessage {
            id: uuid::Uuid::new_v4(),
            role: "assistant".to_string(),
            content: "hi".to_string(),
            earlier: Vec::new(),
            stored_id: None,
            thinking_text: None,
            thinking_expanded: false,
            timestamp: utc,
            token_count: None,
            cost: None,
            provider_name: Some("ollama".to_string()),
            perf_metrics: None,
            tokens_per_second: None,
        };

        let header = line_text(&render_message_lines(&msg, "ollama:model").0[0]);
        assert!(
            header.contains(&expected_local),
            "header should show local time {expected_local}, got: {header}"
        );

        // If the host is NOT in UTC, the raw UTC clock string must be absent -
        // proving the conversion actually happened rather than coincidentally
        // matching. In UTC hosts local == UTC, so this check is skipped.
        let utc_str = utc.format("%H:%M:%S").to_string();
        if utc_str != expected_local {
            assert!(
                !header.contains(&utc_str),
                "header must not show the raw UTC time {utc_str} when local differs, got: {header}"
            );
        }
    }

    #[tokio::test]
    async fn chat_shows_pending_plan_banner_only_while_awaiting_approval() {
        let mut app = test_app().await;
        app.mode = AppMode::Chat;
        let mut plan = crate::plan::PlanDocument::new(
            uuid::Uuid::new_v4(),
            "Add login page".to_string(),
            "".to_string(),
        );
        plan.status = crate::plan::PlanStatus::PendingApproval;
        app.current_plan = Some(plan);

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("Plan Pending Approval"));

        app.current_plan.as_mut().unwrap().status = crate::plan::PlanStatus::Approved;
        let screen = render_to_string(&app, 100, 20);
        assert!(!screen.contains("Plan Pending Approval"));
    }

    #[tokio::test]
    async fn chat_message_thinking_block_toggles_between_collapsed_and_expanded() {
        let mut app = test_app().await;
        app.mode = AppMode::Chat;
        app.messages.push(DisplayMessage {
            id: uuid::Uuid::new_v4(),
            role: "assistant".to_string(),
            content: "answer".to_string(),
            earlier: Vec::new(),
            stored_id: None,
            thinking_text: Some("step one\nstep two".to_string()),
            thinking_expanded: false,
            timestamp: chrono::Utc::now(),
            token_count: None,
            cost: None,
            provider_name: None,
            perf_metrics: None,
            tokens_per_second: None,
        });

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("Alt+T to expand"));
        assert!(!screen.contains("step one"));

        app.messages[0].thinking_expanded = true;
        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("Alt+T to collapse"));
        assert!(screen.contains("step one"));
        assert!(screen.contains("step two"));
    }

    #[tokio::test]
    async fn chat_message_perf_footer_reports_cold_and_warm_starts() {
        use crate::llm::provider::PerfMetrics;

        let mut app = test_app().await;
        app.mode = AppMode::Chat;
        app.messages.push(DisplayMessage {
            id: uuid::Uuid::new_v4(),
            role: "assistant".to_string(),
            content: "hi".to_string(),
            earlier: Vec::new(),
            stored_id: None,
            thinking_text: None,
            thinking_expanded: false,
            timestamp: chrono::Utc::now(),
            token_count: None,
            cost: None,
            provider_name: None,
            perf_metrics: Some(PerfMetrics {
                load_duration_ms: Some(250),
                prompt_eval_duration_ms: None,
                eval_duration_ms: Some(500),
                total_duration_ms: None,
                model_was_loaded: Some(false),
                ..Default::default()
            }),
            tokens_per_second: Some(12.0),
        });

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("500ms generation"));
        assert!(screen.contains("12 tok/s"));
        assert!(screen.contains("cold start (model loaded in 250ms)"));
    }

    #[tokio::test]
    async fn chat_shows_streaming_response_and_processing_indicator() {
        let mut app = test_app().await;
        app.mode = AppMode::Chat;

        app.is_processing = true;
        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("is thinking..."));

        let mut reply = LiveReply::default();
        reply.push(crate::llm::agent::AgentEvent::Text(
            "partial reply".to_string(),
        ));
        app.live_reply = Some(reply);
        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("[streaming]"));
        assert!(screen.contains("partial reply"));
        // The spinner only shows up before the first token arrives.
        assert!(!screen.contains("is thinking..."));
    }

    #[tokio::test]
    async fn chat_follows_the_end_of_a_reply_whose_paragraphs_wrap() {
        let mut app = test_app().await;
        app.mode = AppMode::Chat;
        // Each paragraph is one line that wraps to several rows at 40 columns;
        // counting lines instead of rows left the last one below the edge.
        let paragraph = "word ".repeat(40);
        app.messages.push(assistant_message(&format!(
            "{paragraph}\n\n{paragraph}\n\n{paragraph}\n\nTHE-END"
        )));

        let screen = render_to_string(&app, 40, 24);
        assert!(screen.contains("THE-END"), "{screen}");
    }

    #[tokio::test]
    async fn scrolling_up_hides_the_end_and_says_how_to_return() {
        let mut app = test_app().await;
        app.mode = AppMode::Chat;
        let body: Vec<String> = (0..60).map(|i| format!("line {i}")).collect();
        app.messages.push(assistant_message(&format!(
            "{}\n\nTHE-END",
            body.join("\n\n")
        )));

        let screen = render_to_string(&app, 60, 24);
        assert!(screen.contains("THE-END"));
        assert!(!screen.contains("Ctrl+End for the newest"));

        for _ in 0..3 {
            app.scroll_page_up();
            render_to_string(&app, 60, 24);
        }
        let screen = render_to_string(&app, 60, 24);
        assert!(!screen.contains("THE-END"));
        assert!(screen.contains("Ctrl+End for the newest"));
    }

    #[tokio::test]
    async fn ferris_works_while_the_model_thinks() {
        let mut app = test_app().await;
        app.mode = AppMode::Chat;
        app.messages.push(assistant_message("earlier answer"));
        app.is_processing = true;

        let screen = render_to_string(&app, 100, 30);
        assert!(screen.contains('▀'));
        assert!(screen.contains("Esc to cancel"));
    }

    #[test]
    fn elapsed_time_reads_naturally() {
        use std::time::Duration;
        assert_eq!(format_elapsed(Duration::from_secs(12)), "12s");
        assert_eq!(format_elapsed(Duration::from_secs(95)), "1m 35s");
    }
}
