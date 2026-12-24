//! AT-40 and AT-41 of docs/tui-redesign.md.

use super::*;
use crate::llm::agent::test_support::{self, Say, Scripted};
use crate::llm::agent::AgentService;
use crate::plan::{PlanDocument, PlanTask, TaskStatus, TaskType};
use crate::tui::events::TuiEvent;
use crate::tui::render::tests::render_to_string;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::sync::Arc;
use std::time::Duration;

async fn app(script: Vec<Say>) -> (App, Arc<Scripted>) {
    let model = Arc::new(Scripted::new(script));
    let context = test_support::context().await;
    let agent = AgentService::new(model.clone(), context.clone());
    let mut app = App::new(Arc::new(agent), context);
    app.create_new_session().await.unwrap();
    (app, model)
}

async fn press(app: &mut App, code: KeyCode) {
    let key = KeyEvent::new(code, KeyModifiers::NONE);
    app.handle_event(TuiEvent::Key(key)).await.unwrap();
}

async fn enter(app: &mut App, text: &str) {
    app.set_input_text(text);
    press(app, KeyCode::Enter).await;
}

/// Handle events until nothing runs and nothing waits.
async fn settle(app: &mut App) {
    while app.is_busy() || app.queued() > 0 {
        let event = tokio::time::timeout(Duration::from_secs(10), app.next_event());
        let event = event.await.expect("something ends").unwrap();
        app.handle_event(event).await.unwrap();
    }
}

/// What the user said, in the order the model got it.
fn said(app: &App) -> Vec<&str> {
    let users = app.messages.iter().filter(|m| m.role == "user");
    users.map(|m| m.content.as_str()).collect()
}

#[tokio::test]
async fn at_40_queued_messages_leave_once_and_in_order() {
    let (mut app, model) = app(vec![Say::Text("1"), Say::Text("2"), Say::Text("3")]).await;
    enter(&mut app, "first").await;
    enter(&mut app, "second").await;
    enter(&mut app, "third").await;
    app.set_input_text("a draft");
    assert_eq!(app.queued(), 2);
    assert_eq!(said(&app), ["first"]);
    let screen = render_to_string(&app, 80, 24);
    assert!(screen.contains("2 queued · ↑ to edit"), "{screen}");

    settle(&mut app).await;
    assert_eq!(said(&app), ["first", "second", "third"]);
    assert_eq!(model.requests().len(), 3);
    assert_eq!(app.input_text(), "a draft");
}

#[tokio::test]
async fn at_40_esc_gives_the_queue_back_before_the_draft() {
    let (mut app, model) = app(vec![Say::Hang, Say::Text("no")]).await;
    enter(&mut app, "first").await;
    enter(&mut app, "second").await;
    enter(&mut app, "third").await;
    app.set_input_text("a draft");
    while model.requests().is_empty() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    press(&mut app, KeyCode::Esc).await;
    settle(&mut app).await;
    assert_eq!(app.input_text(), "second\n\nthird\n\na draft");
    assert_eq!(model.requests().len(), 1, "nothing else was sent");
}

#[tokio::test]
async fn up_on_an_empty_input_takes_the_last_one_back() {
    let (mut app, _) = app(vec![Say::Hang]).await;
    enter(&mut app, "first").await;
    enter(&mut app, "second").await;
    enter(&mut app, "third").await;
    press(&mut app, KeyCode::Up).await;
    assert_eq!(app.input_text(), "third");
    assert_eq!(app.queued(), 1);
    // In a draft it does not.
    press(&mut app, KeyCode::Up).await;
    assert_eq!(app.queued(), 1);
}

#[tokio::test]
async fn a_queue_waits_for_its_session() {
    let (mut app, model) = app(vec![Say::Text("1"), Say::Text("2")]).await;
    let session = app.open_session().unwrap();
    enter(&mut app, "first").await;
    enter(&mut app, "second").await;
    app.create_new_session().await.unwrap();
    while app.runs.contains_key(&session) {
        let event = app.next_event().await.unwrap();
        app.handle_event(event).await.unwrap();
    }
    assert_eq!(model.requests().len(), 1);
    assert_eq!(app.input_text(), "");
    let open = TuiEvent::SelectSession(session);
    app.handle_event(open).await.unwrap();
    settle(&mut app).await;
    assert_eq!(said(&app), ["first", "second"]);
}

#[tokio::test]
async fn a_reply_that_fails_elsewhere_keeps_the_queue_for_the_input() {
    let (mut app, model) = app(vec![Say::Hang, Say::Text("no")]).await;
    let session = app.open_session().unwrap();
    enter(&mut app, "first").await;
    enter(&mut app, "second").await;
    app.create_new_session().await.unwrap();
    app.cancel_run(session);
    while app.runs.contains_key(&session) {
        let event = app.next_event().await.unwrap();
        app.handle_event(event).await.unwrap();
    }
    let open = TuiEvent::SelectSession(session);
    app.handle_event(open).await.unwrap();
    assert_eq!(app.input_text(), "second");
    assert_eq!(app.queued(), 0);
    assert!(model.requests().len() <= 1);
}

/// It was written for a session that only reads.
#[tokio::test]
async fn a_message_leaves_in_the_mode_it_was_queued_in() {
    let (mut app, _) = app(vec![Say::Text("1"), Say::Text("2")]).await;
    enter(&mut app, "/ask").await;
    enter(&mut app, "first").await;
    enter(&mut app, "second").await;
    enter(&mut app, "/code").await;
    assert_eq!(app.session_mode(), ChatMode::Code);
    assert_eq!(app.queued(), 1, "/code runs at once");
    settle(&mut app).await;
    let replies = app.messages.iter().filter(|m| m.role == "assistant");
    let modes: Vec<_> = replies.map(|m| m.chat_mode).collect();
    assert_eq!(modes, [Some(ChatMode::Ask), Some(ChatMode::Ask)]);
}

/// Approve a plan of two tasks, and start the first.
async fn run_a_plan(app: &mut App) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    app.working_directory = dir.path().to_path_buf();
    let session = app.open_session().unwrap();
    let mut plan = PlanDocument::new(session, "Two things".into(), String::new());
    for order in 1..=2 {
        let title = format!("Task {order}");
        plan.add_task(PlanTask::new(
            order,
            title,
            String::new(),
            TaskType::Research,
        ));
    }
    plan.approve();
    plan.start_execution();
    app.plan_service.create(&plan).await.unwrap();
    app.current_plan = Some(plan);
    app.execute_plan_tasks().await.unwrap();
    dir
}

#[tokio::test]
async fn at_41_the_queue_waits_for_the_end_of_a_plan() {
    let script = vec![Say::Text("a"), Say::Text("b"), Say::Text("c")];
    let (mut app, model) = app(script).await;
    let _dir = run_a_plan(&mut app).await;
    enter(&mut app, "and then this").await;
    settle(&mut app).await;
    let said = said(&app);
    let last = said.last().unwrap();
    assert_eq!(*last, "and then this", "{said:?}");
    assert_eq!(said.len(), 3, "{said:?}");
    assert_eq!(model.requests().len(), 3);
    assert!(!app.executing_plan);
}

/// The session of a plan was left while its first task ran.
#[tokio::test]
async fn a_plan_whose_session_was_left_stops_and_is_continued() {
    let script = ["one", "hello", "two", "last"].map(Say::Text).to_vec();
    let (mut app, model) = app(script).await;
    let _dir = run_a_plan(&mut app).await;
    let session = app.open_session().unwrap();
    enter(&mut app, "after the plan").await;
    app.create_new_session().await.unwrap();
    while app.runs.contains_key(&session) {
        let event = app.next_event().await.unwrap();
        app.handle_event(event).await.unwrap();
    }
    assert!(!app.executing_plan);
    assert!(app.notice().unwrap().contains("is paused"));
    enter(&mut app, "something else").await;
    settle(&mut app).await;
    assert_eq!(said(&app), ["something else"]);
    assert_eq!(model.requests().len(), 2, "no task ran in this session");

    let open = TuiEvent::SelectSession(session);
    app.handle_event(open).await.unwrap();
    let told = app.messages.last().unwrap().content.clone();
    assert!(told.contains("was interrupted"), "{told}");
    // What was queued behind the plan did not leave before it.
    assert_eq!(app.input_text(), "after the plan");
    assert!(!app.must_queue());
    let saved = app.plan_service.get_most_recent_plan(session).await;
    let saved = saved.unwrap().unwrap();
    let done = |plan: &PlanDocument| -> Vec<bool> {
        let tasks = plan.tasks.iter();
        tasks.map(|t| t.status == TaskStatus::Completed).collect()
    };
    assert_eq!(done(&saved), [true, false]);

    let plan = KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL);
    app.handle_event(TuiEvent::Key(plan)).await.unwrap();
    render_to_string(&app, 80, 24);
    app.wait(crate::tui::approvals::TYPING_DELAY);
    press(&mut app, KeyCode::Char('y')).await;
    assert!(app.executing_plan);
    settle(&mut app).await;
    assert_eq!(model.requests().len(), 3, "only the second task ran");
    assert_eq!(done(app.current_plan.as_ref().unwrap()), [true, true]);
}

/// A reply of another session says nothing about the plan's task.
#[tokio::test]
async fn another_session_does_not_answer_for_the_plan() {
    let (mut app, model) = app(vec![Say::Hang, Say::Text("hello")]).await;
    let _dir = run_a_plan(&mut app).await;
    let session = app.open_session().unwrap();
    while model.requests().is_empty() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    app.create_new_session().await.unwrap();
    enter(&mut app, "something else").await;
    settle(&mut app).await;
    assert_eq!(model.requests().len(), 2);
    let tasks = |app: &App| -> Vec<TaskStatus> {
        let plan = app.current_plan.as_ref().unwrap();
        plan.tasks.iter().map(|t| t.status.clone()).collect()
    };
    assert!(app.executing_plan);
    assert_eq!(tasks(&app), [TaskStatus::InProgress, TaskStatus::Pending]);

    app.cancel_run(session);
    while app.runs.contains_key(&session) {
        let event = app.next_event().await.unwrap();
        app.handle_event(event).await.unwrap();
    }
    assert!(!app.executing_plan);
    assert_eq!(tasks(&app), [TaskStatus::Failed, TaskStatus::Pending]);
    assert_eq!(said(&app), ["something else"]);
}
