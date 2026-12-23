//! The `/skills` screen.

use super::list::{render_list, List};
use crate::tui::app::App;
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders},
    Frame,
};

/// Render the `/skills` list view.
pub(super) fn render_skills(f: &mut Frame, app: &App, area: Rect) {
    let mut lines: Vec<Line> = Vec::new();
    let mut items: Vec<Vec<Line>> = Vec::new();

    lines.push(Line::from(Span::styled(
        "Discoverable skills (↑/↓ to navigate, Esc to close)",
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(""));

    if app.skills_list.is_empty() {
        lines.push(Line::from(Span::styled(
            "No skills found in .crustly/skills, .claude/skills, or their user-global equivalents.",
            Style::default().fg(Color::DarkGray),
        )));
    } else {
        for (idx, skill) in app.skills_list.iter().enumerate() {
            let is_selected = idx == app.skills_selected;
            let prefix = if is_selected { "> " } else { "  " };
            let style = if is_selected {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };

            let mut item = vec![Line::from(Span::styled(
                format!("{prefix}{}", skill.name),
                style,
            ))];
            if let Some(desc) = &skill.description {
                item.push(Line::from(Span::styled(
                    format!("      {desc}"),
                    Style::default().fg(Color::DarkGray),
                )));
            }
            items.push(item);
        }
    }

    render_list(
        f,
        area,
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan))
            .title(Span::styled(
                " /skills ",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )),
        List {
            head: lines,
            items,
            selected: app.skills_selected,
            foot: Vec::new(),
        },
    );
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
