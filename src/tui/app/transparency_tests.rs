//! Lot 3 of docs/tui-redesign.md: AT-30 to AT-34. That every call of the
//! agent ends is tested in `llm/agent/service/event_tests.rs`.

use super::*;
use crate::llm::agent::test_support::{self, read, write, Say, Scripted};
use crate::llm::agent::{Requester, ToolOutcome, ToolStatus};
use crate::llm::tools::{FileChange, SubAgentReport, SubAgentStatus};
use crate::tui::events::{ToolApprovalRequest, ToolApprovalResponse};
use crate::tui::render::tests::render_to_string;
use crate::tui::transcript::ToolState;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver};

/// An app on `root`, whose model follows `script` and whose user allows
/// everything.
async fn app(root: &Path, script: Vec<Say>) -> App {
    app_in(test_support::context().await, root, script).await
}

async fn app_in(context: ServiceContext, root: &Path, script: Vec<Say>) -> App {
    let agent = AgentService::new(Arc::new(Scripted::new(script)), context.clone())
        .with_tool_registry(Arc::new(test_support::tools()))
        .with_working_directory(root.to_path_buf())
        .with_approval_callback(Some(test_support::user(true).0));
    let mut app = App::new(Arc::new(agent), context);
    app.working_directory = root.to_path_buf();
    app.create_new_session().await.unwrap();
    app
}

fn session(app: &App) -> Uuid {
    app.current_session.as_ref().unwrap().id
}

async fn say(app: &mut App, session: Uuid, event: AgentEvent) {
    app.handle_event(TuiEvent::Agent(session, event))
        .await
        .unwrap();
}

fn started(id: &str, name: &str, target: &str) -> AgentEvent {
    AgentEvent::ToolStarted {
        call_id: id.to_string(),
        name: name.to_string(),
        target: Some(target.to_string()),
    }
}

fn finished(id: &str, status: ToolStatus) -> AgentEvent {
    AgentEvent::ToolFinished {
        call_id: id.to_string(),
        outcome: ToolOutcome {
            status,
            summary: None,
            diff: None,
            tail: Vec::new(),
            elapsed: Duration::ZERO,
        },
    }
}

async fn settle(app: &mut App) {
    while app.is_processing {
        let event = tokio::time::timeout(Duration::from_secs(20), app.next_event())
            .await
            .expect("the request ends")
            .unwrap();
        app.handle_event(event).await.unwrap();
    }
}

/// The rows of the transcript, without their bar.
fn rows(app: &App) -> Vec<String> {
    let screen = render_to_string(app, 100, 40);
    let rows = screen
        .lines()
        .filter_map(|row| row.trim().strip_prefix("▎"));
    rows.map(|row| row.trim().to_string()).collect()
}

fn at(rows: &[String], text: &str) -> usize {
    let found: Vec<_> = (0..rows.len())
        .filter(|i| rows[*i].contains(text))
        .collect();
    assert_eq!(found.len(), 1, "{text}: {rows:#?}");
    found[0]
}

#[tokio::test]
async fn at_30_a_tool_appears_when_it_starts_and_is_updated_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path(), vec![]).await;
    let session = session(&app);
    app.is_processing = true;
    app.processing_started = Some(std::time::Instant::now());
    let full = dir.path().join("src/parser.rs").display().to_string();
    say(&mut app, session, started("1", "read_file", &full)).await;
    say(&mut app, session, started("2", "bash", "cargo test")).await;

    let before = rows(&app);
    let (first, second) = (
        at(&before, "read src/parser.rs"),
        at(&before, "bash cargo test"),
    );
    assert!(before[first].starts_with('⠋'), "{before:#?}");
    assert_eq!(second, first + 1);
    assert!(render_to_string(&app, 100, 40).contains("running bash"));

    // The last one ends first.
    let outcome = ToolOutcome {
        status: ToolStatus::Failed,
        summary: None,
        diff: None,
        tail: vec!["a".into(), "\u{1b}[31mb".into(), "c".into()],
        elapsed: Duration::from_secs(12),
    };
    let call_id = "2".to_string();
    say(
        &mut app,
        session,
        AgentEvent::ToolFinished { call_id, outcome },
    )
    .await;
    let outcome = ToolOutcome {
        status: ToolStatus::Ok,
        summary: Some("142 lines".into()),
        diff: None,
        tail: Vec::new(),
        elapsed: Duration::ZERO,
    };
    let call_id = "1".to_string();
    say(
        &mut app,
        session,
        AgentEvent::ToolFinished { call_id, outcome },
    )
    .await;
    let after = rows(&app);
    assert_eq!(after[first], "✓ read src/parser.rs · 142 lines");
    assert_eq!(after[second], "✗ bash cargo test · failed · 12s");
    assert_eq!(after[second + 1..second + 4], ["a", "\\u{1b}[31mb", "c"]);

    say(&mut app, session, started("3", "write_file", "x")).await;
    say(&mut app, session, finished("3", ToolStatus::Denied)).await;
    assert!(rows(&app).contains(&"✗ write x · denied".to_string()));

    // One row whatever the width.
    let long = "word ".repeat(60);
    say(&mut app, session, started("4", "bash", &long)).await;
    say(&mut app, session, finished("4", ToolStatus::Denied)).await;
    let screen = render_to_string(&app, 40, 24);
    let row = screen
        .lines()
        .find(|row| row.contains("bash word"))
        .unwrap();
    assert!(row.contains("… · denied"), "{screen}");
}

#[tokio::test]
async fn at_30_many_reads_take_one_row() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path(), vec![]).await;
    let session = session(&app);
    app.is_processing = true;
    for i in 0..3 {
        let id = i.to_string();
        say(
            &mut app,
            session,
            started(&id, "read_file", &format!("f{i}")),
        )
        .await;
        say(&mut app, session, finished(&id, ToolStatus::Ok)).await;
    }
    assert_eq!(
        rows(&app).iter().filter(|r| r.contains("read f")).count(),
        3
    );
    for i in 3..5 {
        let id = i.to_string();
        say(&mut app, session, started(&id, "grep", &format!("g{i}"))).await;
    }
    say(&mut app, session, finished("3", ToolStatus::Ok)).await;
    let shown = rows(&app);
    at(&shown, "✓ 3 reads · 1 search");
    // Not the one in progress.
    at(&shown, "grep g4");
}

#[tokio::test]
async fn at_31_text_and_tools_keep_their_order() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "one\ntwo\n").unwrap();
    let script = vec![
        read("a.txt"),
        write("a.txt", "one\n2\n3\n"),
        Say::Text("Changed it."),
    ];
    let mut app = app(dir.path(), script).await;
    app.send_message("go".into()).await.unwrap();
    // As the model would say something between two tools.
    settle(&mut app).await;
    let shown = rows(&app);
    let read = at(&shown, "✓ read a.txt · 2 lines");
    assert_eq!(at(&shown, "✓ write a.txt · +2 −1"), read + 1);
    assert!(at(&shown, "Changed it.") > read + 1);
    let drawer = render_to_string(&app, 140, 40);
    assert!(drawer.contains("Changed files"), "{drawer}");

    let mut reply = LiveReply::default();
    for event in [
        AgentEvent::NextReply,
        AgentEvent::Text("First".into()),
        started("1", "bash", "one"),
        finished("1", ToolStatus::Ok),
        AgentEvent::NextReply,
        AgentEvent::Text("Second".into()),
        started("1", "bash", "two"),
        finished("1", ToolStatus::Denied),
        // Cancelled there: no end was reported.
        started("2", "bash", "three"),
    ] {
        reply.push(event);
    }
    // The run ends with what it had already said.
    let (blocks, content) = reply.finish("Second\n\nA notice".to_string());
    assert_eq!(content, "A notice");
    let shown: Vec<_> = blocks
        .iter()
        .map(|block| match block {
            TranscriptBlock::Text(text) => text.clone(),
            TranscriptBlock::Tool(tool) => match &tool.state {
                ToolState::Done(o) => format!("{:?} {:?}", tool.target, o.status),
                running => panic!("{running:?}"),
            },
            TranscriptBlock::Log(log) => panic!("{log}"),
        })
        .collect();
    let expected = [
        "First",
        "Some(\"one\") Ok",
        "Second",
        "Some(\"two\") Denied",
        "Some(\"three\") Cancelled",
    ];
    assert_eq!(shown, expected);
}

fn report(description: &str, status: SubAgentStatus) -> SubAgentReport {
    SubAgentReport {
        id: Uuid::from_u128(1),
        description: description.to_string(),
        profile: "general".to_string(),
        status,
        answer: None,
        error: None,
        tools_used: None,
        verification: None,
        usage: None,
    }
}

fn everything() -> Vec<AgentEvent> {
    vec![
        AgentEvent::NextReply,
        AgentEvent::Text("some text".into()),
        started("1", "read_file", "a.txt"),
        finished("1", ToolStatus::Ok),
        AgentEvent::SubAgentChanged(report("look around", SubAgentStatus::Queued)),
        AgentEvent::SubAgentChanged(report("look around", SubAgentStatus::Running)),
        AgentEvent::ContextCompacted {
            before: 42_000,
            after: 9_500,
        },
        AgentEvent::FilesChanged(vec![FileChange {
            path: "deep/inside/the/project/parser.rs".into(),
            added: 6,
            removed: 3,
        }]),
    ]
}

#[tokio::test]
async fn at_32_events_of_another_session_change_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path(), vec![]).await;
    let other = session(&app);
    app.create_new_session().await.unwrap();
    app.say("a note");
    let before = render_to_string(&app, 140, 42);
    for event in everything() {
        say(&mut app, other, event).await;
        assert_eq!(render_to_string(&app, 140, 42), before);
    }

    // What they say of that session is there once it is back on screen.
    app.load_session(other).await.unwrap();
    let screen = render_to_string(&app, 140, 42);
    for text in ["Compactions", "Sub-agents", "Changed files"] {
        assert!(screen.contains(text), "{text}:\n{screen}");
    }
    assert!(!screen.contains("some text"), "{screen}");
}

#[tokio::test]
async fn the_drawer_shows_what_the_session_did() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path(), vec![]).await;
    let session = session(&app);
    let screen = render_to_string(&app, 140, 42);
    for text in ["Compactions", "Sub-agents", "Changed files"] {
        assert!(!screen.contains(text), "{text}:\n{screen}");
    }
    for event in everything().into_iter().chain(everything()) {
        say(&mut app, session, event).await;
    }
    for i in 0..9 {
        let change = FileChange {
            path: dir.path().join(format!("file{i}.rs")),
            added: 1,
            removed: 0,
        };
        say(&mut app, session, AgentEvent::FilesChanged(vec![change])).await;
    }
    let screen = render_to_string(&app, 140, 42);
    for text in ["42.0k → 9.5k tokens", "and 4 more files", "file8.rs"] {
        assert!(screen.contains(text), "{text}:\n{screen}");
    }
    let agent = screen.lines().find(|row| row.contains("look around"));
    assert!(agent.unwrap().contains("running"), "{screen}");
    assert_eq!(screen.matches("look around").count(), 1);

    // The end of a sub-agent in the background, after the reply: no reply
    // comes back to life.
    app.live_reply = None;
    let done = report("look around", SubAgentStatus::Completed);
    say(&mut app, session, AgentEvent::SubAgentChanged(done)).await;
    assert!(app.live_reply.is_none());

    // The same file twice is one row with both changes.
    let log = app.session_log().unwrap();
    let parser = log.files.iter().find(|f| f.path.ends_with("parser.rs"));
    let parser = parser.unwrap();
    assert_eq!((parser.added, parser.removed), (12, 6));
}

fn repository(root: &Path) -> git2::Repository {
    let mut options = git2::RepositoryInitOptions::new();
    options.initial_head("main").unwrap();
    git2::Repository::init_opts(root, &options).unwrap()
}

async fn next_branch(app: &mut App) {
    loop {
        let event = app.next_event().await.unwrap();
        let read = matches!(event, TuiEvent::GitBranch(..));
        app.handle_event(event).await.unwrap();
        if read {
            return;
        }
    }
}

#[tokio::test]
async fn the_header_names_the_branch() {
    let dir = tempfile::tempdir().unwrap();
    let repository = repository(dir.path());
    let mut app = app(dir.path(), vec![]).await;
    app.refresh_branch();
    next_branch(&mut app).await;
    let header = |app: &App, width| {
        let screen = render_to_string(app, width, 30);
        screen.lines().next().unwrap().to_string()
    };
    assert!(header(&app, 80).contains("◆ crustly  main"));
    assert!(!header(&app, 50).contains("main"));

    // A command that may have changed it has it read again; a read does not.
    let session = session(&app);
    app.is_processing = true;
    repository.set_head("refs/heads/topic").unwrap();
    say(&mut app, session, started("1", "read_file", "a")).await;
    say(&mut app, session, finished("1", ToolStatus::Ok)).await;
    let readings = app.branch_readings;
    say(&mut app, session, started("2", "bash", "git switch topic")).await;
    say(&mut app, session, finished("2", ToolStatus::Ok)).await;
    assert_eq!(app.branch_readings, readings + 1);
    next_branch(&mut app).await;
    assert!(header(&app, 80).contains("◆ crustly  topic"));

    // An older reading that arrives late counts for nothing.
    let late = TuiEvent::GitBranch(readings, Some("main".into()));
    app.handle_event(late).await.unwrap();
    assert_eq!(app.git_branch.as_deref(), Some("topic"));
}

/// AT-33: what is drawn depends on the application alone, and the code that
/// draws has no way to read anything else.
#[tokio::test]
async fn at_33_drawing_reads_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let repository = repository(dir.path());
    std::fs::write(dir.path().join("a.txt"), "one\n").unwrap();
    let mut app = app(dir.path(), vec![]).await;
    let session = session(&app);
    app.refresh_branch();
    next_branch(&mut app).await;
    for event in everything() {
        say(&mut app, session, event).await;
    }
    let input = json!({"path": "a.txt", "content": "two\n"});
    let _answers = ask(&mut app, "write_file", input).await;
    app.approvals.wait(crate::tui::approvals::TYPING_DELAY);
    let draw = |app: &App| {
        // Time passes between two frames.
        let clock = regex::Regex::new(r"\b4:\d\d\b").unwrap();
        let screen = render_to_string(app, 140, 42);
        clock.replace_all(&screen, "4:00").into_owned()
    };
    let before = draw(&app);
    repository.set_head("refs/heads/other").unwrap();
    std::fs::remove_file(dir.path().join("a.txt")).unwrap();
    assert_eq!(draw(&app), before);

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tui");
    let mut sources = vec![root.join("transcript.rs"), root.join("review.rs")];
    for entry in std::fs::read_dir(root.join("render")).unwrap() {
        sources.push(entry.unwrap().path());
    }
    for source in sources.iter().filter(|path| path.is_file()) {
        let code = std::fs::read_to_string(source).unwrap();
        let code = code.split("#[cfg(test)]\nmod tests {").next().unwrap();
        for reads in [
            "std::fs",
            "tokio::fs",
            "File::open",
            ".exists()",
            ".is_file()",
            "canonicalize",
            "git2",
            "git_branch(",
            "Command::new",
            "sqlx",
            "_service.list",
            "_service.get",
            "keyring",
        ] {
            assert!(!code.contains(reads), "{} has {reads}", source.display());
        }
    }
}

#[tokio::test]
async fn at_34_a_reloaded_session_shows_one_line_for_its_tools() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "output-to-keep-out\n").unwrap();
    let script = vec![
        read("a.txt"),
        write("a.txt", "argument-to-keep-out\n"),
        Say::Text("Changed it."),
    ];
    let context = test_support::context().await;
    let mut app = app_in(context.clone(), dir.path(), script).await;
    app.send_message("go".into()).await.unwrap();
    settle(&mut app).await;
    let session = session(&app);
    app.load_session(session).await.unwrap();
    let shown = rows(&app);
    let log = at(&shown, "tools  read_file a.txt; write_file a.txt");
    assert!(at(&shown, "Changed it.") > log);
    let narrow = render_to_string(&app, 40, 24);
    assert_eq!(narrow.matches("read_file").count(), 1, "{narrow}");
    assert!(narrow.contains('…'), "{narrow}");

    let pool = context.pool();
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tool_executions")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    let stored: Vec<(String, Option<String>)> =
        sqlx::query_as("SELECT content, tool_log FROM messages")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert!(!format!("{stored:?}").contains("to-keep-out"), "{stored:?}");
}

type Answers = UnboundedReceiver<ToolApprovalResponse>;

async fn ask(app: &mut App, tool: &str, input: Value) -> Answers {
    let (response_tx, answers) = unbounded_channel();
    let request = ToolApprovalRequest {
        request_id: Uuid::new_v4(),
        requester: Requester {
            session_id: session(app),
            agent: None,
        },
        tool_name: tool.to_string(),
        tool_description: "Does things".to_string(),
        tool_input: input,
        capabilities: vec!["WriteFiles".to_string()],
        preview: None,
        diff: None,
        outside_proposal: None,
        warning: None,
        response_tx,
    };
    let event = TuiEvent::ToolApprovalRequested(request);
    app.handle_event(event).await.unwrap();
    answers
}

async fn details(app: &mut App) -> String {
    render_to_string(app, 80, 40);
    app.approvals.wait(crate::tui::approvals::TYPING_DELAY);
    let key = KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE);
    app.handle_event(TuiEvent::Key(key)).await.unwrap();
    render_to_string(app, 80, 40)
}

#[tokio::test]
async fn the_details_of_a_write_are_a_diff() {
    let dir = tempfile::tempdir().unwrap();
    let old: String = (1..=12).map(|n| format!("line {n}\n")).collect();
    std::fs::write(dir.path().join("a.txt"), old).unwrap();
    let edit = json!({"path": "a.txt", "old_string": "line 9\n", "new_string": "nine\nmore\n"});
    let create = json!({"path": "new.txt", "content": "hello\n"});
    let cases = [
        (
            "edit_file",
            edit,
            vec!["Changes +2 −1", "9 − line 9", "9 + nine", "10 + more"],
        ),
        ("write_file", create, vec!["Changes +1 −0", "1 + hello"]),
    ];
    for (tool, input, texts) in cases {
        let mut app = app(dir.path(), vec![]).await;
        let _answers = ask(&mut app, tool, input).await;
        let card = render_to_string(&app, 80, 24);
        assert!(card.contains(texts[0]), "{card}");
        let screen = details(&mut app).await;
        for text in &texts {
            assert!(screen.contains(text), "{text}:\n{screen}");
        }
        assert!(!screen.contains("new_string"), "{screen}");
        assert!(!screen.contains("line 1 "), "{screen}");
    }
}

/// What cannot be shown as a diff is shown as it was asked.
#[tokio::test]
async fn without_a_diff_the_details_show_the_parameters() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "one\n").unwrap();
    std::fs::write(dir.path().join("b.bin"), [0xff, 0xfe, 0]).unwrap();
    for (tool, input) in [
        (
            "edit_file",
            json!({"path": "a.txt", "old_string": "none", "new_string": "the-text"}),
        ),
        (
            "edit_file",
            json!({"path": "gone.txt", "old_string": "a", "new_string": "the-text"}),
        ),
        (
            "write_file",
            json!({"path": "../out.txt", "content": "the-text"}),
        ),
        (
            "write_file",
            json!({"path": "b.bin", "content": "the-text"}),
        ),
        ("write_file", json!({"path": ".", "content": "the-text"})),
        (
            "other_tool",
            json!({"path": "a.txt", "content": "the-text"}),
        ),
    ] {
        let mut app = app(dir.path(), vec![]).await;
        let _answers = ask(&mut app, tool, input.clone()).await;
        let screen = details(&mut app).await;
        assert!(screen.contains("the-text"), "{input}:\n{screen}");
        assert!(!screen.contains("Changes "), "{input}:\n{screen}");
    }
}

#[tokio::test]
async fn an_error_keeps_its_category() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path(), vec![Say::Error]).await;
    app.send_message("go".into()).await.unwrap();
    settle(&mut app).await;
    let category = crate::llm::provider::ErrorCategory::Request;
    assert_eq!(app.last_error_category, Some(category));
}
