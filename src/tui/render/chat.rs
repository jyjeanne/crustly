//! The chat transcript: messages and the live reply.

use super::tools::{log_line, tool_lines};
use super::welcome::render_welcome;
use crate::llm::agent::ChatMode;
use crate::plan::PlanStatus;
use crate::tui::app::{App, DisplayMessage};
use crate::tui::markdown::{parse_markdown, parse_plain_text};
use crate::tui::theme::Theme;
use crate::tui::transcript::{ChatView, LiveReply, Rendered, ToolLine, TranscriptBlock, BAR_WIDTH};
use ratatui::{
    layout::Rect,
    style::Style,
    text::{Line, Span},
    Frame,
};
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use uuid::Uuid;

/// A fingerprint of everything a message's rendering depends on.
fn render_key(msg: &DisplayMessage, app: &App) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    msg.role.hash(&mut hasher);
    msg.content.hash(&mut hasher);
    msg.earlier.hash(&mut hasher);
    msg.thinking_text.hash(&mut hasher);
    msg.thinking_expanded.hash(&mut hasher);
    msg.timestamp.hash(&mut hasher);
    msg.tokens_per_second.map(f64::to_bits).hash(&mut hasher);
    msg.chat_mode.map(ChatMode::as_str).hash(&mut hasher);
    for image in &msg.attachments {
        (image.id, image.missing).hash(&mut hasher);
    }
    app.theme.hash(&mut hasher);
    hasher.finish()
}

/// Shown under the last message while a plan waits for approval.
fn pending_plan(app: &App) -> Option<Vec<Line<'static>>> {
    let t = &app.theme;
    let plan = app.current_plan.as_ref()?;
    (plan.status == PlanStatus::PendingApproval).then(|| {
        vec![
            Line::styled("plan waiting for approval", t.bold(t.warning)),
            Line::from(vec![
                Span::styled(format!("{}  ", plan.title), t.text()),
                Span::styled("Ctrl+P reviews it", t.muted()),
            ]),
        ]
    })
}

/// How fast the answer came, when the provider measured it.
fn perf_footer(msg: &DisplayMessage, app: &App) -> Option<Line<'static>> {
    let perf = msg.perf_metrics.as_ref()?;
    let mut parts = Vec::new();
    if let Some(eval_ms) = perf.eval_duration_ms {
        parts.push(format!("{eval_ms}ms generation"));
    }
    if let Some(tps) = msg.tokens_per_second {
        parts.push(format!("{tps:.0} tok/s"));
    }
    if let Some(prefill) = perf.prompt_tokens_per_second() {
        parts.push(format!("prefill {prefill:.0} tok/s"));
    }
    if let Some(cached) = perf.cached_prompt_tokens.filter(|n| *n > 0) {
        parts.push(format!("{cached} cached"));
    }
    match perf.model_was_loaded {
        Some(false) => parts.push(format!(
            "cold start (model loaded in {}ms)",
            perf.load_duration_ms.unwrap_or(0)
        )),
        Some(true) => parts.push("warm".to_string()),
        None => {}
    }
    (!parts.is_empty()).then(|| Line::styled(parts.join(" · "), app.theme.muted()))
}

/// The thinking of a message, folded or not.
fn thinking_block(msg: &DisplayMessage, app: &App) -> Vec<Line<'static>> {
    let t = &app.theme;
    let Some(thinking) = &msg.thinking_text else {
        return Vec::new();
    };
    let (mark, hint) = if msg.thinking_expanded {
        ("▾", "Alt+T to collapse")
    } else {
        ("▸", "Alt+T to expand")
    };
    let mut lines = vec![Line::from(vec![
        Span::styled(format!("{mark} thinking  "), t.fg(t.accent_soft)),
        Span::styled(hint, t.muted()),
    ])];
    if msg.thinking_expanded {
        let thinking = thinking.lines();
        let style = Theme::verbatim(t.muted());
        lines.extend(thinking.map(|line| Line::styled(format!("  {line}"), style)));
    }
    lines
}

/// Who speaks, and the colour of their bar.
fn speaker(role: &str, app: &App) -> (&'static str, Style) {
    let t = &app.theme;
    match role {
        "user" => ("you", t.fg(t.user_bar)),
        "assistant" => ("crustly", t.fg(t.accent)),
        _ => ("note", t.muted()),
    }
}

/// Marks an answer given in Ask.
fn ask_label(app: &App, ask: bool) -> Span<'static> {
    let t = &app.theme;
    Span::styled(if ask { " · ask" } else { "" }, t.fg(t.accent_soft))
}

/// One message: who and when, thinking, text, measures. Also returns how many
/// lines are above the text.
fn message_lines(msg: &DisplayMessage, app: &App, width: usize) -> (Vec<Line<'static>>, usize) {
    let t = &app.theme;
    let (name, style) = speaker(&msg.role, app);
    let time = app.local(msg.timestamp).format("%H:%M");
    let mut lines = vec![Line::from(vec![
        Span::styled(name, style.add_modifier(ratatui::style::Modifier::BOLD)),
        ask_label(
            app,
            msg.role == "assistant" && msg.chat_mode == Some(ChatMode::Ask),
        ),
        Span::styled(format!("  {time}"), t.muted()),
    ])];
    lines.extend(thinking_block(msg, app));
    let head = lines.len();
    lines.extend(block_lines(&msg.earlier, app, width));
    if !msg.earlier.is_empty() && !msg.content.trim().is_empty() {
        lines.push(Line::default());
    }
    // The user's own message is literal text: as markdown it would lose the
    // backslashes of any Windows path in it.
    if msg.role == "user" {
        lines.extend(parse_plain_text(&msg.content));
    } else {
        let mut said = parse_markdown(&msg.content, t);
        if msg.role != "assistant" {
            // A note is the interface's own text.
            for span in said.iter_mut().flat_map(|line| &mut line.spans) {
                span.style = Theme::interface(span.style);
            }
        }
        lines.extend(said);
    }
    if !msg.attachments.is_empty() {
        if !msg.content.trim().is_empty() {
            lines.push(Line::default());
        }
        lines.extend(crate::tui::attachments::message_lines(t, &msg.attachments));
    }
    lines.extend(perf_footer(msg, app));
    (lines, head)
}

/// The parts of a reply, a blank row between texts and tools.
fn block_lines(blocks: &[TranscriptBlock], app: &App, width: usize) -> Vec<Line<'static>> {
    let is_tool = |block: &&TranscriptBlock| matches!(block, TranscriptBlock::Tool(_));
    let blocks: Vec<_> = blocks.iter().filter(|block| !block.is_blank()).collect();
    let mut lines = Vec::new();
    // Consecutive tools go together.
    for part in blocks.chunk_by(|a, b| is_tool(a) && is_tool(b)) {
        if !lines.is_empty() {
            lines.push(Line::default());
        }
        match part[0] {
            TranscriptBlock::Text(text) => lines.extend(parse_markdown(text, &app.theme)),
            TranscriptBlock::Log(log) => lines.push(log_line(log, app, width)),
            TranscriptBlock::Tool(_) => {
                let tools: Vec<&ToolLine> = part
                    .iter()
                    .filter_map(|block| match block {
                        TranscriptBlock::Tool(tool) => Some(tool),
                        _ => None,
                    })
                    .collect();
                lines.extend(tool_lines(&tools, app, width));
            }
        }
    }
    lines
}

/// The reply in progress.
fn live_lines(reply: &LiveReply, app: &App, width: usize) -> Vec<Line<'static>> {
    let t = &app.theme;
    let mut lines = vec![Line::from(vec![
        Span::styled("crustly", t.bold(t.accent)),
        ask_label(app, app.shown_mode().mode == ChatMode::Ask),
    ])];
    lines.extend(block_lines(&reply.blocks, app, width));
    lines
}

pub(super) fn render_chat(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let live = app.live_reply.as_ref().filter(|reply| !reply.is_blank());
    let plan = pending_plan(app);
    let checks = app.verify_progress();
    let nothing = live.is_none() && plan.is_none() && checks.is_empty();
    if app.messages.is_empty() && !app.is_processing && nothing {
        render_welcome(f, app, area);
        return;
    }
    app.message_lines.retain(&app.messages);

    // Only the rows on screen are drawn: a long session costs no more than a
    // short one.
    let width = area.width;
    let room = width.saturating_sub(BAR_WIDTH) as usize;
    let mut entries: Vec<(Uuid, Arc<Rendered>)> = Vec::new();
    for msg in &app.messages {
        let bar = speaker(&msg.role, app).1;
        let key = render_key(msg, app);
        let rendered = app
            .message_lines
            .get(msg.id, key, width, bar, || message_lines(msg, app, room));
        entries.push((msg.id, rendered));
    }
    if let Some(reply) = live {
        let lines = live_lines(reply, app, room);
        let rendered = Rendered::new(lines, 1, width, t.fg(t.accent));
        entries.push((reply.id, rendered));
    }
    if let Some(lines) = plan {
        let rendered = Rendered::new(lines, 0, width, t.fg(t.warning));
        entries.push((Uuid::nil(), rendered));
    }
    if !checks.is_empty() {
        let rendered = Rendered::new(checks, 0, width, t.fg(t.accent_soft));
        entries.push((Uuid::max(), rendered));
    }

    let view = ChatView::new(entries, area.height as usize, app.scroll);
    let buffer = f.buffer_mut();
    for (y, row) in (area.y..area.bottom()).zip(view.visible()) {
        buffer.set_line(area.x, y, &row, width);
    }
    if !view.following && app.unseen_output {
        let says = Line::styled(" ↓ new output ", t.bold(t.warning).bg(t.surface));
        let x = area.right().saturating_sub(says.width() as u16);
        buffer.set_line(x, area.bottom().saturating_sub(1), &says, width);
    }
    app.chat_view.replace(view);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::app::DisplayMessage;
    use crate::tui::events::AppMode;
    use crate::tui::render::tests::{assistant_message, line_text, render_to_string, test_app};
    use crate::tui::transcript::LiveReply;

    #[tokio::test]
    async fn times_are_shown_in_the_time_zone_of_the_app() {
        let mut app = test_app().await;
        let mut message = assistant_message("hi");
        message.timestamp = "2026-07-19T13:07:04Z".parse().unwrap();
        app.clock = Some((
            message.timestamp,
            chrono::FixedOffset::east_opt(7200).unwrap(),
        ));
        let header = line_text(&message_lines(&message, &app, 80).0[0]);
        assert_eq!(header, "crustly  15:07");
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
        assert!(screen.contains("plan waiting for approval"));

        app.current_plan.as_mut().unwrap().status = crate::plan::PlanStatus::Approved;
        let screen = render_to_string(&app, 100, 20);
        assert!(!screen.contains("plan waiting for approval"));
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
            chat_mode: None,
            attachments: Vec::new(),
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
            chat_mode: None,
            attachments: Vec::new(),
        });

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("500ms generation"));
        assert!(screen.contains("12 tok/s"));
        assert!(screen.contains("cold start (model loaded in 250ms)"));
    }

    #[tokio::test]
    async fn the_reply_shows_while_it_is_written() {
        let mut app = test_app().await;
        app.is_processing = true;
        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("thinking"), "{screen}");

        let mut reply = LiveReply::default();
        reply.push(crate::llm::agent::AgentEvent::Text("partial reply".into()));
        app.live_reply = Some(reply);
        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("▎ partial reply"), "{screen}");
        assert!(screen.contains("writing"), "{screen}");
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
        assert!(!screen.contains("Ctrl+End latest"));

        for _ in 0..3 {
            app.scroll_page_up();
            render_to_string(&app, 60, 24);
        }
        let screen = render_to_string(&app, 60, 24);
        assert!(!screen.contains("THE-END"));
        assert!(screen.contains("Ctrl+End latest"));
    }
}
