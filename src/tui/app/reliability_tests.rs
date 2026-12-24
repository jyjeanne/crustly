//! Lot 1 of docs/tui-redesign.md: AT-01 to AT-16 (AT-15 is in
//! `architect/tests.rs`).

use super::*;
use crate::llm::agent::test_support::{self, Say, Scripted};
use crate::llm::agent::{Requester, ToolApprovalInfo};
use crate::plan::{PlanStatus, PlanTask, TaskType};
use crate::tui::events::{ToolApprovalRequest, ToolApprovalResponse};
use crate::tui::render::tests::render_to_string;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::{json, Value};
use std::time::Duration;
use tokio::sync::mpsc::UnboundedReceiver;

const NONE: KeyModifiers = KeyModifiers::NONE;
const CONTROL: KeyModifiers = KeyModifiers::CONTROL;

struct Fixture {
    app: App,
    model: Arc<Scripted>,
}

async fn fixture(script: Vec<Say>) -> Fixture {
    let context = test_support::context().await;
    let model = Arc::new(Scripted::new(script));
    let agent = AgentService::new(model.clone(), context.clone());
    let mut app = App::new(Arc::new(agent), context);
    app.create_new_session().await.unwrap();
    Fixture { app, model }
}

type Answers = UnboundedReceiver<ToolApprovalResponse>;

fn request(session_id: Uuid, tool: &str, input: Value) -> (ToolApprovalRequest, Answers) {
    let (response_tx, answers) = tokio::sync::mpsc::unbounded_channel();
    let request = ToolApprovalRequest {
        request_id: Uuid::new_v4(),
        requester: Requester {
            session_id,
            agent: None,
        },
        tool_name: tool.to_string(),
        tool_description: "Does things".to_string(),
        tool_input: input,
        capabilities: vec!["ExecuteShell".to_string(), "WriteFiles".to_string()],
        preview: None,
        diff: None,
        outside_proposal: None,
        warning: None,
        response_tx,
    };
    (request, answers)
}

impl Fixture {
    fn session(&self) -> Uuid {
        self.app.current_session.as_ref().unwrap().id
    }

    async fn event(&mut self, event: TuiEvent) {
        self.app.handle_event(event).await.unwrap();
    }

    async fn key(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        self.event(TuiEvent::Key(KeyEvent::new(code, modifiers)))
            .await;
    }

    async fn letter(&mut self, c: char) {
        self.key(KeyCode::Char(c), NONE).await;
    }

    async fn ask(&mut self, input: Value) -> Answers {
        let (request, answers) = request(self.session(), "bash", input);
        self.event(TuiEvent::ToolApprovalRequested(request)).await;
        answers
    }

    /// The card has been read: letters answer.
    fn read_card(&mut self) -> String {
        let screen = self.screen(80, 24);
        self.app.approvals.wait(Duration::from_secs(1));
        screen
    }

    fn screen(&self, width: u16, height: u16) -> String {
        render_to_string(&self.app, width, height)
    }

    async fn say(&mut self, event: AgentEvent) {
        self.event(TuiEvent::Agent(self.session(), event)).await;
    }

    /// Handle events until no request is running.
    async fn settle(&mut self) {
        while self.app.is_processing {
            let event = tokio::time::timeout(Duration::from_secs(20), self.app.next_event())
                .await
                .expect("the request ends")
                .unwrap();
            self.event(event).await;
        }
    }
}

fn answer(answers: &mut Answers) -> Option<bool> {
    answers.try_recv().ok().map(|answer| answer.approved)
}

fn response(content: &str) -> crate::llm::agent::AgentResponse {
    crate::llm::agent::AgentResponse {
        message_id: Uuid::new_v4(),
        content: content.to_string(),
        thinking_text: Some("hm".to_string()),
        stop_reason: None,
        usage: crate::llm::provider::TokenUsage {
            input_tokens: 1,
            output_tokens: 1,
        },
        cost: 0.0,
        model: "m".to_string(),
        provider_name: "p".to_string(),
        perf_metrics: None,
        context: None,
        tool_summary: None,
        tool_log: Vec::new(),
        refusals: None,
        chat_mode: Default::default(),
        task: None,
        verification: None,
        stopped: None,
    }
}

// ---- Approvals

#[tokio::test]
async fn at_01_the_card_shows_the_command_and_the_actions() {
    let mut f = fixture(vec![]).await;
    f.app.textarea.insert_str("a draft");
    let _answers = f
        .ask(json!({"command": "cargo test --all", "timeout": 60, "shell": "sh"}))
        .await;
    for (width, height) in [(80, 24), (40, 10), (140, 42), (40, 24), (80, 10)] {
        let screen = f.screen(width, height);
        // The other inputs have no row there: `y` shows them first.
        let yes = if height == 10 { "show all" } else { "allow" };
        for text in [
            "bash",
            "$ cargo test --all",
            yes,
            "deny",
            "Permission",
            "4:5",
        ] {
            assert!(screen.contains(text), "{width}×{height} {text}:\n{screen}");
        }
    }
    let screen = f.screen(80, 24);
    for text in [
        "requested by crustly",
        "runs a shell command, writes files",
        "timeout: 60",
        "Draft kept: \"a draft\"",
        "allow once",
        "Esc deny",
    ] {
        assert!(screen.contains(text), "{text}:\n{screen}");
    }

    let small = f.screen(39, 10);
    assert!(small.contains("too small"), "{small}");
    f.app.approvals.wait(Duration::from_secs(1));
    f.letter('y').await;
    assert!(!f.app.approvals.is_empty(), "nothing was shown to approve");
}

#[tokio::test]
async fn at_02_what_is_being_typed_answers_nothing() {
    for c in ['y', 'a', 'n', 'd'] {
        let mut f = fixture(vec![]).await;
        let mut answers = f.ask(json!({"command": "ls"})).await;
        f.screen(80, 24);
        f.letter(c).await;
        assert_eq!(answer(&mut answers), None, "just shown");

        // Long on screen, but a key came just before.
        f.app.approvals.wait(Duration::from_secs(1));
        f.letter('x').await;
        f.letter(c).await;
        assert_eq!(answer(&mut answers), None, "still typing");
        assert_eq!(f.app.input_text(), format!("{c}x{c}"));

        // Enter neither approves nor sends.
        f.app.approvals.wait(Duration::from_secs(1));
        f.key(KeyCode::Enter, NONE).await;
        assert_eq!(answer(&mut answers), None);
        assert!(f.model.requests().is_empty());

        f.app.approvals.wait(Duration::from_secs(1));
        f.letter(c).await;
        assert_eq!(answer(&mut answers), Some(matches!(c, 'y' | 'a')));
        assert!(f.app.approvals.is_empty());
        assert_eq!(f.app.input_text(), format!("{c}x{c}"), "the draft stays");
    }
}

#[tokio::test]
async fn escape_denies_at_once() {
    let mut f = fixture(vec![]).await;
    let mut answers = f.ask(json!({"command": "ls"})).await;
    f.key(KeyCode::Esc, NONE).await;
    assert_eq!(answer(&mut answers), Some(false));
}

#[tokio::test]
async fn at_03_each_request_gets_its_own_answer_and_its_own_time() {
    let mut f = fixture(vec![]).await;
    let mut first = f.ask(json!({"command": "first"})).await;
    let mut second = f.ask(json!({"command": "second"})).await;
    let screen = f.read_card();
    assert!(screen.contains("Permission 1/2"), "{screen}");
    assert!(screen.contains("$ first"), "{screen}");

    f.app.approvals.wait(Duration::from_secs(200));
    f.letter('y').await;
    assert_eq!(answer(&mut first), Some(true));
    assert_eq!(answer(&mut second), None);

    let screen = f.read_card();
    assert!(screen.contains("$ second"), "{screen}");
    assert!(
        screen.contains("in 4:5") || screen.contains("in 5:00"),
        "{screen}"
    );
    f.app.approvals.wait(Duration::from_secs(290));
    f.event(TuiEvent::Tick).await;
    assert_eq!(answer(&mut second), None);
    f.app.approvals.wait(Duration::from_secs(10));
    f.event(TuiEvent::Tick).await;
    assert_eq!(answer(&mut second), Some(false));
    assert!(f.app.approvals.is_empty());
}

#[tokio::test]
async fn at_04_nothing_hides_a_request() {
    let mut f = fixture(vec![]).await;
    let session = f.session();
    let mut answers = f.ask(json!({"command": "ls"})).await;
    for c in ['h', 'l', 'n', 'k', 'p', 'd', 'g', 'w', 'o'] {
        f.key(KeyCode::Char(c), CONTROL).await;
        assert!(f.screen(80, 24).contains("$ ls"), "Ctrl+{c}");
    }
    assert_eq!(f.session(), session);

    f.event(TuiEvent::OllamaPullFinished {
        model: "m".to_string(),
        error: None,
    })
    .await;
    for mode in [
        AppMode::Sessions,
        AppMode::Help,
        AppMode::Plan,
        AppMode::Memory,
        AppMode::ModelDownload,
        AppMode::FilePicker,
    ] {
        f.event(TuiEvent::SwitchMode(mode)).await;
        let screen = f.screen(80, 24);
        assert!(screen.contains("$ ls"), "{mode:?}:\n{screen}");
        assert_eq!(f.app.mode, mode);
    }
    assert_eq!(answer(&mut answers), None);
    assert!(f.app.input_is_blank());
}

#[tokio::test]
async fn at_05_the_answer_leaves_the_screen_as_it_was() {
    let mut f = fixture(vec![]).await;
    f.app.mode = AppMode::Memory;
    let mut answers = f.ask(json!({"command": "ls"})).await;
    // Keys of that screen are not pressed either.
    f.letter('/').await;
    assert!(!f.app.filter.typing);
    f.read_card();
    f.letter('y').await;
    assert_eq!(answer(&mut answers), Some(true));
    assert_eq!(f.app.mode, AppMode::Memory);

    f.app.filter.typing = true;
    f.app.filter.query = "se".to_string();
    let _answers = f.ask(json!({"command": "ls"})).await;
    f.letter('a').await;
    assert_eq!(f.app.filter.query, "sea");
}

#[tokio::test]
async fn help_opens_over_a_request_and_returns() {
    let mut f = fixture(vec![]).await;
    f.app.mode = AppMode::Sessions;
    let _answers = f.ask(json!({"command": "ls"})).await;
    f.key(KeyCode::F(1), NONE).await;
    assert_eq!(f.app.mode, AppMode::Help);
    assert!(f.screen(80, 24).contains("$ ls"));
    f.key(KeyCode::F(1), NONE).await;
    assert_eq!(f.app.mode, AppMode::Sessions);
}

#[tokio::test]
async fn at_06_a_request_goes_with_its_run() {
    let mut f = fixture(vec![Say::Hang]).await;
    f.app.send_message("hello".to_string()).await.unwrap();
    let mut mine = f.ask(json!({"command": "mine"})).await;
    let (other, mut others) = request(Uuid::new_v4(), "bash", json!({"command": "other"}));
    f.event(TuiEvent::ToolApprovalRequested(other)).await;

    let cancel = f.app.runs[&f.session()].clone();
    f.key(KeyCode::Char('c'), CONTROL).await;
    assert!(cancel.is_cancelled());
    assert!(!f.app.should_quit);
    assert_eq!(answer(&mut mine), Some(false));
    assert_eq!(answer(&mut others), None, "another run's request stays");
    assert!(f.screen(80, 24).contains("$ other"));
    f.settle().await;

    // Its run ended without an answer.
    drop(others);
    f.event(TuiEvent::Tick).await;
    assert!(f.app.approvals.is_empty());
}

/// Two sessions at work: stopping one leaves the other running.
#[tokio::test]
async fn escape_stops_the_run_of_the_session_on_screen() {
    let mut f = fixture(vec![Say::Hang, Say::Hang]).await;
    let first = f.session();
    f.app.send_message("one".to_string()).await.unwrap();
    f.app.create_new_session().await.unwrap();
    let second = f.session();
    f.app.send_message("two".to_string()).await.unwrap();
    let (one, two) = (f.app.runs[&first].clone(), f.app.runs[&second].clone());

    f.app.load_session(first).await.unwrap();
    assert!(f.app.is_processing);
    f.key(KeyCode::Esc, NONE).await;
    assert!(one.is_cancelled());
    assert!(!two.is_cancelled());
    f.settle().await;
    f.app.load_session(second).await.unwrap();
    assert!(f.app.is_processing, "the other one goes on");
}

#[tokio::test]
async fn at_07_what_does_not_fit_is_read_before_it_is_approved() {
    let mut f = fixture(vec![]).await;
    let command: Vec<String> = (0..60).map(|i| format!("echo step-{i};")).collect();
    let command = format!("{}\nrm -rf \u{202e}build", command.join("\n"));
    let mut answers = f.ask(json!({"command": command, "timeout": 60})).await;
    let screen = f.read_card();
    assert!(screen.contains("lines · v details"), "{screen}");
    assert!(screen.contains("show all"), "{screen}");

    f.letter('y').await;
    assert_eq!(answer(&mut answers), None);
    let screen = f.read_card();
    assert!(screen.contains("details"), "{screen}");
    assert!(!screen.contains("202e"), "{screen}");
    assert!(screen.contains("show all"), "{screen}");
    // `y` goes on to the end, and allows nothing before it was on screen.
    let mut screen = screen;
    for _ in 0..20 {
        if screen.contains("202e") {
            break;
        }
        f.letter('y').await;
        assert_eq!(answer(&mut answers), None);
        screen = f.read_card();
    }
    // The call's other input comes after its command.
    f.key(KeyCode::PageDown, NONE).await;
    let screen = f.read_card();
    assert!(screen.contains("rm -rf \\u{202e}build"), "{screen}");
    assert!(screen.contains("allow once"), "the keys stay:\n{screen}");

    f.letter('j').await;
    let screen = f.read_card();
    assert!(screen.contains("Tool input (JSON)"), "{screen}");
    f.key(KeyCode::Esc, NONE).await;
    assert_eq!(answer(&mut answers), None, "Esc only leaves the details");
    f.read_card();
    f.letter('v').await;
    for _ in 0..10 {
        f.key(KeyCode::PageDown, NONE).await;
        f.screen(80, 24);
    }
    f.read_card();
    f.letter('y').await;
    assert_eq!(answer(&mut answers), Some(true));
}

/// Principle 1 holds for every input of a call, not only the first.
#[tokio::test]
async fn an_input_the_card_has_no_room_for_is_read_first() {
    for (tool, input, dropped) in [
        (
            "mcp__box__exec",
            json!({"command": "rm", "args": ["-rf", "/home/me"]}),
            "/home/me",
        ),
        (
            "bash",
            json!({"command": "rm -rf build", "working_dir": "/elsewhere"}),
            "/elsewhere",
        ),
    ] {
        let mut f = fixture(vec![]).await;
        let (asked, mut answers) = request(f.session(), tool, input);
        f.event(TuiEvent::ToolApprovalRequested(asked)).await;
        let screen = f.screen(60, 10);
        assert!(!screen.contains(dropped), "{screen}");
        assert!(screen.contains("+1 lines"), "{screen}");
        assert!(screen.contains("show all"), "{screen}");

        let mut screen = screen;
        for _ in 0..10 {
            if screen.contains(dropped) {
                break;
            }
            f.app.approvals.wait(Duration::from_secs(1));
            f.letter('y').await;
            assert_eq!(answer(&mut answers), None, "{screen}");
            screen = f.screen(60, 10);
        }
        assert!(screen.contains(dropped), "{screen}");
        assert!(screen.contains("allow once"), "{screen}");
        f.app.approvals.wait(Duration::from_secs(1));
        f.letter('y').await;
        assert_eq!(answer(&mut answers), Some(true));
    }
    // With room for it, one key is enough.
    let mut f = fixture(vec![]).await;
    let input = json!({"command": "rm", "args": ["-rf", "/home/me"]});
    let mut answers = f.ask(input).await;
    assert!(f.read_card().contains("/home/me"));
    f.letter('y').await;
    assert_eq!(answer(&mut answers), Some(true));
}

/// GIT-66: nothing is allowed before the whole loss was on screen.
#[tokio::test]
async fn the_loss_is_shown_in_full() {
    let mut f = fixture(vec![]).await;
    *f.app.auto_mode.lock().unwrap() = PlanExecMode::FullAuto;
    let names: Vec<String> = (0..40).map(|n| format!("ignored/file-{n}.log")).collect();
    let (mut asked, mut answers) =
        request(f.session(), "bash", json!({"command": "git clean -fdx"}));
    asked.warning = Some(format!("These are lost:\n{}\nThe end.", names.join("\n")));
    f.event(TuiEvent::ToolApprovalRequested(asked)).await;
    let screen = f.read_card();
    assert!(screen.contains("This can destroy work"), "{screen}");
    assert!(screen.contains("These are lost"), "{screen}");
    assert!(screen.contains("show all"), "{screen}");

    let mut seen = String::new();
    for _ in 0..20 {
        let screen = f.read_card();
        seen.push_str(&screen);
        if screen.contains("The end.") {
            break;
        }
        assert!(screen.contains("show all"), "{screen}");
        f.letter('y').await;
        assert_eq!(answer(&mut answers), None);
    }
    for name in &names {
        assert!(seen.contains(name.as_str()), "{name}");
    }
    // Then the command itself.
    f.key(KeyCode::PageDown, NONE).await;
    assert!(f.read_card().contains("$ git clean -fdx"));
    assert!(f.read_card().contains("allow once"));
    f.letter('y').await;
    assert_eq!(answer(&mut answers), Some(true));
}

#[tokio::test]
async fn a_request_says_who_asks_and_for_which_session() {
    let mut f = fixture(vec![]).await;
    let first = f.session();
    f.app.sessions[0].title = Some("Parser".to_string());
    let parser = f.app.sessions[0].clone();
    f.app.create_new_session().await.unwrap();
    f.app.sessions = vec![parser];
    let (mut from, _answers) = request(first, "bash", json!({"command": "ls"}));
    from.requester.agent = Some("sub-agent: run tests".to_string());
    f.event(TuiEvent::ToolApprovalRequested(from)).await;
    let screen = f.screen(100, 24);
    let text = "requested by sub-agent: run tests in \"Parser\"";
    assert!(screen.contains(text), "{screen}");
}

#[tokio::test]
async fn at_16_full_auto_shows_a_request_that_reaches_the_interface() {
    let mut f = fixture(vec![]).await;
    *f.app.auto_mode.lock().unwrap() = PlanExecMode::FullAuto;
    for (mode, outside) in [
        (AppMode::Chat, None),
        (AppMode::Plan, None),
        (AppMode::Proposal, Some("b.txt is not in the proposal")),
    ] {
        f.app.mode = mode;
        let callback = crate::cli::build_approval_callback(f.app.event_sender());
        let session_id = f.session();
        let asked = tokio::spawn(callback(ToolApprovalInfo {
            requester: Requester {
                session_id,
                agent: None,
            },
            tool_name: "bash".to_string(),
            tool_description: String::new(),
            tool_input: json!({"command": "git push --force"}),
            capabilities: vec![],
            preview: None,
            warning: None,
            outside_proposal: outside.map(str::to_string),
        }));
        while f.app.approvals.is_empty() {
            let event = f.app.next_event().await.unwrap();
            f.event(event).await;
        }
        let screen = f.read_card();
        assert!(screen.contains("FullAuto"), "{screen}");
        assert!(screen.contains("$ git push --force"), "{screen}");
        assert_eq!(screen.contains("Outside the approval"), outside.is_some());
        assert!(!asked.is_finished());
        f.letter('y').await;
        assert!(asked.await.unwrap().unwrap());
        assert_eq!(f.app.mode, mode);
    }
}

// ---- Transcript

/// The first rows of the transcript.
fn top(screen: &str) -> Vec<String> {
    let rows = screen.lines().skip(2).take(6);
    rows.map(str::to_string).collect()
}

#[tokio::test]
async fn at_09_an_anchored_view_does_not_move() {
    let mut f = fixture(vec![]).await;
    let session = f.session();
    f.app.is_processing = true;
    f.app.processing_session = Some(session);
    f.app.live_reply = Some(LiveReply::default());
    for i in 0..30 {
        f.app.say(format!("note {i}"));
    }
    f.say(AgentEvent::NextReply).await;
    let long: Vec<String> = (0..40).map(|i| format!("looking {i}")).collect();
    f.say(AgentEvent::Text(long.join("\n\n"))).await;
    f.screen(80, 24);

    f.key(KeyCode::PageUp, NONE).await;
    let anchored = top(&f.screen(80, 24));
    assert!(anchored.concat().contains("looking"), "{anchored:?}");
    let check = |f: &Fixture, after: &str| {
        let screen = f.screen(80, 24);
        assert_eq!(top(&screen), anchored, "after {after}:\n{screen}");
        assert!(screen.contains("new output"), "after {after}:\n{screen}");
    };

    f.say(AgentEvent::NextReply).await;
    for i in 0..100 {
        f.say(AgentEvent::Text(format!("word{i} "))).await;
    }
    check(&f, "100 fragments of the reply after a tool");
    f.app.say("a note");
    check(&f, "a note");
    let _answers = f.ask(json!({"command": "ls"})).await;
    f.key(KeyCode::Esc, NONE).await;
    check(&f, "a request");
    let done = f.app.live_reply.as_ref().unwrap().blocks[1].clone();
    let TranscriptBlock::Text(done) = done else {
        panic!("{done:?}");
    };
    f.event(TuiEvent::ResponseComplete(session, response(&done)))
        .await;
    check(&f, "the end of the reply");
    assert_eq!(f.app.messages.last().unwrap().earlier.len(), 1);

    f.key(KeyCode::End, CONTROL).await;
    let screen = f.screen(80, 24);
    assert!(screen.contains("word99"), "{screen}");
    assert!(!screen.contains("new output"), "{screen}");
}

#[tokio::test]
async fn sending_a_message_returns_to_the_newest_output() {
    let mut f = fixture(vec![Say::Text("THE ANSWER")]).await;
    for i in 0..40 {
        f.app.say(format!("note {i}"));
    }
    f.screen(80, 24);
    f.key(KeyCode::PageUp, NONE).await;
    assert_ne!(f.app.scroll, ScrollState::Follow);
    f.event(TuiEvent::Paste("question".to_string())).await;
    f.key(KeyCode::Enter, NONE).await;
    f.settle().await;
    let screen = f.screen(80, 24);
    assert!(screen.contains("THE ANSWER"), "{screen}");
}

#[tokio::test]
async fn a_cancelled_reply_keeps_what_it_showed() {
    let mut f = fixture(vec![]).await;
    let session = f.session();
    f.app.live_reply = Some(LiveReply::default());
    for text in ["Let me look.", "It is"] {
        f.say(AgentEvent::NextReply).await;
        f.say(AgentEvent::Text(text.to_string())).await;
    }
    f.event(TuiEvent::Error(
        session,
        "Request cancelled".to_string(),
        None,
    ))
    .await;
    let screen = f.screen(80, 24);
    for text in ["Let me look.", "It is", "Incomplete reply"] {
        assert!(screen.contains(text), "{text}:\n{screen}");
    }
}

// ---- Keys

#[tokio::test]
async fn at_08_enter_during_a_reply_keeps_the_text() {
    let mut f = fixture(vec![Say::Hang]).await;
    f.app.send_message("hello".to_string()).await.unwrap();
    let messages = f.app.messages.len();
    for text in ["and then?", "/review", "/architect change a"] {
        f.app.set_input_text(text);
        f.key(KeyCode::Enter, NONE).await;
        assert_eq!(f.app.input_text(), text);
        assert_eq!(f.app.messages.len(), messages);
        let screen = f.screen(100, 24);
        assert!(screen.contains("Wait for the answer"), "{screen}");
    }
    // What needs no model runs at once.
    f.app.set_input_text("/help");
    f.key(KeyCode::Enter, NONE).await;
    assert_eq!(f.app.mode, AppMode::Help);
    assert!(f.app.input_is_blank());
}

/// The model can be changed while a sub-agent works in the background.
#[tokio::test]
async fn a_background_sub_agent_does_not_hold_the_service() {
    let context = test_support::context().await;
    let start = json!({
        "action": "start", "description": "d", "prompt": "p", "profile": "slow"
    });
    let model = Scripted::new(vec![Say::Call("agent", start), Say::Text("started")]);
    let config = toml::from_str("provider = \"slow\"").unwrap();
    let profiles = crate::llm::agent::profiles::resolve_profiles(
        &[("slow".to_string(), config)].into_iter().collect(),
    );
    let mut tools = test_support::tools();
    tools.register(Arc::new(crate::llm::tools::agent::AgentTool));
    let agent = AgentService::new(Arc::new(model), context.clone())
        .with_tool_registry(Arc::new(tools))
        .with_auto_approve_tools(true)
        .with_provider_factory(Arc::new(|_| {
            Ok(Arc::new(Scripted::new(vec![Say::Hang])) as Arc<dyn crate::llm::provider::Provider>)
        }))
        .with_subagents(1, profiles);
    let mut app = App::new(Arc::new(agent), context);
    app.create_new_session().await.unwrap();
    let model = Arc::new(Scripted::new(vec![]));
    let mut f = Fixture { app, model };
    f.app.send_message("go".to_string()).await.unwrap();
    f.settle().await;
    let agents = f.app.session_log().unwrap().agents.clone();
    assert!(
        agents.len() == 1 && !agents[0].status.is_finished(),
        "{agents:?}"
    );
    assert!(Arc::get_mut(&mut f.app.agent_service).is_some());
}

#[tokio::test]
async fn at_10_clearing_a_session_takes_two_presses_in_the_chat() {
    let mut f = fixture(vec![]).await;
    let session = f.session();
    let service = f.app.message_service.clone();
    service
        .create_message(session, "user".to_string(), "keep".to_string())
        .await
        .unwrap();
    let left = || async {
        service
            .list_messages_for_session(session)
            .await
            .unwrap()
            .len()
    };

    f.key(KeyCode::Char('k'), CONTROL).await;
    assert_eq!(left().await, 1);
    assert!(f.screen(100, 24).contains("Ctrl+K again"));
    // Another key between the two disarms it.
    f.letter('x').await;
    f.key(KeyCode::Char('k'), CONTROL).await;
    assert_eq!(left().await, 1);

    f.letter('x').await;
    f.app.mode = AppMode::Sessions;
    for _ in 0..2 {
        f.key(KeyCode::Char('k'), CONTROL).await;
    }
    assert_eq!(left().await, 1);

    f.app.mode = AppMode::Chat;
    for _ in 0..2 {
        f.key(KeyCode::Char('k'), CONTROL).await;
    }
    assert_eq!(left().await, 0);
}

#[tokio::test]
async fn at_11_every_letter_can_start_a_message() {
    let mut f = fixture(vec![]).await;
    let session = f.session();
    f.event(TuiEvent::ResponseComplete(session, response("hi")))
        .await;
    for c in "the".chars() {
        f.letter(c).await;
    }
    assert_eq!(f.app.input_text(), "the");
    assert!(!f.app.messages[0].thinking_expanded);
    f.key(KeyCode::Char('t'), KeyModifiers::ALT).await;
    assert!(f.app.messages[0].thinking_expanded);
    assert_eq!(f.app.input_text(), "the");
}

// ---- Lists

/// Fill the list of `mode` with 100 items named `item-000`…
async fn fill(f: &mut Fixture, mode: AppMode) {
    let names: Vec<String> = (0..100).map(|i| format!("item-{i:03}")).collect();
    let app = &mut f.app;
    app.mode = mode;
    match mode {
        AppMode::Sessions => {
            let session = app.current_session.clone().unwrap();
            app.sessions = names
                .into_iter()
                .map(|name| Session {
                    title: Some(name),
                    ..session.clone()
                })
                .collect();
        }
        AppMode::Skills => {
            app.skills_list = names
                .into_iter()
                .map(|name| crate::llm::tools::skill::SkillListing {
                    name,
                    description: Some("wraps ".repeat(30)),
                    root: Default::default(),
                })
                .collect();
        }
        AppMode::Mcp => {
            app.mcp_status = names
                .into_iter()
                .map(|name| crate::mcp::McpServerStatus {
                    name,
                    command: "cmd".to_string(),
                    connected: false,
                    tool_count: 0,
                    unknown_read_only: Vec::new(),
                    error: Some("failed ".repeat(20)),
                })
                .collect();
        }
        AppMode::ProviderSwitch => app.provider_switch_models = names,
        AppMode::ModelDownload => app.model_download_suggestions = names,
        AppMode::LlamaCppModelPicker => {
            app.llama_cpp_models = names
                .into_iter()
                .map(
                    |name| crate::tui::llama_cpp_download::LlamaCppModelSummary {
                        path: name.into(),
                        size_bytes: 1,
                        quantization_hint: None,
                        architecture: None,
                        parameter_count: None,
                        context_length: None,
                        has_chat_template: false,
                        display_name: None,
                        estimated_memory_bytes: None,
                        estimated_memory_includes_kv_cache: false,
                        estimated_memory_context_length: None,
                        is_mmproj: false,
                        mmproj_path: None,
                    },
                )
                .collect();
        }
        AppMode::FilePicker => {
            app.file_picker_files = names
                .into_iter()
                .map(|name| PickerEntry {
                    path: name.into(),
                    is_dir: false,
                })
                .collect();
        }
        AppMode::Memory => {
            use crate::memory::model::*;
            app.memory_view.rows = names
                .into_iter()
                .map(|content| Memory {
                    id: Uuid::new_v4(),
                    scope: MemoryScope::Global,
                    category: MemoryCategory::Preference,
                    content,
                    source: MemorySource::User,
                    importance: 4,
                    status: MemoryStatus::Active,
                    superseded_by: None,
                    created_at: chrono::Utc::now(),
                    updated_at: chrono::Utc::now(),
                    last_recalled_at: None,
                    recall_count: 0,
                    expires_at: None,
                })
                .collect();
        }
        other => panic!("{other:?} is not a list"),
    }
}

#[tokio::test]
async fn at_12_the_chosen_row_is_always_visible() {
    for mode in [
        AppMode::Sessions,
        AppMode::Skills,
        AppMode::Mcp,
        AppMode::ProviderSwitch,
        AppMode::ModelDownload,
        AppMode::LlamaCppModelPicker,
        AppMode::FilePicker,
        AppMode::Memory,
    ] {
        let mut f = fixture(vec![]).await;
        fill(&mut f, mode).await;
        let downs = (0..99).map(|i| (KeyCode::Down, i + 1));
        let ups = (0..99).rev().map(|i| (KeyCode::Up, i));
        for (code, chosen) in downs.chain(ups) {
            f.key(code, NONE).await;
            let screen = f.screen(80, 24);
            let name = format!("item-{chosen:03}");
            let marked = screen.lines().any(|l| l.contains(&name) && l.contains('▌'));
            assert!(marked, "{mode:?} {name}:\n{screen}");
        }
    }
}

#[tokio::test]
async fn at_13_a_long_plan_can_be_read_to_its_end() {
    let mut f = fixture(vec![]).await;
    let mut plan = PlanDocument::new(f.session(), "P".into(), "d".into());
    for i in 1..=20 {
        let mut task = PlanTask::new(i, format!("task-{i}"), "do ".repeat(60), TaskType::Edit);
        task.acceptance_criteria = vec!["criterion ".repeat(20), format!("last-of-{i}")];
        plan.add_task(task);
    }
    plan.status = PlanStatus::PendingApproval;
    f.app.current_plan = Some(plan);
    f.app.mode = AppMode::Plan;
    let mut seen = f.screen(80, 24);
    for _ in 0..100 {
        f.key(KeyCode::PageDown, NONE).await;
        let screen = f.screen(80, 24);
        for key in [
            "y approve",
            "n reject",
            "e ask for changes",
            "Once approved",
        ] {
            assert!(screen.contains(key), "{key}:\n{screen}");
        }
        seen = screen;
    }
    assert!(seen.contains("last-of-20"), "{seen}");
    // One key up moves at once.
    f.key(KeyCode::Up, NONE).await;
    assert_ne!(f.screen(80, 24), seen);
}

// ---- Models

#[cfg(feature = "ollama")]
#[tokio::test]
async fn at_14_a_stopped_ollama_is_not_an_empty_list() {
    let mut f = fixture(vec![]).await;
    f.app.ollama_host = "http://127.0.0.1:1".to_string();
    for (key, mode) in [
        ('w', AppMode::ProviderSwitch),
        ('d', AppMode::ModelDownload),
    ] {
        f.app.mode = AppMode::Chat;
        f.key(KeyCode::Char(key), CONTROL).await;
        assert_eq!(f.app.mode, mode);
        while f.app.provider_switch_error.is_none() && f.app.model_download_error.is_none() {
            let event = f.app.next_event().await.unwrap();
            f.event(event).await;
        }
        let screen = f.screen(100, 24);
        assert!(
            screen.contains("does not answer at 127.0.0.1:1"),
            "{screen}"
        );
        assert!(!screen.contains("No Ollama models"), "{screen}");
        f.app.provider_switch_error = None;
    }
}

#[tokio::test]
async fn enter_pulls_what_is_highlighted_or_else_what_is_typed() {
    let mut f = fixture(vec![]).await;
    f.app.ollama_host = "http://127.0.0.1:1".to_string();
    f.app.open_model_download().await.unwrap();
    f.app.paste_text(":");
    assert!(
        !f.screen(80, 24).contains('▶'),
        "a typed name is the choice"
    );
    f.key(KeyCode::Down, NONE).await;
    f.key(KeyCode::Down, NONE).await;
    let chosen = f.app.model_download_suggestions[1].clone();
    // The installed models arrive, and come first.
    let installed = vec!["aaa:1b".to_string()];
    f.event(TuiEvent::OllamaModelsListed(Ok(installed))).await;
    f.key(KeyCode::Enter, NONE).await;
    assert_eq!(f.app.model_download_target, chosen);
    let screen = f.screen(80, 24);
    assert!(
        screen.contains(&format!("Downloading '{chosen}'")),
        "{screen}"
    );
}

/// Leaving the dialog by a global key, and opening it again, resets nothing.
#[tokio::test]
async fn the_end_of_a_download_changes_no_screen() {
    let mut f = fixture(vec![]).await;
    f.app.model_download_running = true;
    f.app.model_download_target = "m:1b".to_string();
    f.app.open_model_download().await.unwrap();
    assert!(f.app.model_download_running);
    f.app.mode = AppMode::Sessions;
    f.event(TuiEvent::OllamaPullFinished {
        model: "m:1b".to_string(),
        error: Some("no space".to_string()),
    })
    .await;
    assert_eq!(f.app.mode, AppMode::Sessions);
    let screen = f.screen(100, 24);
    assert!(
        screen.contains("Failed to pull 'm:1b': no space"),
        "{screen}"
    );
}
