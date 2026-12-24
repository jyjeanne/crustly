//! The top row: the session, or the name of the screen.

use super::activity::format_elapsed;
use crate::tui::app::App;
use crate::tui::events::AppMode;
use crate::tui::layout::Size;
use crate::tui::text::cut;
use crate::tui::theme::Theme;
use ratatui::{
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    Frame,
};
use unicode_width::UnicodeWidthStr;

/// `7607` -> `"7.6k"`, `585` -> `"585"`.
pub(super) fn short_count(tokens: i64) -> String {
    if tokens < 1000 {
        tokens.to_string()
    } else {
        format!("{:.1}k", tokens as f64 / 1000.0)
    }
}

/// Green while the context window has room, yellow from 70 %, red from 90 %
/// or when the fixed overhead alone leaves a model almost nothing.
pub(super) fn context_color(t: &Theme, usage: &crate::llm::agent::ContextUsage) -> Color {
    let fill = usage.used as f64 / usage.window.max(1) as f64;
    if fill >= 0.9 || usage.overhead_is_tight() {
        t.danger
    } else if fill >= 0.7 {
        t.warning
    } else {
        t.success
    }
}

pub(super) fn spinner(app: &App) -> &'static str {
    const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
    FRAMES[app.animation_tick() % FRAMES.len()]
}

/// The downloads, unless they are on the screen, then the reply.
fn activity(app: &App) -> Vec<Span<'static>> {
    let t = &app.theme;
    let mut spans = Vec::new();
    if let Some(mark) = app.models.mark().filter(|_| app.mode != AppMode::Models) {
        let color = if mark.ends_with('!') {
            t.danger
        } else {
            t.accent
        };
        spans.push(Span::styled(mark, t.bold(color)));
    }
    let reply = reply(app);
    if !spans.is_empty() && !reply.is_empty() {
        spans.push(Span::raw("  "));
    }
    spans.extend(reply);
    spans
}

/// How long the reply has taken, or that it waits. Nothing at rest.
fn reply(app: &App) -> Vec<Span<'static>> {
    let t = &app.theme;
    if !app.approvals.is_empty() {
        return vec![Span::styled("● waiting for you", t.bold(t.warning))];
    }
    let Some(elapsed) = app.processing_elapsed() else {
        return Vec::new();
    };
    vec![
        Span::styled(spinner(app), t.fg(t.accent)),
        Span::styled(format!(" {}", format_elapsed(elapsed)), t.muted()),
    ]
}

fn gauge(app: &App, bar: bool) -> Vec<Span<'static>> {
    let t = &app.theme;
    let Some(usage) = app.context_usage() else {
        return Vec::new();
    };
    let fill = usage.used as f64 / usage.window.max(1) as f64;
    let style = t.fg(context_color(t, &usage));
    let mut spans = vec![Span::styled("ctx ", t.muted())];
    if bar {
        let filled = ((fill * 10.0).round() as usize).min(10);
        spans.push(Span::styled("█".repeat(filled), style));
        spans.push(Span::styled("░".repeat(10 - filled), t.muted()));
        spans.push(Span::raw(" "));
    }
    spans.push(Span::styled(format!("{:.0}%", fill * 100.0), style));
    spans
}

fn width(spans: &[Span<'_>]) -> usize {
    spans.iter().map(Span::width).sum()
}

/// Draw `left` and `right` at the two ends of `area`.
fn ends(f: &mut Frame, app: &App, area: Rect, left: Vec<Span<'_>>, right: Vec<Span<'_>>) {
    let t = &app.theme;
    f.buffer_mut().set_style(area, Style::new().bg(t.surface));
    let right_width = (width(&right) as u16).min(area.width);
    let room = area.width.saturating_sub(right_width);
    let (y, x) = (area.y, area.right() - right_width);
    let buffer = f.buffer_mut();
    buffer.set_line(area.x, y, &Line::from(left), room);
    buffer.set_line(x, y, &Line::from(right), right_width);
}

/// The chat's row. What does not fit goes, the least useful first: the
/// engine, the session's title, the git branch, the bar of the gauge, the end
/// of the model's name. The percentage and the activity stay.
pub(super) fn render_header(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let session = app.current_session.as_ref();
    let title = session.and_then(|s| s.title.as_deref()).unwrap_or_default();
    let model = session.and_then(|s| s.model.as_deref());
    let model = model.unwrap_or(app.provider_model());
    let engine = session.and_then(|s| s.provider.as_deref());
    let engine = engine.unwrap_or(app.provider_name());

    let left =
        |engine_shown: bool, title_shown: bool, branch_shown: bool, brand: bool, room: usize| {
            let mut spans = vec![Span::raw(" ")];
            if brand {
                spans.push(Span::styled("◆ crustly  ", t.bold(t.accent)));
            }
            if title_shown && !title.is_empty() {
                spans.push(Span::styled(cut(title, 30), t.text()));
                spans.push(Span::raw("  "));
            }
            if let Some(branch) = app.git_branch.as_ref().filter(|_| branch_shown) {
                spans.push(Span::styled(cut(branch, 24), t.fg(t.accent_soft)));
                spans.push(Span::raw("  "));
            }
            spans.push(Span::styled(cut(model, room), t.muted()));
            if engine_shown {
                spans.push(Span::styled(format!(" · {engine}"), t.muted()));
            }
            spans
        };
    let right = |bar| {
        let mut spans = activity(app);
        if !spans.is_empty() {
            spans.push(Span::raw("   "));
        }
        spans.extend(gauge(app, bar));
        spans.push(Span::raw(" "));
        spans
    };

    let size = Size::of(f.area());
    let all = area.width as usize;
    let fits = |left: &[Span<'_>], right: &[Span<'_>]| width(left) + width(right) + 2 <= all;
    let wide = size == Size::Wide;
    let brand = size != Size::Small;
    let choices = [
        (wide, wide, brand, brand, true),
        (false, wide, brand, brand, true),
        (false, false, brand, brand, true),
        (false, false, false, brand, true),
        (false, false, false, brand, false),
        (false, false, false, false, false),
    ];
    for (engine, title, branch, brand, bar) in choices {
        let left = left(engine, title, branch, brand, usize::MAX);
        let right = right(bar);
        if fits(&left, &right) {
            return ends(f, app, area, left, right);
        }
    }
    let right = right(false);
    let room = all.saturating_sub(width(&right) + 3).max(1);
    ends(f, app, area, left(false, false, false, false, room), right);
}

/// The name of a screen, and what goes at the other end of its title.
fn title(app: &App) -> (String, String) {
    let place = |selected: usize, count: usize| match count {
        0 => String::new(),
        _ => format!("{}/{count}", selected.min(count - 1) + 1),
    };
    let plan_state = |plan: Option<&crate::plan::PlanDocument>| {
        plan.map_or(String::new(), |plan| plan.status.to_string())
    };
    let (name, right) = match app.mode {
        AppMode::Chat => ("Chat", String::new()),
        AppMode::Plan => ("Plan", plan_state(app.current_plan.as_ref())),
        AppMode::Proposal => ("Proposal", plan_state(app.proposed_plan())),
        AppMode::GitReview => (super::super::git::title(app), String::new()),
        AppMode::Verify => ("Checks", String::new()),
        AppMode::Attachments => ("Images", crate::tui::attachments::place(app)),
        AppMode::Sessions if app.session_view.archived => (
            "Sessions › Archives",
            place(app.selected_session_index, app.shown_sessions().len()),
        ),
        AppMode::Sessions => (
            "Sessions",
            place(app.selected_session_index, app.shown_sessions().len()),
        ),
        AppMode::Help => ("Help", super::help::tabs(app)),
        AppMode::Settings => (
            "Settings",
            place(app.settings.selected, app.settings_rows()),
        ),
        AppMode::Models => {
            let engine = app.models.active;
            let rows = app.model_rows(engine).len();
            ("Models", place(app.models.tab(engine).selected, rows))
        }
        AppMode::ModelInfo => ("Model info", String::new()),
        AppMode::Skills => (
            "Skills",
            place(app.skills_selected, app.shown_skills().len()),
        ),
        AppMode::Mcp => (
            "MCP servers",
            place(app.mcp.position.selected, app.shown_mcp_servers().len()),
        ),
        AppMode::ProjectInit => ("/init review", String::new()),
        AppMode::ProjectText => ("Project", String::new()),
        AppMode::Memory => {
            let view = &app.memory_view;
            let shown = crate::tui::memories::visible_memories(view, &app.filter.query).len();
            let review = view.to_review();
            let place = place(view.selected, shown);
            let right = match review {
                0 => place,
                _ => format!("{review} to review   {place}"),
            };
            ("Memories", right)
        }
    };
    (name.to_string(), right)
}

/// The title row of every screen but the chat.
pub(super) fn render_title(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let (name, about) = title(app);
    let left = vec![
        Span::styled(" ◆ crustly", t.bold(t.accent)),
        Span::styled(" › ", t.muted()),
        Span::styled(name, t.bold(t.text)),
    ];
    let mut right = activity(app);
    if !right.is_empty() {
        right.push(Span::raw("   "));
    }
    // The activity stays; the rest is on the screen too.
    let room = (area.width as usize).saturating_sub(width(&left) + width(&right) + 3);
    if about.width() <= room {
        right.push(Span::styled(about, t.muted()));
    }
    right.push(Span::raw(" "));
    ends(f, app, area, left, right);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::render::tests::{render_to_string, test_app};

    #[test]
    fn header_token_counts_are_short() {
        assert_eq!(short_count(585), "585");
        assert_eq!(short_count(7_607), "7.6k");
        assert_eq!(short_count(131_072), "131.1k");
    }

    #[test]
    fn the_gauge_turns_yellow_then_red() {
        let t = Theme::DARK;
        let color = |used, fixed_overhead| {
            let usage = crate::llm::agent::ContextUsage {
                image_tokens: 0,
                window: 8000,
                used,
                fixed_overhead,
                available: 0,
                tool_count: 0,
                core_tools_only: false,
            };
            context_color(&t, &usage)
        };
        assert_eq!(color(1000, 1000), t.success);
        assert_eq!(color(5600, 1000), t.warning);
        assert_eq!(color(7200, 1000), t.danger);
        assert_eq!(color(1000, 7900), t.danger);
    }

    #[tokio::test]
    async fn at_22_context_and_mode_are_visible_from_40_columns() {
        let mut app = test_app().await;
        app.create_new_session().await.unwrap();
        let session = app.current_session.as_mut().unwrap();
        session.title = Some("A title that is rather long for a header".into());
        session.model = Some("a-model-with-a-very-long-name-indeed:70b-instruct".into());
        let usage = app.context_usage().unwrap();
        let percent = format!("{:.0}%", 100.0 * usage.used as f64 / usage.window as f64);
        app.is_processing = true;
        for width in 40..160 {
            for height in [10, 16, 30] {
                // At each size: drawing them all can take over a second.
                app.processing_started = Some(std::time::Instant::now());
                let screen = render_to_string(&app, width, height);
                let header = screen.lines().next().unwrap();
                for text in [percent.as_str(), " 0s", "a-mo"] {
                    assert!(header.contains(text), "{width}×{height} {text}: {header}");
                }
                assert!(screen.contains("Interactive"), "{width}×{height}\n{screen}");
            }
        }
        let wide = render_to_string(&app, 159, 30);
        assert!(wide.contains("A title that is rather long f…"), "{wide}");
        assert!(wide.contains("· dummy"), "{wide}");
    }
}
