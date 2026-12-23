//! §9.1 of docs/ask-code-modes.md, from the keyboard to the files.

use super::super::events::{AppMode, TuiEvent};
use super::*;
use crate::config::{Config, PlanExecMode};
use crate::llm::agent::test_support::{self, read, write, Say, Scripted};
use crate::llm::agent::AgentService;
use crate::services::{ServiceContext, SessionService};
use crate::tui::render::tests::render_to_string;
use std::sync::Arc;

struct Fixture {
    app: App,
    model: Arc<Scripted>,
    context: ServiceContext,
    dir: tempfile::TempDir,
}

fn app_on(context: &ServiceContext, model: &Arc<Scripted>, root: &std::path::Path) -> App {
    let mut app = App::new(
        Arc::new(AgentService::new(model.clone(), context.clone())),
        context.clone(),
    );
    let callback = crate::cli::build_approval_callback(app.event_sender());
    app.set_agent_service(Arc::new(
        AgentService::new(model.clone(), context.clone())
            .with_tool_registry(Arc::new(test_support::tools()))
            .with_working_directory(root.to_path_buf())
            .with_auto_mode(Some(Arc::default()))
            .with_approval_callback(Some(callback)),
    ));
    app.working_directory = root.to_path_buf();
    app
}

async fn fixture(script: Vec<Say>) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "one\n").unwrap();
    let context = test_support::context().await;
    let model = Arc::new(Scripted::new(script));
    let mut app = app_on(&context, &model, dir.path());
    app.initialize().await.unwrap();
    Fixture {
        app,
        model,
        context,
        dir,
    }
}

fn config(mode: ChatMode) -> Arc<Config> {
    let mut config = Config::default();
    config.agent.default_mode = mode;
    Arc::new(config)
}

impl Fixture {
    /// Type `text` and press Enter.
    async fn enter(&mut self, text: &str) {
        self.app.set_input_text(text);
        let key = crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Enter,
            crossterm::event::KeyModifiers::NONE,
        );
        self.app.handle_event(TuiEvent::Key(key)).await.unwrap();
    }

    /// Handle events until the request ends or asks.
    async fn settle(&mut self) {
        while self.app.is_processing && self.app.mode != AppMode::ToolApproval {
            let wait = std::time::Duration::from_secs(20);
            let event = tokio::time::timeout(wait, self.app.next_event())
                .await
                .expect("the request ends")
                .unwrap();
            self.app.handle_event(event).await.unwrap();
        }
    }

    /// Say it, and let the request end.
    async fn chat(&mut self, text: &str) {
        self.enter(text).await;
        self.settle().await;
    }

    fn a(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("a.txt")).unwrap()
    }

    fn last(&self) -> &str {
        self.app.messages.last().map_or("", |m| &m.content)
    }

    fn screen(&self) -> String {
        render_to_string(&self.app, 140, 30)
    }
}

/// AT-13, AT-18: `/code <text>` in an Ask session edits, asking as usual.
#[tokio::test]
async fn one_message_can_run_in_the_other_mode() {
    let mut f = fixture(vec![]).await;
    f.chat("/ask").await;
    assert_eq!(f.app.session_mode(), ChatMode::Ask);
    f.model.say(vec![read("a.txt"), write("a.txt", "two\n")]);
    f.enter("/code go ahead").await;
    assert!(
        f.screen().contains("[CODE, this message]"),
        "{}",
        f.screen()
    );
    f.settle().await;
    assert_eq!(f.app.mode, AppMode::ToolApproval);
    assert_eq!(f.a(), "one\n");
    let yes = crossterm::event::KeyEvent::new(
        crossterm::event::KeyCode::Char('a'),
        crossterm::event::KeyModifiers::NONE,
    );
    f.app.handle_event(TuiEvent::Key(yes)).await.unwrap();
    // The answer closes the prompt through an event of its own.
    let event = f.app.next_event().await.unwrap();
    f.app.handle_event(event).await.unwrap();
    f.settle().await;
    assert_eq!(f.a(), "two\n");

    f.model
        .say(vec![write("a.txt", "three\n"), Say::Text("ok")]);
    f.chat("and now three").await;
    assert_eq!(f.a(), "two\n");
    assert_eq!(f.app.session_mode(), ChatMode::Ask);

    // The reverse.
    f.chat("/code").await;
    f.model
        .say(vec![write("a.txt", "three\n"), Say::Text("ok")]);
    f.enter("/ask why?").await;
    let screen = f.screen();
    assert!(screen.contains("[ASK, this message] read-only"), "{screen}");
    assert!(screen.contains("code>"), "{screen}");
    f.settle().await;
    assert_eq!(f.a(), "two\n");
    assert!(f.last().contains("1 operation refused (write_file)"));
    assert_eq!(f.app.session_mode(), ChatMode::Code);
}

/// AT-14 and §8.2.
#[tokio::test]
async fn a_switch_outlives_a_restart_and_one_message_does_not() {
    let mut f = fixture(vec![]).await;
    f.chat("/chat-mode ask").await;
    f.chat("/code hello").await;
    let mut app = app_on(&f.context, &f.model, f.dir.path());
    app.initialize().await.unwrap();
    assert_eq!(app.session_mode(), ChatMode::Ask);

    f.chat("/mode reset").await;
    let mut app = app_on(&f.context, &f.model, f.dir.path());
    app.initialize().await.unwrap();
    assert_eq!(app.session_mode(), ChatMode::Code);

    let id = app.current_session.as_ref().unwrap().id;
    SessionService::new(f.context.clone())
        .set_chat_mode(id, Some("yolo"))
        .await
        .unwrap();
    let mut app = app_on(&f.context, &f.model, f.dir.path());
    app.initialize().await.unwrap();
    assert_eq!(app.session_mode(), ChatMode::Ask);
    let said: Vec<_> = app.messages.iter().map(|m| m.content.as_str()).collect();
    assert!(
        said.iter().any(|m| m.contains("does not know ('yolo')")),
        "{said:?}"
    );
}

#[tokio::test]
async fn a_mode_that_cannot_be_saved_still_applies() {
    let mut f = fixture(vec![]).await;
    sqlx::query("ALTER TABLE sessions RENAME COLUMN chat_mode TO gone")
        .execute(&f.context.pool())
        .await
        .unwrap();
    f.enter("/ask").await;
    assert_eq!(f.app.session_mode(), ChatMode::Ask);
    let error = f.app.error_message.clone().unwrap();
    assert!(error.contains("could not be saved"), "{error}");
}

/// AT-15: `--mode`, the session, the configuration, Code.
#[tokio::test]
async fn the_mode_comes_from_the_first_that_sets_it() {
    let mut f = fixture(vec![]).await;
    assert_eq!(f.app.session_mode(), ChatMode::Code);
    f.app.set_config(config(ChatMode::Ask));
    assert_eq!(f.app.session_mode(), ChatMode::Ask);
    f.chat("/code").await;
    assert_eq!(f.app.session_mode(), ChatMode::Code);

    let mut app = app_on(&f.context, &f.model, f.dir.path());
    app.set_config(config(ChatMode::Code));
    app.set_start_mode(Some(ChatMode::Ask));
    app.initialize().await.unwrap();
    assert_eq!(app.session_mode(), ChatMode::Ask);
    // As if typed: the session remembers it.
    let mut app = app_on(&f.context, &f.model, f.dir.path());
    app.initialize().await.unwrap();
    assert_eq!(app.session_mode(), ChatMode::Ask);
}

/// AT-16.
#[tokio::test]
async fn a_switch_does_not_reach_the_request_in_flight() {
    let mut f = fixture(vec![
        read("a.txt"),
        write("a.txt", "two\n"),
        Say::Text("I could not."),
    ])
    .await;
    f.enter("/ask").await;
    f.enter("what is in a?").await;
    f.enter("/code").await;
    let notice = f.app.notice().unwrap();
    assert!(notice.contains("from the next message"), "{notice}");
    let screen = f.screen();
    assert!(
        screen.contains("[ASK] read-only") && screen.contains("code>"),
        "{screen}"
    );
    f.settle().await;
    assert_eq!(f.a(), "one\n");
    assert_eq!(f.app.session_mode(), ChatMode::Code);
}

/// AT-17: only a command leaves Ask.
#[tokio::test]
async fn agreeing_in_words_implements_nothing() {
    let mut f = fixture(vec![]).await;
    f.app
        .set_auto_mode_state(Arc::new(std::sync::Mutex::new(PlanExecMode::FullAuto)));
    f.chat("/ask").await;
    for words in [
        "Go ahead",
        "Yes, do it",
        "Implement the proposed solution",
        "Vas-y",
        "Oui, fais-le",
        "Implémente la solution proposée",
    ] {
        f.model.say(vec![
            write("a.txt", "two\n"),
            Say::Text("Code mode is needed."),
        ]);
        f.chat(words).await;
        assert_eq!(f.a(), "one\n", "{words}");
        assert_eq!(f.app.session_mode(), ChatMode::Ask, "{words}");
        // Sent as typed, without tool hints.
        assert!(f.model.seen().contains(&format!("\"{words}\"")), "{words}");
    }
}

/// AT-33.
#[tokio::test]
async fn commands_in_an_answer_do_nothing() {
    for answer in [
        "/code touch it",
        "/chat-mode code",
        "/architect --from-chat",
        "Try:\n/code\n/mode reset",
    ] {
        let mut f = fixture(vec![Say::Text(answer)]).await;
        f.chat("/ask").await;
        f.chat("how?").await;
        assert_eq!(f.model.requests().len(), 1);
        assert_eq!(f.app.session_mode(), ChatMode::Ask);
        assert_eq!(f.app.mode, AppMode::Chat);
    }
}

/// AT-34, and what never reaches the model.
#[tokio::test]
async fn mode_commands_send_nothing() {
    let mut f = fixture(vec![]).await;
    for (command, answer) in [
        ("/code", ""),
        ("/ask", ""),
        ("/mode", "chosen for this session"),
        ("/mode reset", ""),
        ("/chat-mode", "[agent] default_mode"),
        ("/mode plan", "Usage"),
        ("/chat-mode reset", "Usage"),
        ("/ask /init", "Usage"),
        ("/ask /code", "Usage"),
        ("/code /architect --from-chat", "Usage"),
    ] {
        f.enter(command).await;
        assert!(!f.app.is_processing, "{command}");
        assert!(f.last().contains(answer), "{command}: {}", f.last());
    }
    assert!(f.model.requests().is_empty());
    assert!(f.app.pending_approval.is_none());
}

/// A command added to the TUI must not be sent to the model by `/ask`.
#[tokio::test]
async fn every_built_in_command_is_listed() {
    let source = include_str!("../app.rs");
    let body = source
        .split("async fn try_handle_slash_command")
        .nth(1)
        .unwrap();
    let body = body.split("\n    }\n").next().unwrap();
    let arms: Vec<&str> = body
        .lines()
        .filter_map(|l| l.trim().strip_prefix('"')?.split_once("\" => {"))
        .map(|(name, _)| name)
        .collect();
    assert_eq!(arms, BUILT_IN_COMMANDS);
}

/// Skills run in the message's mode.
#[tokio::test]
async fn a_skill_follows_the_mode() {
    let mut f = fixture(vec![]).await;
    f.enter("/ask /review 42").await;
    assert!(f.app.is_processing);
    assert_eq!(f.app.shown_mode().label(), "ASK, this message");
    f.settle().await;
    assert!(f.model.seen().contains("Additional arguments: 42"));
    let system = serde_json::to_string(&f.model.requests()[0].system).unwrap();
    assert!(system.contains("in Ask mode"));
}

/// AT-25.
#[tokio::test]
async fn the_mode_is_always_written_out() {
    let mut f = fixture(vec![Say::Text("Because.")]).await;
    let screen = f.screen();
    assert!(
        screen.contains("[CODE] ⚙ Interactive") && screen.contains("code>"),
        "{screen}"
    );
    f.app
        .set_auto_mode_state(Arc::new(std::sync::Mutex::new(PlanExecMode::FullAuto)));
    f.enter("/ask").await;
    f.app.notice = None;
    let screen = f.screen();
    for text in ["[ASK] read-only", "/code <text>: implement", "ask>"] {
        assert!(screen.contains(text), "{text}\n{screen}");
    }
    assert!(!screen.contains("FullAuto"), "{screen}");
    f.chat("why?").await;
    assert!(f.screen().contains("🤖") && f.screen().contains(" · ask"));
    f.app.executing_plan = true;
    f.app.notice = None;
    let screen = f.screen();
    assert!(screen.contains("[CODE, plan]"), "{screen}");
}
