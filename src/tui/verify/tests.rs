use super::*;
use crate::llm::agent::test_support::{self, checking, read, script_check, write, Say, Scripted};
use crate::llm::agent::AgentService;
use crate::plan::{PlanDocument, PlanStatus, PlanTask, TaskStatus, TaskType};
use crossterm::event::KeyModifiers;
use ratatui::{backend::TestBackend, Terminal};

struct Fixture {
    app: App,
    model: Arc<Scripted>,
    dir: tempfile::TempDir,
}

async fn fixture(check: &str, script: Vec<Say>) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "one\n").unwrap();
    script_check(dir.path(), check);
    let context = test_support::context().await;
    let model = Arc::new(Scripted::new(script));
    let service = || AgentService::new(model.clone(), context.clone());
    let mut app = App::new(Arc::new(service()), context.clone());
    let mut config = checking("", false);
    config.command = None;
    let agent = service()
        .with_tool_registry(Arc::new(test_support::tools()))
        .with_working_directory(dir.path().to_path_buf())
        .with_auto_approve_tools(true)
        .with_verification(config, Vec::new())
        .with_check_trust(Some(trust_callback(app.event_sender())), false)
        .with_verification_watcher(Arc::new(Progress(app.event_sender())));
    app.set_agent_service(Arc::new(agent));
    app.working_directory = dir.path().to_path_buf();
    app.create_new_session().await.unwrap();
    Fixture { app, model, dir }
}

impl Fixture {
    async fn next(&mut self) {
        let wait = std::time::Duration::from_secs(20);
        let event = tokio::time::timeout(wait, self.app.next_event())
            .await
            .expect("an event comes")
            .unwrap();
        self.app.handle_event(event).await.unwrap();
    }

    /// Handle events until the work ends or a question is asked.
    async fn settle(&mut self) {
        while self.app.is_processing && self.app.mode != AppMode::Verify {
            self.next().await;
        }
    }

    async fn command(&mut self, text: &str) {
        assert!(self.app.try_handle_slash_command(text).await.unwrap());
    }

    /// Answer after a look at the question.
    async fn press(&mut self, c: char) {
        if let Some(dialog) = &mut self.app.verify.dialog {
            dialog.quiet_since -= TYPING;
        }
        self.key(c, KeyModifiers::NONE).await;
    }

    async fn key(&mut self, c: char, modifiers: KeyModifiers) {
        let key = KeyEvent::new(KeyCode::Char(c), modifiers);
        self.app.handle_verify_key(key).await.unwrap();
    }

    fn last(&self) -> &str {
        &self.app.messages.last().unwrap().content
    }

    fn screen(&self) -> String {
        let mut terminal = Terminal::new(TestBackend::new(110, 40)).unwrap();
        terminal
            .draw(|f| crate::tui::render::render(f, &self.app))
            .unwrap();
        let buffer = terminal.backend().buffer().clone();
        buffer.content().iter().map(|c| c.symbol()).collect()
    }

    async fn plan(&mut self, tasks: usize) {
        let session = self.app.current_session.as_ref().unwrap().id;
        let mut plan = PlanDocument::new(session, "P".into(), "d".into());
        for i in 0..tasks {
            let task = PlanTask::new(i + 1, format!("t{i}"), "do".into(), TaskType::Edit);
            plan.add_task(task);
        }
        plan.status = PlanStatus::PendingApproval;
        self.app.current_plan = Some(plan);
        self.approve().await;
    }

    async fn approve(&mut self) {
        let key = KeyEvent::new(KeyCode::Char('a'), KeyModifiers::CONTROL);
        self.app.handle_plan_key(key).await.unwrap();
        self.settle().await;
    }

    fn plan_state(&self) -> (PlanStatus, Vec<TaskStatus>) {
        let plan = self.app.current_plan.as_ref().unwrap();
        let tasks = plan.tasks.iter().map(|t| t.status.clone()).collect();
        (plan.status.clone(), tasks)
    }
}

fn edit(content: &str, answer: &'static str) -> Vec<Say> {
    vec![read("a.txt"), write("a.txt", content), Say::Text(answer)]
}

/// Nothing runs before the answer; "trust" is remembered.
#[tokio::test]
async fn verify_asks_then_reports() {
    let mut f = fixture("touch ra''n", vec![]).await;
    f.command("/verify").await;
    f.settle().await;
    let screen = f.screen();
    for text in ["touch ra", "verification.toml", "network access", "Checks"] {
        assert!(screen.contains(text), "{text}: {screen}");
    }
    assert!(!f.dir.path().join("ran").exists());
    f.press('t').await;
    f.settle().await;
    assert!(f.last().contains("Verified"), "{}", f.last());
    assert!(f.dir.path().join("ran").exists());

    f.command("/verify check").await;
    f.settle().await;
    assert_eq!(f.app.mode, AppMode::Chat, "not asked again");
    f.command("/verify nothing").await;
    assert!(f.last().contains("no check is named `nothing`"));
    f.command("/verify status").await;
    while !f.last().contains("trusted") {
        f.next().await;
    }
    assert!(f.last().contains("trusted"), "{}", f.last());
    assert!(f.model.requests().is_empty());
}

/// A question whose request was cancelled goes away.
#[tokio::test]
async fn a_question_nobody_waits_for_closes() {
    let mut f = fixture("true", vec![]).await;
    f.command("/verify").await;
    f.settle().await;
    assert_eq!(f.app.mode, AppMode::Verify);
    f.app.cancel_request();
    while f.app.is_processing {
        f.next().await;
    }
    f.app.verify_tick();
    assert_eq!(f.app.mode, AppMode::Chat);
}

/// A second question waits; the first is still answered.
#[tokio::test]
async fn questions_wait_for_each_other() {
    let mut f = fixture("true", vec![]).await;
    f.command("/verify").await;
    f.settle().await;
    let proposal = Proposal {
        text: "PROPOSED".into(),
        warnings: vec![],
    };
    let event = VerifyEvent::Proposed(Box::new(proposal));
    f.app.verify_event(event).await.unwrap();
    assert!(!f.screen().contains("PROPOSED"));
    f.press('y').await;
    assert_eq!(f.app.mode, AppMode::Verify);
    assert!(f.screen().contains("PROPOSED"));
    f.press('n').await;
    assert_eq!(f.app.mode, AppMode::Chat);
    f.settle().await;
    assert!(f.last().contains("Verified"), "{}", f.last());
}

/// A question neither covers a text being typed nor takes its letters.
#[tokio::test]
async fn typing_answers_nothing() {
    let mut f = fixture("true", vec![]).await;
    f.app.textarea.insert_str("then");
    f.command("/verify").await;
    while f.app.verify.dialog.is_none() {
        f.next().await;
    }
    assert_eq!(f.app.mode, AppMode::Chat);
    assert!(f.screen().contains("A question about the checks waits"));
    f.app.textarea = Default::default();
    f.app.verify_tick();
    assert_eq!(f.app.mode, AppMode::Verify);
    // The rest of a sentence, fast.
    for c in "then commit".chars() {
        f.key(c, KeyModifiers::NONE).await;
    }
    f.app.verify.dialog.as_mut().unwrap().quiet_since -= TYPING;
    for c in ['t', 'y', 'n'] {
        f.key(c, KeyModifiers::ALT).await;
    }
    assert!(f.app.verify.dialog.is_some());
    f.press('t').await;
    f.settle().await;
    assert!(f.last().contains("Verified"), "{}", f.last());
}

#[tokio::test]
async fn trust_can_be_given_and_withdrawn() {
    let mut f = fixture("true", vec![]).await;
    f.command("/verify trust").await;
    assert_eq!(f.app.mode, AppMode::Verify);
    // What was shown is what is trusted.
    script_check(f.dir.path(), "touch other");
    f.press('t').await;
    assert!(f.last().contains("Trusted"));
    f.command("/verify trust").await;
    assert_eq!(f.app.mode, AppMode::Verify, "the new one is not trusted");
    f.press('t').await;
    f.command("/verify trust").await;
    assert!(f.last().contains("Nothing to trust"), "{}", f.last());
    f.command("/verify trust withdraw").await;
    f.next().await;
    assert!(f.last().starts_with("2 trusted"), "{}", f.last());
}

#[tokio::test]
async fn progress_is_shown() {
    let mut f = fixture("true", vec![]).await;
    f.app.is_processing = true;
    let started = Event::Started {
        id: "clippy".to_string(),
        index: 1,
        total: 3,
    };
    for event in [Event::Correcting { attempt: 1, max: 3 }, started] {
        let event = VerifyEvent::Progress(event);
        f.app.verify_event(event).await.unwrap();
    }
    let screen = f.screen();
    assert!(screen.contains("0 of 3 · correction 1/3"), "{screen}");
    assert!(screen.contains("▸ clippy"), "{screen}");
}

/// AT-42, first half, and VER-56.
#[tokio::test]
async fn a_plan_is_completed_by_its_checks() {
    let mut script = edit("bad\n", "Done.");
    script.extend(edit("good\n", "It cannot fail, no error: unable."));
    let mut f = fixture("grep -q good [a].txt", script).await;
    f.plan(2).await;
    f.press('t').await;
    f.settle().await;
    let failed = (
        PlanStatus::Failed,
        vec![TaskStatus::Failed, TaskStatus::Pending],
    );
    assert_eq!(f.plan_state(), failed, "{}", f.last());

    f.model.script.lock().unwrap().truncate(3);
    f.approve().await;
    let (plan, tasks) = f.plan_state();
    assert_eq!(plan, PlanStatus::Completed, "{}", f.last());
    assert_eq!(tasks, [TaskStatus::Completed, TaskStatus::Completed]);
    assert!(f.last().contains("completed successfully"));
    assert!(f.last().contains("Verified"), "{}", f.last());
}

/// Tasks may leave the code broken with `plan_tasks = "off"`; the end may
/// not.
#[tokio::test]
async fn a_plan_that_ends_broken_is_not_completed() {
    let mut f = fixture("exit 1", edit("bad\n", "Done.")).await;
    let mut config = crate::config::Config::default();
    config.verification.plan_tasks = crate::config::PlanTaskChecks::Off;
    f.app.set_config(Arc::new(config));
    f.plan(1).await;
    f.press('y').await;
    f.settle().await;
    let state = (PlanStatus::Failed, vec![TaskStatus::Completed]);
    assert_eq!(f.plan_state(), state, "{}", f.last());
    assert!(!f.last().contains("completed successfully"), "{}", f.last());
    assert!(f.last().contains("check failed"), "{}", f.last());
}

/// The files of a failed task are still the plan's when it runs again.
#[tokio::test]
async fn a_failed_first_task_is_not_forgotten() {
    let mut script = edit("bad\n", "Done.");
    script.push(Say::Text("The change is already there."));
    let mut f = fixture("grep -q good [a].txt", script).await;
    f.plan(1).await;
    f.press('t').await;
    f.settle().await;
    assert_eq!(f.plan_state().1, [TaskStatus::Failed]);
    f.approve().await;
    let (plan, _) = f.plan_state();
    assert_eq!(plan, PlanStatus::Failed, "{}", f.last());
    assert!(!f.last().contains("completed successfully"), "{}", f.last());
}

/// After a restart the plan's files are not known: nothing is corrected.
#[tokio::test]
async fn a_plan_with_unknown_files_corrects_nothing() {
    let mut f = fixture("exit 1", vec![Say::Text("Nothing to do.")]).await;
    let mut config = crate::config::Config::default();
    config.verification.auto_correct = true;
    f.app.set_config(Arc::new(config));
    let session = f.app.current_session.as_ref().unwrap().id;
    let mut plan = PlanDocument::new(session, "P".into(), "d".into());
    for (order, status) in [(1, TaskStatus::Completed), (2, TaskStatus::Pending)] {
        let mut task = PlanTask::new(order, "t".into(), "do".into(), TaskType::Edit);
        task.status = status;
        plan.add_task(task);
    }
    f.app.current_plan = Some(plan);
    f.approve().await;
    f.press('y').await;
    f.settle().await;
    assert_eq!(f.plan_state().0, PlanStatus::Failed, "{}", f.last());
    assert_eq!(f.model.requests().len(), 1, "no correction was asked for");
}
