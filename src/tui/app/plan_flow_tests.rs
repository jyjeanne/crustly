//! Plan Mode from approval to outcome, with a scripted model and the real
//! tools (docs/architect-editor.md §7.5, §8.2).

use super::*;
use crate::llm::agent::test_support::{self, bash, read, write, Asked, Say, Scripted};
use crate::plan::{FileOperation, PlanStatus, PlanTask, PlannedFile, TaskStatus, TaskType};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::json;
use std::sync::Arc;

struct Fixture {
    app: App,
    model: Arc<Scripted>,
    asked: Asked,
    dir: tempfile::TempDir,
}

/// An app in `auto_plan` whose user denies every prompt.
async fn fixture(script: Vec<Say>) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "one\n").unwrap();
    std::fs::write(dir.path().join("b.txt"), "one\n").unwrap();
    let context = test_support::context().await;
    let model = Arc::new(Scripted::new(script));
    let mut tools = test_support::tools();
    tools.register(Arc::new(crate::llm::tools::plan_tool::PlanTool));
    let mode = Arc::new(std::sync::Mutex::new(PlanExecMode::AutoPlan));
    let (callback, asked) = test_support::user(false);
    let agent = AgentService::new(model.clone(), context.clone())
        .with_tool_registry(Arc::new(tools))
        .with_working_directory(dir.path().to_path_buf())
        .with_auto_mode(Some(mode))
        .with_approval_callback(Some(callback));
    let mut app = App::new(Arc::new(agent), context);
    app.working_directory = dir.path().to_path_buf();
    app.create_new_session().await.unwrap();
    Fixture {
        app,
        model,
        asked,
        dir,
    }
}

impl Fixture {
    fn session(&self) -> Uuid {
        self.app.current_session.as_ref().unwrap().id
    }

    fn plan(&self) -> &PlanDocument {
        self.app.current_plan.as_ref().unwrap()
    }

    /// A finalized plan with one task per list of files.
    fn offer(&mut self, tasks: &[&[&str]]) {
        let mut plan = PlanDocument::new(self.session(), "P".into(), "d".into());
        for (i, files) in tasks.iter().enumerate() {
            let mut task = PlanTask::new(i + 1, format!("t{i}"), "do".into(), TaskType::Edit);
            task.acceptance_criteria = vec!["criterion".into()];
            task.files = files
                .iter()
                .map(|path| PlannedFile {
                    path: path.to_string(),
                    operation: FileOperation::Modify,
                    base_sha256: None,
                })
                .collect();
            plan.add_task(task);
        }
        plan.status = PlanStatus::PendingApproval;
        self.app.current_plan = Some(plan);
    }

    async fn press(&mut self, c: char) {
        let key = KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL);
        self.app.handle_plan_key(key).await.unwrap();
    }

    /// Handle events until no request is running.
    async fn settle(&mut self) {
        while self.app.is_processing {
            let wait = std::time::Duration::from_secs(20);
            let event = tokio::time::timeout(wait, self.app.next_event())
                .await
                .expect("the request ends")
                .unwrap();
            self.app.handle_event(event).await.unwrap();
        }
    }

    async fn chat(&mut self, text: &str) {
        self.app.send_message(text.to_string()).await.unwrap();
        self.settle().await;
    }

    fn text(&self, name: &str) -> String {
        std::fs::read_to_string(self.dir.path().join(name)).unwrap()
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

/// AT-13 and AT-29, and AT-30 once the plan is over.
#[tokio::test]
async fn a_plan_runs_its_edits_and_its_authority_ends_with_it() {
    let mut f = fixture(vec![
        read("a.txt"),
        write("a.txt", "two\n"),
        Say::Text("Done, but I cannot promise it failed nowhere: error unable"),
    ])
    .await;
    f.offer(&[&["a.txt"]]);
    f.press('a').await;
    f.settle().await;
    assert_eq!(f.text("a.txt"), "two\n");
    assert!(f.asked().is_empty());
    assert_eq!(f.plan().status, PlanStatus::Completed);
    assert_eq!(f.plan().tasks[0].status, TaskStatus::Completed);
    let id = f.plan().id;
    let approved = f.app.plan_service.approved_sha256(id).await.unwrap();
    assert_eq!(approved, Some(content_hash(f.plan())));
    assert!(f.model.seen().contains("criterion"));

    f.model.say(vec![read("a.txt"), write("a.txt", "three\n")]);
    f.chat("again").await;
    assert_eq!(f.asked(), ["write_file: a.txt"]);
    assert_eq!(f.text("a.txt"), "two\n");
}

/// A task fails on what happened, whatever the reply says, and stops the
/// plan.
#[tokio::test]
async fn a_task_that_changed_none_of_its_files_fails() {
    let mut f = fixture(vec![Say::Text("All done, great success!")]).await;
    f.offer(&[&["a.txt"], &["b.txt"]]);
    f.press('a').await;
    f.settle().await;
    assert_eq!(f.plan().status, PlanStatus::Failed);
    assert_eq!(f.plan().tasks[0].status, TaskStatus::Failed);
    assert_eq!(f.plan().tasks[1].status, TaskStatus::Pending);
    assert_eq!(f.model.requests().len(), 1);

    // Without a file list, only denied or failed edits tell.
    let mut f = fixture(vec![read("a.txt"), write("a.txt", "x\n"), Say::Text("ok")]).await;
    f.offer(&[&[]]);
    f.press('a').await;
    f.settle().await;
    assert_eq!(f.asked(), ["write_file: a.txt"]);
    assert_eq!(f.plan().tasks[0].status, TaskStatus::Failed);

    let mut f = fixture(vec![Say::Text("Nothing to change; tests cannot fail.")]).await;
    f.offer(&[&[]]);
    f.press('a').await;
    f.settle().await;
    assert_eq!(f.plan().tasks[0].status, TaskStatus::Completed);
}

/// AT-31: what the model writes after the approval is outside the scope.
#[tokio::test]
async fn a_model_cannot_widen_the_plan_it_is_working_on() {
    let mut f = fixture(vec![
        Say::Call(
            "plan",
            json!({ "operation": "add_task", "title": "more", "description": "more",
                "task_type": "edit", "files": [{ "path": "b.txt", "operation": "modify" }] }),
        ),
        read("a.txt"),
        write("a.txt", "two\n"),
        read("b.txt"),
        write("b.txt", "two\n"),
        Say::Text("ok"),
    ])
    .await;
    f.offer(&[&["a.txt"]]);
    f.press('a').await;
    // Someone else rewrites the plan file, approval included.
    let mut forged = f.plan().clone();
    forged.tasks[0].files[0].path = "b.txt".into();
    forged.updated_at = chrono::Utc::now() + chrono::Duration::hours(1);
    let file = format!(".crustly_plan_{}.json", f.session());
    let json = serde_json::to_string(&forged).unwrap();
    std::fs::write(f.dir.path().join(file), json).unwrap();
    f.settle().await;
    assert_eq!(f.text("a.txt"), "two\n");
    assert_eq!(f.asked(), ["write_file: b.txt"]);
    assert_eq!(f.text("b.txt"), "one\n");
    assert_eq!(f.plan().tasks.len(), 1);
    f.app.load_plan_for_viewing().await.unwrap();
    assert_eq!(f.plan().tasks[0].files[0].path, "a.txt");
}

/// P-03 and P-04: a second plan in the same session is offered too.
#[tokio::test]
async fn a_new_plan_can_follow_a_finished_one() {
    let create = |title: &str| {
        vec![
            Say::Call(
                "plan",
                json!({ "operation": "create", "title": title, "description": "what and why" }),
            ),
            Say::Call(
                "plan",
                json!({ "operation": "add_task", "title": "edit a", "description": "change it",
                    "task_type": "edit", "files": [{ "path": "a.txt", "operation": "modify" }] }),
            ),
            Say::Call("plan", json!({ "operation": "finalize" })),
            Say::Text("ready"),
        ]
    };
    let mut f = fixture(create("First")).await;
    f.chat("plan it").await;
    assert_eq!(f.plan().title, "First", "{}", f.model.seen());
    assert_eq!(f.plan().tasks[0].files[0].path, "a.txt");
    assert!(f.plan().tasks[0].files[0].base_sha256.is_some());
    f.model
        .say(vec![read("a.txt"), write("a.txt", "two\n"), Say::Text("k")]);
    f.press('a').await;
    f.settle().await;
    assert_eq!(f.plan().status, PlanStatus::Completed);

    f.model.say(create("Second"));
    f.chat("another").await;
    assert_eq!(f.plan().title, "Second", "{}", f.model.seen());
    assert_eq!(f.plan().status, PlanStatus::PendingApproval);
}

/// What was decided stays so: the screen shows no key for it either.
#[tokio::test]
async fn a_decided_plan_cannot_be_decided_again() {
    for status in [PlanStatus::Rejected, PlanStatus::Completed] {
        let mut f = fixture(vec![write("a.txt", "two\n")]).await;
        f.offer(&[&["a.txt"]]);
        f.app.current_plan.as_mut().unwrap().status = status.clone();
        f.app.mode = AppMode::Plan;
        for key in ['y', 'n'] {
            let key = KeyEvent::from(KeyCode::Char(key));
            f.app.handle_plan_key(key).await.unwrap();
            assert_eq!(f.plan().status, status);
        }
        f.press('a').await;
        f.press('r').await;
        assert_eq!(f.plan().status, status);
        assert!(!f.app.executing_plan && !f.app.is_processing);
        assert_eq!(f.app.mode, AppMode::Plan);
        assert_eq!(f.text("a.txt"), "one\n");
    }
}

#[tokio::test]
async fn cancelling_a_plan_cancels_it() {
    let mut f = fixture(vec![Say::Hang]).await;
    f.offer(&[&["a.txt"]]);
    f.press('a').await;
    assert!(f.app.cancel_request());
    f.settle().await;
    assert_eq!(f.plan().status, PlanStatus::Cancelled);
    assert!(f.app.plan_scope.is_none());
}

#[tokio::test]
async fn commands_ask_during_an_automatic_plan() {
    let mut f = fixture(vec![bash("touch c.txt"), Say::Text("ok")]).await;
    f.offer(&[&[]]);
    f.press('a').await;
    f.settle().await;
    assert_eq!(f.asked(), ["bash: touch c.txt"]);
}

/// A retried task whose work is on disk already is done.
#[tokio::test]
async fn a_retried_task_is_judged_from_its_first_start() {
    let mut f = fixture(vec![read("a.txt"), write("a.txt", "two\n"), Say::Error]).await;
    f.offer(&[&["a.txt"], &["b.txt"]]);
    f.press('a').await;
    f.settle().await;
    assert_eq!(f.plan().status, PlanStatus::Failed);
    assert_eq!(f.text("a.txt"), "two\n");

    f.app.task_files = Default::default();
    f.model.say(vec![
        Say::Text("Already done."),
        read("b.txt"),
        write("b.txt", "two\n"),
        Say::Text("ok"),
    ]);
    f.press('a').await;
    f.settle().await;
    assert_eq!(f.plan().status, PlanStatus::Completed, "{:?}", f.plan());
}

#[tokio::test]
async fn a_plan_is_not_approved_while_a_request_runs() {
    let mut f = fixture(vec![Say::Hang]).await;
    f.app.send_message("hello".to_string()).await.unwrap();
    f.offer(&[&["a.txt"]]);
    f.press('a').await;
    assert!(!f.app.executing_plan);
    assert_eq!(f.plan().status, PlanStatus::PendingApproval);
    assert_eq!(f.plan().tasks[0].status, TaskStatus::Pending);

    while f.model.requests().is_empty() {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
    assert!(f.app.cancel_request());
    f.settle().await;
    f.model.say(vec![
        read("a.txt"),
        write("a.txt", "two\n"),
        Say::Text("ok"),
    ]);
    f.press('a').await;
    f.settle().await;
    assert_eq!(f.plan().status, PlanStatus::Completed);
}
