//! The `/skills` screen.

use super::list::{filter_line, nothing, render_list, Item, List};
use crate::tui::app::App;
use crate::tui::menu::hidden_by_a_command;
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    Frame,
};

pub(super) fn render_skills(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let items = app.shown_skills().into_iter().map(|skill| {
        let mut name = vec![Span::styled(skill.name.clone(), t.text())];
        if hidden_by_a_command(&skill.name) {
            name.push(Span::styled("  hidden by a command", t.fg(t.warning)));
        }
        let mut lines = vec![Line::from(name)];
        if let Some(what) = &skill.description {
            lines.push(Line::styled(what.clone(), t.muted()));
        }
        Item {
            lines,
            ..Default::default()
        }
    });
    let items: Vec<_> = items.collect();
    let mut head = filter_line(app);
    if items.is_empty() {
        head.push(nothing(
            app,
            "No skills found in .crustly/skills, .claude/skills, or their user-global equivalents.",
        ));
    }
    let list = List {
        head,
        items,
        selected: app.skills_selected,
        ..Default::default()
    };
    render_list(f, app, area, list);
}

#[cfg(test)]
mod tests {
    use crate::tui::events::AppMode;
    use crate::tui::render::tests::{render_to_string, test_app};

    #[tokio::test]
    async fn skills_view_shows_name_and_description() {
        let mut app = test_app().await;
        app.mode = AppMode::Skills;
        app.skills_list = vec![crate::llm::tools::skill::SkillListing {
            name: "my-skill".to_string(),
            description: Some("Does something cool".to_string()),
            root: std::path::PathBuf::new(),
        }];

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("my-skill"));
        assert!(screen.contains("Does something cool"));
    }

    #[tokio::test]
    async fn skills_view_shows_empty_state_message() {
        let mut app = test_app().await;
        app.mode = AppMode::Skills;

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("No skills found"));
    }
}
