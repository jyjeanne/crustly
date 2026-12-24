//! The status bar: the mode, what just happened, and the keys that matter.

use crate::config::PlanExecMode;
use crate::llm::agent::ChatMode;
use crate::tui::app::App;
use crate::tui::events::AppMode;
use crate::tui::keymap::{self, Key};
use crate::tui::layout::Size;
use crate::tui::text::cut;
use crate::tui::transcript::ScrollState;
use ratatui::{
    layout::Rect,
    style::Style,
    text::{Line, Span},
    Frame,
};
use unicode_width::UnicodeWidthStr;

type Hint = (&'static str, &'static str);

fn hint(key: Key) -> Hint {
    (key.first(), key.short)
}

/// The keys of the chat, the most useful first.
fn chat_keys(app: &App) -> Vec<Hint> {
    use keymap::*;
    if app.menu_is_open() {
        vec![("Enter", "choose"), ("Tab", "complete"), ("Esc", "close")]
    } else if app.is_processing {
        vec![
            hint(INTERRUPT),
            hint(HELP),
            (SEND.first(), "queue"),
            hint(DRAWER),
        ]
    } else if app.scroll != ScrollState::Follow {
        vec![hint(LATEST), ("PgDn", "down"), hint(HELP)]
    } else {
        [HELP, SEND, DRAWER, COPY].map(hint).to_vec()
    }
}

/// The keys of the other screens.
fn screen_keys(app: &App) -> Vec<Hint> {
    use keymap::*;
    if app.filter.typing {
        return vec![("Enter", "keep"), ("Esc", "clear")];
    }
    let mut keys = match app.mode {
        AppMode::Chat => return chat_keys(app),
        AppMode::Sessions if app.session_view.renaming.is_some() => {
            return vec![("Enter", "rename"), ("Esc", "cancel")];
        }
        AppMode::Sessions if app.session_view.archived => vec![
            hint(BACK),
            hint(RESTORE),
            (REMOVE.first(), "delete"),
            hint(FILTER),
        ],
        AppMode::Sessions => {
            let keys = [OPEN, BACK, ADD, RENAME, REMOVE, ARCHIVES, FILTER];
            keys.map(hint).to_vec()
        }
        AppMode::Memory => {
            let mut keys = if app.memory_view.to_review() > 0 {
                [ACCEPT, REFUSE].map(hint).to_vec()
            } else {
                Vec::new()
            };
            keys.extend([BACK, REMEMBER, FORGET, SCOPE, CATEGORY, FILTER].map(hint));
            keys
        }
        AppMode::Skills => [BACK, FILTER].map(hint).to_vec(),
        AppMode::Mcp => {
            let mut keys = vec![("Enter", "tools"), hint(BACK), hint(RECONNECT)];
            if app.chosen_mcp_server().is_some_and(|s| s.error.is_some()) {
                keys.push(hint(COPY_ERROR));
            }
            keys.push(hint(FILTER));
            keys
        }
        AppMode::Models if app.models.typing.is_some() => {
            return vec![("Enter", "download"), ("Esc", "cancel")];
        }
        AppMode::Models => {
            let mut keys = Vec::new();
            if let Some((enter, _)) = app.model_actions().filter(|(enter, _)| !enter.is_empty()) {
                keys.push(("Enter", enter));
            }
            keys.push(hint(BACK));
            keys.extend([DOWNLOAD, ENGINE].map(hint));
            if let Some((_, x)) = app.model_actions().filter(|(_, x)| !x.is_empty()) {
                keys.push(("x", x));
            }
            keys.extend([REFRESH, FILTER].map(hint));
            keys
        }
        AppMode::Help => vec![hint(BACK), hint(TABS), hint(FILTER)],
        AppMode::ProjectInit => [WRITE, BACK, TOGGLE, EDIT].map(hint).to_vec(),
        // Its actions are on the screen.
        AppMode::Plan | AppMode::Proposal => vec![hint(BACK), ("↑↓", "move")],
        AppMode::Attachments => vec![hint(BACK), hint(REMOVE_IMAGE), ("↑↓", "move")],
        AppMode::GitReview | AppMode::Verify => vec![hint(BACK), ("PgDn", "scroll")],
        AppMode::Settings => [VALUE, BACK, DEFAULT].map(hint).to_vec(),
        AppMode::ProjectText | AppMode::ModelInfo => vec![hint(BACK)],
    };
    if app.mode != AppMode::Help {
        keys.push(hint(HELP));
    }
    keys
}

pub(super) fn render_status_bar(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let (auto, color) = match app.auto_mode() {
        PlanExecMode::Interactive => ("Interactive", t.success),
        PlanExecMode::AutoPlan => ("AutoPlan", t.warning),
        PlanExecMode::FullAuto => ("FullAuto", t.danger),
    };
    let shown = app.shown_mode();
    let ask = shown.mode == ChatMode::Ask;
    let small = Size::of(f.area()) == Size::Small;
    // What asks before a change has no effect in Ask: it is not shown there.
    let (name, color) = match (ask, small) {
        (true, true) => ("Ask".to_string(), t.accent_soft),
        (true, false) => (format!("{} · read-only", shown.label()), t.accent_soft),
        (false, true) => (auto.to_string(), color),
        (false, false) => (format!("{} · {auto}", shown.label()), color),
    };
    f.buffer_mut().set_style(area, Style::new().bg(t.surface));
    let mut left = vec![Span::styled(format!(" {name} "), t.badge(color))];
    let mut room = (area.width as usize).saturating_sub(name.width() + 2);

    let mut keys = if !app.approvals.is_empty() {
        vec![("Esc", "deny")]
    } else if let Some(confirm) = &app.confirm {
        let mut keys = vec![("y", "confirm"), ("n", confirm.no)];
        if let Some((verb, _)) = &confirm.keep {
            keys.insert(1, ("k", verb));
        }
        keys
    } else {
        screen_keys(app)
    };
    if app.mode == AppMode::Chat && app.approvals.is_empty() && app.confirm.is_none() {
        let most = match Size::of(f.area()) {
            Size::Small => {
                keys.retain(|key| *key == hint(keymap::HELP));
                1
            }
            Size::Medium => 2,
            Size::Wide => 4,
        };
        keys.truncate(most);
    }

    // A notice answers the last key and goes by itself: the error waits.
    let said = match (app.notice(), &app.error_message) {
        (Some(notice), _) => Some(("", notice, t.accent_soft)),
        (None, Some(error)) => Some(("✗ ", error.as_str(), t.danger)),
        (None, None) => None,
    };
    let width = |key: &Hint| key.0.width() + key.1.width() + 4;
    let total = |keys: &[Hint]| keys.iter().map(width).sum::<usize>();
    // What is said comes before the keys, but for the first one.
    let wanted = said.map_or(0, |(mark, text, _)| {
        mark.width() + text.lines().next().unwrap_or_default().width() + 2
    });
    let least = usize::from(!app.approvals.is_empty() || !small);
    while keys.len() > least && total(&keys) + wanted > room {
        keys.pop();
    }
    let keys_width = total(&keys);
    room = room.saturating_sub(keys_width);
    if let Some((mark, text, color)) = said {
        let first = text.lines().next().unwrap_or_default();
        let text = cut(&format!("{mark}{first}"), room.saturating_sub(2).max(1));
        left.push(Span::styled(format!(" {text}"), t.fg(color)));
    } else if ask && room >= 25 {
        left.push(Span::styled(" /code <text> implements", t.muted()));
    } else if !ask && room >= 18 {
        let mode = keymap::MODE;
        left.push(Span::styled(
            format!(" {} {}", mode.first(), mode.short),
            t.muted(),
        ));
    }

    let mut right = Vec::new();
    for (key, what) in keys {
        right.push(Span::styled(format!("  {key}"), t.bold(t.text)));
        right.push(Span::styled(format!(" {what} "), t.muted()));
    }
    let x = area.right() - (keys_width as u16).min(area.width);
    let buffer = f.buffer_mut();
    buffer.set_line(area.x, area.y, &Line::from(left), area.width);
    buffer.set_line(x, area.y, &Line::from(right), keys_width as u16);
}

#[cfg(test)]
mod tests {
    use crate::config::PlanExecMode;
    use crate::tui::render::tests::{render_to_string, test_app};

    fn last_row(screen: &str) -> &str {
        screen.lines().last().unwrap()
    }

    #[tokio::test]
    async fn the_mode_stays_whatever_is_said() {
        let mut app = test_app().await;
        *app.auto_mode.lock().unwrap() = PlanExecMode::FullAuto;
        for width in [40, 60, 80, 110, 140] {
            app.error_message = None;
            let screen = render_to_string(&app, width, 20);
            assert!(last_row(&screen).contains("FullAuto"), "{screen}");
            assert!(last_row(&screen).contains("F1 help"), "{screen}");
            app.error_message = Some("the provider failed ".repeat(20));
            // Over the error, for as long as it lasts.
            app.notify("Shift+Tab again for FullAuto");
            let screen = render_to_string(&app, width, 20);
            assert!(last_row(&screen).contains("FullAuto"), "{screen}");
            assert!(last_row(&screen).contains("Shift+Tab again"), "{screen}");
            app.notice = None;
            let screen = render_to_string(&app, width, 20);
            assert!(last_row(&screen).contains("FullAuto"), "{screen}");
            assert!(last_row(&screen).contains("✗ the provider"), "{screen}");
            assert!(last_row(&screen).contains('…'), "{screen}");
        }
    }

    #[tokio::test]
    async fn the_keys_follow_what_is_going_on() {
        let mut app = test_app().await;
        let keys = |app: &_, width| last_row(&render_to_string(app, width, 24)).to_string();
        for key in ["F1 help", "Enter send", "Ctrl+T details", "Ctrl+Y copy"] {
            assert!(keys(&app, 120).contains(key), "{key}");
        }
        assert!(!keys(&app, 80).contains("Ctrl+T"), "two keys");
        app.is_processing = true;
        assert!(keys(&app, 80).contains("Esc interrupt"));
        assert!(!keys(&app, 80).contains("Enter send"));
    }
}
