//! Plan Mode: the plan under review and its keys.

use crate::config::PlanExecMode;
use crate::tui::app::App;
use ratatui::{
    layout::{Alignment, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
    Frame,
};

/// Rows the keys of Plan Mode take, with their border.
pub(super) fn plan_help_height(width: u16) -> u16 {
    let text = Paragraph::new(plan_help_text()).wrap(Wrap { trim: true });
    text.line_count(width.saturating_sub(2).max(1)) as u16 + 2
}

fn plan_help_text() -> Vec<Line<'static>> {
    vec![Line::from(vec![
        Span::styled(
            "[Ctrl+A] ",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("Approve & Execute  ", Style::default().fg(Color::White)),
        Span::styled(
            "[Ctrl+R] ",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("Reject  ", Style::default().fg(Color::White)),
        Span::styled(
            "[Ctrl+I] ",
            Style::default()
                .fg(Color::Blue)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("Request Changes  ", Style::default().fg(Color::White)),
        Span::styled(
            "[Esc] ",
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        ),
        Span::styled("Back  ", Style::default().fg(Color::White)),
        Span::styled(
            "[↑↓] ",
            Style::default()
                .fg(Color::Magenta)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("Scroll", Style::default().fg(Color::White)),
    ])]
}

/// Render help text in the input area during Plan Mode
pub(super) fn render_plan_help(f: &mut Frame, area: Rect) {
    let paragraph = Paragraph::new(plan_help_text())
        .wrap(Wrap { trim: true })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Cyan))
                .title(Span::styled(
                    " Plan Mode - Review & Approve ",
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                )),
        )
        .alignment(Alignment::Center);

    f.render_widget(paragraph, area);
}

/// Render the plan mode view
#[allow(clippy::vec_init_then_push)]
/// One task entry in the plan document: title/status line, type/complexity
/// line, and its acceptance criteria (if any).
fn render_plan_task_lines(task: &crate::plan::PlanTask, idx: usize) -> Vec<Line<'_>> {
    let mut lines = vec![
        Line::from(vec![
            Span::styled(format!(" {} ", task.status.icon()), Style::default()),
            Span::styled(
                format!("{}. ", idx + 1),
                Style::default().fg(Color::DarkGray),
            ),
            Span::styled(&task.title, Style::default().fg(Color::White)),
        ]),
        Line::from(vec![
            Span::styled("    ", Style::default()),
            Span::styled("Type: ", Style::default().fg(Color::DarkGray)),
            Span::styled(task.task_type.to_string(), Style::default().fg(Color::Cyan)),
            Span::styled("  |  ", Style::default().fg(Color::DarkGray)),
            Span::styled("Complexity: ", Style::default().fg(Color::DarkGray)),
            Span::styled(task.complexity_stars(), Style::default().fg(Color::Yellow)),
        ]),
    ];

    for file in &task.files {
        lines.push(Line::from(vec![
            Span::styled("    ", Style::default()),
            Span::styled(
                format!("{} ", file.operation),
                Style::default().fg(Color::DarkGray),
            ),
            Span::styled(&file.path, Style::default().fg(Color::White)),
        ]));
    }

    if !task.acceptance_criteria.is_empty() {
        lines.push(Line::from(vec![
            Span::styled("    ", Style::default()),
            Span::styled("✓ Acceptance Criteria:", Style::default().fg(Color::Green)),
        ]));
        for criterion in &task.acceptance_criteria {
            lines.push(Line::from(vec![
                Span::styled("      • ", Style::default().fg(Color::DarkGray)),
                Span::styled(criterion, Style::default().fg(Color::White)),
            ]));
        }
    }

    lines.push(Line::from(""));
    lines
}

/// Full plan document body: header, status, description, tech stack, test
/// strategy, task list, and the bottom action bar.
fn render_plan_document<'a>(
    plan: &'a crate::plan::PlanDocument,
    auto_mode: &PlanExecMode,
    area_width: usize,
) -> Vec<Line<'a>> {
    let mut lines = vec![
        Line::from(vec![
            Span::styled("📋 ", Style::default().fg(Color::Cyan)),
            Span::styled(
                &plan.title,
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("Status: ", Style::default().fg(Color::DarkGray)),
            Span::styled(plan.status.to_string(), Style::default().fg(Color::Yellow)),
        ]),
        Line::from(""),
    ];

    if !plan.description.is_empty() {
        lines.push(Line::from(Span::styled(
            "📝 Description:",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::styled(
            &plan.description,
            Style::default().fg(Color::White),
        )));
        lines.push(Line::from(""));
    }

    if !plan.technical_stack.is_empty() {
        lines.push(Line::from(Span::styled(
            "🛠️  Technical Stack:",
            Style::default()
                .fg(Color::Blue)
                .add_modifier(Modifier::BOLD),
        )));
        for tech in &plan.technical_stack {
            lines.push(Line::from(vec![
                Span::styled("    • ", Style::default().fg(Color::DarkGray)),
                Span::styled(tech, Style::default().fg(Color::White)),
            ]));
        }
        lines.push(Line::from(""));
    }

    if !plan.test_strategy.is_empty() {
        lines.push(Line::from(Span::styled(
            "🧪 Test Strategy:",
            Style::default()
                .fg(Color::Magenta)
                .add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(Span::styled(
            &plan.test_strategy,
            Style::default().fg(Color::White),
        )));
        lines.push(Line::from(""));
    }

    lines.push(Line::from(Span::styled(
        format!("📋 Tasks ({}):", plan.tasks.len()),
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(""));

    for (idx, task) in plan.tasks.iter().enumerate() {
        lines.extend(render_plan_task_lines(task, idx));
    }

    if *auto_mode == PlanExecMode::AutoPlan {
        lines.push(Line::from(Span::styled(
            if plan.lists_files() {
                "⚡ AutoPlan: edits to the files listed will run without asking"
            } else {
                "⚡ No file list: writes will ask"
            },
            Style::default().fg(Color::Yellow),
        )));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "─".repeat(area_width),
        Style::default().fg(Color::DarkGray),
    )));
    lines.push(Line::from(vec![
        Span::styled("[Ctrl+A] ", Style::default().fg(Color::Green)),
        Span::styled("Approve  ", Style::default().fg(Color::White)),
        Span::styled("[Ctrl+R] ", Style::default().fg(Color::Yellow)),
        Span::styled("Reject  ", Style::default().fg(Color::White)),
        Span::styled("[Esc] ", Style::default().fg(Color::Red)),
        Span::styled("Cancel", Style::default().fg(Color::White)),
    ]));

    lines
}

/// Placeholder shown in Plan Mode when there is no active plan yet.
fn render_plan_empty_state() -> Vec<Line<'static>> {
    vec![
        Line::from(""),
        Line::from(Span::styled(
            "📋 Plan Mode",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "No active plan. Switch to Chat mode to create a plan.",
            Style::default().fg(Color::DarkGray),
        )),
    ]
}

pub(super) fn render_plan(f: &mut Frame, app: &App, area: Rect) {
    if let Some(plan) = &app.current_plan {
        let lines = render_plan_document(
            plan,
            &app.auto_mode(),
            area.width.saturating_sub(2) as usize,
        );

        let paragraph = Paragraph::new(lines)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(" 📋 PLAN MODE ")
                    .border_style(Style::default().fg(Color::Cyan)),
            )
            .wrap(Wrap { trim: false });
        let rows = paragraph.line_count(area.width.saturating_sub(2).max(1));
        let max = rows.saturating_sub(area.height as usize);
        app.plan_max_scroll.set(max);
        let top = app.plan_scroll_offset.min(max);
        let paragraph = paragraph.scroll((u16::try_from(top).unwrap_or(u16::MAX), 0));

        f.render_widget(paragraph, area);
    } else {
        let paragraph = Paragraph::new(render_plan_empty_state())
            .block(Block::default().borders(Borders::ALL))
            .alignment(ratatui::layout::Alignment::Center);

        f.render_widget(paragraph, area);
    }
}

#[cfg(test)]
mod tests {
    use crate::tui::events::AppMode;
    use crate::tui::render::tests::{render_to_string, test_app};

    #[tokio::test]
    async fn plan_mode_shows_full_document_with_tasks_and_criteria() {
        let mut app = test_app().await;
        app.mode = AppMode::Plan;

        let mut plan = crate::plan::PlanDocument::new(
            uuid::Uuid::new_v4(),
            "Add login page".to_string(),
            "Build a login form".to_string(),
        );
        plan.technical_stack = vec!["React".to_string()];
        plan.test_strategy = "Unit test the form validation".to_string();

        let mut task = crate::plan::PlanTask::new(
            0,
            "Create Login component".to_string(),
            "".to_string(),
            crate::plan::TaskType::Create,
        );
        task.acceptance_criteria = vec!["Renders email and password fields".to_string()];
        plan.tasks.push(task);

        app.current_plan = Some(plan);

        let screen = render_to_string(&app, 100, 40);
        assert!(screen.contains("Add login page"));
        assert!(screen.contains("Build a login form"));
        assert!(screen.contains("React"));
        assert!(screen.contains("Unit test the form validation"));
        assert!(screen.contains("Create Login component"));
        assert!(screen.contains("Renders email and password fields"));
        assert!(screen.contains("Approve"));
    }

    #[tokio::test]
    async fn plan_mode_shows_empty_state_without_a_plan() {
        let mut app = test_app().await;
        app.mode = AppMode::Plan;

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("No active plan"));
    }
}
