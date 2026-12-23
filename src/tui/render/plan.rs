//! The Plan screen: the plan under review and the keys that decide.

use super::list::Item;
use crate::llm::agent::authorization::Approving;
use crate::plan::PlanStatus;
use crate::tui::app::App;
use crate::tui::{keymap, review};
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};

pub(super) fn render_plan(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let Some(plan) = &app.current_plan else {
        let says = "No plan yet. Ask for one in the chat.";
        f.render_widget(Paragraph::new(Line::styled(says, t.muted())), area);
        return;
    };

    let count = match plan.tasks.len() {
        1 => "1 task".to_string(),
        n => format!("{n} tasks"),
    };
    let mut body = Vec::new();
    for (title, text) in [
        ("Description", &plan.description),
        ("Context", &plan.context),
    ] {
        if !text.trim().is_empty() {
            body.push(review::heading(app, title));
            body.extend(review::prose(app, text));
        }
    }
    body.extend(review::files(app, &plan.tasks));
    body.extend(review::section(app, "Risks", &plan.risks));
    body.extend(review::section(
        app,
        "Technical stack",
        &plan.technical_stack,
    ));
    if !plan.test_strategy.trim().is_empty() {
        body.push(review::heading(app, "Test strategy"));
        body.extend(review::prose(app, &plan.test_strategy));
    }
    let mut items = vec![Item {
        lines: vec![Line::from(vec![
            Span::styled(plan.title.clone(), t.bold(t.text)),
            Span::styled(format!("  {count}"), t.muted()),
        ])],
        body,
        ..Default::default()
    }];
    let tasks = plan.tasks.iter();
    items.extend(tasks.map(|task| review::task_item(app, plan, task)));

    let foot = if app.executing_plan {
        vec![Line::styled("Running.", t.muted())]
    } else if matches!(plan.status, PlanStatus::Completed | PlanStatus::Rejected) {
        Vec::new()
    } else {
        let approve = match plan.status {
            PlanStatus::Draft | PlanStatus::PendingApproval => "approve and run",
            _ => "continue",
        };
        let keys = [
            (keymap::APPROVE, approve),
            (keymap::REJECT, "reject"),
            (keymap::CHANGE, "ask for changes"),
        ];
        vec![
            review::permission(app, plan, Approving::Plan),
            review::actions(app, &keys),
        ]
    };
    review::render(f, app, area, &app.plan_position, items, foot);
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
        assert!(screen.contains("y approve"));
        assert!(!screen.contains("Renders email"), "{screen}");

        let down = crossterm::event::KeyCode::Down;
        app.plan_position.moves(&down.into(), 2);
        let screen = render_to_string(&app, 100, 40);
        assert!(screen.contains("Renders email and password fields"));
    }

    #[tokio::test]
    async fn plan_mode_shows_empty_state_without_a_plan() {
        let mut app = test_app().await;
        app.mode = AppMode::Plan;

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("No plan yet"));
    }
}
