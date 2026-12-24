//! Lot 2b of docs/tui-redesign.md: AT-20, AT-24, AT-28 and AT-29. The others
//! are next to what they test: AT-21 in `layout.rs`, AT-22 in
//! `render/header.rs`, AT-23 in `render/input.rs`, AT-25 in `theme.rs`, AT-26
//! in `render/help.rs`, AT-27 in `llm/agent/authorization/tests.rs`.

use super::*;
use crate::llm::agent::test_support::{self, Say, Scripted};
use crate::plan::{FileOperation, PlanStatus, PlanTask, PlannedFile, TaskType};
use crate::tui::render::tests::render_to_string;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::time::{Duration, Instant};

const NONE: KeyModifiers = KeyModifiers::NONE;

async fn app(script: Vec<Say>) -> App {
    with_model(Arc::new(Scripted::new(script))).await
}

async fn with_model(model: Arc<Scripted>) -> App {
    let context = test_support::context().await;
    let agent = AgentService::new(model, context.clone());
    let mut app = App::new(Arc::new(agent), context);
    let now = chrono::DateTime::parse_from_rfc3339("2026-12-23T15:04:00Z").unwrap();
    let paris = chrono::FixedOffset::east_opt(3600).unwrap();
    app.clock = Some((now.to_utc(), paris));
    app.working_directory = "/work/parser".into();
    app.create_new_session().await.unwrap();
    app
}

async fn press(app: &mut App, code: KeyCode, modifiers: KeyModifiers) {
    let key = TuiEvent::Key(KeyEvent::new(code, modifiers));
    app.handle_event(key).await.unwrap();
}

/// The screen at every size of AT-20.
fn at_every_size(app: &App) -> String {
    let sizes = [
        (40, 10),
        (60, 16),
        (80, 24),
        (109, 30),
        (110, 30),
        (140, 42),
    ];
    let mut out = String::new();
    for (width, height) in sizes {
        out.push_str(&format!("── {width}×{height}\n"));
        for row in render_to_string(app, width, height).lines() {
            out.push_str(row.trim_end());
            out.push('\n');
        }
    }
    out
}

fn plan(session: Uuid) -> PlanDocument {
    let mut plan = PlanDocument::new(
        session,
        "Accept a trailing comma".into(),
        "The parser refuses the last comma of a list.".into(),
    );
    plan.risks = vec!["Older files may parse differently.".into()];
    let mut parser = PlanTask::new(
        1,
        "Parse the comma".into(),
        "Skip a comma before `]`.".into(),
        TaskType::Edit,
    );
    parser.files = vec![PlannedFile {
        path: "src/parser.rs".into(),
        operation: FileOperation::Modify,
        base_sha256: None,
    }];
    plan.add_task(parser);
    let tests = "Test it".into();
    plan.add_task(PlanTask::new(
        2,
        tests,
        "Three cases.".into(),
        TaskType::Test,
    ));
    plan.status = PlanStatus::PendingApproval;
    plan
}

#[tokio::test]
async fn at_20_the_chat() {
    let mut app = app(vec![Say::Text(
        "The parser stops at the comma. Two changes:\n\n\
         1. skip it in `parse_list`\n2. test it\n\n\
         ```rust\nif self.peek() == Some(',') {\n    self.next();\n}\n```\n",
    )])
    .await;
    app.current_session.as_mut().unwrap().title = Some("Trailing comma".into());
    app.send_message("Why does `[1, 2,]` fail?".into())
        .await
        .unwrap();
    while app.is_processing {
        let event = app.next_event().await.unwrap();
        app.handle_event(event).await.unwrap();
    }
    app.reply_ended = None;
    let now = app.now();
    for message in &mut app.messages {
        message.timestamp = now;
    }
    app.textarea.insert_str("Do it");
    insta::assert_snapshot!(at_every_size(&app));
}

#[tokio::test]
async fn at_20_the_plan() {
    let mut app = app(vec![]).await;
    let session = app.current_session.as_ref().unwrap().id;
    app.current_plan = Some(plan(session));
    app.mode = AppMode::Plan;
    app.auto_mode = Arc::new(Mutex::new(PlanExecMode::AutoPlan));
    insta::assert_snapshot!(at_every_size(&app));
}

#[tokio::test]
async fn at_20_the_sessions() {
    let mut app = app(vec![]).await;
    let now = app.now();
    let session = app.current_session.clone().unwrap();
    let hours = [("Trailing comma", 1), ("Benchmarks", 20), ("Docs", 200)];
    app.sessions = hours
        .map(|(title, ago)| Session {
            id: Uuid::from_u128(ago as u128),
            title: Some(title.to_string()),
            updated_at: now - chrono::Duration::hours(ago),
            token_count: 1200 * ago as i32,
            ..session.clone()
        })
        .to_vec();
    app.current_session = Some(app.sessions[0].clone());
    app.mode = AppMode::Sessions;
    app.selected_session_index = 1;
    insta::assert_snapshot!(at_every_size(&app));
}

/// AT-24: the colours come from the theme.
#[test]
fn at_24_no_screen_names_a_colour() {
    let sources = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tui/render");
    let mut read = 0;
    for file in std::fs::read_dir(sources).unwrap() {
        let path = file.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("Color::"), "{}", path.display());
        read += 1;
    }
    assert!(read > 10);
}

/// The row above the input, as if no time had passed.
fn activity(app: &App) -> String {
    let screen = render_to_string(app, 80, 24);
    let rows: Vec<&str> = screen.lines().collect();
    let input = rows.iter().rposition(|row| row.starts_with('╭')).unwrap();
    let seconds = regex::Regex::new(r"\b\d+s\b").unwrap();
    seconds.replace(rows[input - 1].trim(), "0s").into_owned()
}

#[tokio::test]
async fn at_29_the_activity_row_says_what_ferris_shows() {
    let model = Arc::new(Scripted::new(vec![Say::Hang, Say::Text("Yes.")]));
    let mut app = with_model(model.clone()).await;
    app.say("a note");
    let transcript = |app: &App| -> Vec<String> {
        let screen = render_to_string(app, 80, 24);
        screen.lines().skip(1).take(4).map(str::to_string).collect()
    };
    let before = transcript(&app);
    assert_eq!(activity(&app), "");

    app.send_message("hello".into()).await.unwrap();
    let row = activity(&app);
    assert!(row.starts_with("V("), "{row}");
    assert!(row.contains("thinking  0s · Esc interrupts"), "{row}");

    while model.requests().is_empty() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    press(&mut app, KeyCode::Esc, NONE).await;
    while app.is_processing {
        let event = app.next_event().await.unwrap();
        app.handle_event(event).await.unwrap();
    }
    assert_eq!(activity(&app), "v(x x)v  stopped after 0s");

    app.send_message("again".into()).await.unwrap();
    while app.is_processing {
        let event = app.next_event().await.unwrap();
        app.handle_event(event).await.unwrap();
    }
    assert_eq!(activity(&app), "\\(^ ^)/  done in 0s");
    assert_eq!(transcript(&app), before, "it takes no row");

    let (ended, at, took) = app.reply_ended.unwrap();
    app.reply_ended = Some((ended, at - ENDED_DURATION, took));
    assert_eq!(activity(&app), "");

    app.is_processing = true;
    app.processing_started = Some(Instant::now());
    let session = app.current_session.as_ref().unwrap().id;
    app.show_error("the provider refused".into());
    assert_eq!(activity(&app), "v(x x)v  failed after 0s");
    app.load_session(session).await.unwrap();
    assert_eq!(activity(&app), "");
}

/// A letter typed as the plan opens belongs to the message being written.
#[tokio::test]
async fn a_plan_is_not_decided_by_what_was_being_typed() {
    let mut app = app(vec![]).await;
    let session = app.current_session.as_ref().unwrap().id;
    app.plan_service.create(&plan(session)).await.unwrap();
    for c in ['y', 'n', 'e'] {
        app.mode = AppMode::Chat;
        press(&mut app, KeyCode::Char('p'), KeyModifiers::CONTROL).await;
        assert_eq!(app.mode, AppMode::Plan);
        app.clear_input();
        press(&mut app, KeyCode::Char(c), NONE).await;
        assert_eq!(app.input_text(), c.to_string());
        assert_eq!(app.mode, AppMode::Plan);
        let status = &app.current_plan.as_ref().unwrap().status;
        assert_eq!(*status, PlanStatus::PendingApproval);
    }

    // Read, then sent back: the draft waits for its turn.
    app.set_input_text("my draft");
    app.wait(crate::tui::approvals::TYPING_DELAY);
    press(&mut app, KeyCode::Char('e'), NONE).await;
    assert_eq!(app.mode, AppMode::Chat);
    assert!(app.input_text().contains("Accept a trailing comma"));
    app.clear_input();
    assert_eq!(app.input_text(), "my draft");
}

#[tokio::test]
async fn tab_shows_the_drawer_and_never_enters_the_message() {
    let mut app = app(vec![]).await;
    let shown = |app: &App, width| render_to_string(app, width, 24).contains("/work/parser");
    assert!(!shown(&app, 80));
    press(&mut app, KeyCode::Tab, NONE).await;
    assert!(shown(&app, 80));
    press(&mut app, KeyCode::Esc, NONE).await;
    assert!(!shown(&app, 80));

    app.drawer = None;
    assert!(shown(&app, 120));
    press(&mut app, KeyCode::Char('t'), KeyModifiers::CONTROL).await;
    assert!(!shown(&app, 120), "the choice of the user wins");

    app.textarea.insert_str("text");
    press(&mut app, KeyCode::Tab, NONE).await;
    assert_eq!(app.input_text(), "text");
    assert!(!shown(&app, 120));

    app.drawer = None;
    render_to_string(&app, 50, 12);
    press(&mut app, KeyCode::Char('t'), KeyModifiers::CONTROL).await;
    assert_eq!(app.notice(), Some("The details need a larger terminal"));
    assert_eq!(app.drawer, None);
}

#[tokio::test]
async fn a_long_error_can_be_read_in_the_transcript() {
    let mut app = app(vec![]).await;
    let error = format!("{}THE CAUSE", "it went wrong because ".repeat(8));
    app.show_error(error);
    let screen = render_to_string(&app, 80, 24);
    assert!(screen.contains("THE CAUSE"), "{screen}");
    assert!(screen.contains("Interactive"), "the mode stays:\n{screen}");
}

/// Up browses the history only from the first row, as wrapped on screen.
#[tokio::test]
async fn arrows_move_inside_a_wrapped_draft_first() {
    let mut app = app(vec![]).await;
    app.input_history = vec!["an older message".into()];
    let draft = "word ".repeat(40);
    app.textarea.insert_str(&draft);
    render_to_string(&app, 80, 24);
    for _ in 0..2 {
        press(&mut app, KeyCode::Up, NONE).await;
        assert_eq!(app.input_text(), draft);
    }
    press(&mut app, KeyCode::Up, NONE).await;
    assert_eq!(app.input_text(), "an older message");
}

/// Every screen, with something on it.
async fn every_screen() -> Vec<(AppMode, App)> {
    let mut screens = Vec::new();
    for mode in [
        AppMode::Chat,
        AppMode::Plan,
        AppMode::Sessions,
        AppMode::Help,
        AppMode::Settings,
        AppMode::Models,
        AppMode::ModelInfo,
        AppMode::ProjectText,
        AppMode::Skills,
        AppMode::Mcp,
        AppMode::Memory,
        AppMode::Attachments,
        AppMode::GitReview,
        AppMode::Verify,
        AppMode::Proposal,
        AppMode::ProjectInit,
    ] {
        let mut app = app(vec![Say::Text("1. one\n- two\n\n```rust\nlet a = 1;\n```")]).await;
        app.send_message("hello".into()).await.unwrap();
        while app.is_processing {
            let event = app.next_event().await.unwrap();
            app.handle_event(event).await.unwrap();
        }
        app.say("✓ done · 3 → 4");
        let session = app.current_session.as_ref().unwrap().id;
        app.current_plan = Some(plan(session));
        app.mcp_status = vec![crate::mcp::McpServerStatus {
            server: crate::config::McpServerConfig {
                name: "files".into(),
                command: "files-mcp".into(),
                ..Default::default()
            },
            connected: true,
            tools: vec!["mcp__files__read".into()],
            ..Default::default()
        }];
        app.load_sessions().await.unwrap();
        app.mode = mode;
        screens.push((mode, app));
    }
    screens
}

#[tokio::test]
async fn at_42_ascii_draws_no_other_symbol() {
    for (mode, mut app) in every_screen().await {
        app.theme.ascii = true;
        for (width, height) in [(40, 10), (60, 16), (80, 24), (140, 42)] {
            let draw = |app: &App| {
                let screen = render_to_string(app, width, height);
                assert!(screen.is_ascii(), "{mode:?} {width}×{height}\n{screen}");
            };
            draw(&app);
            app.filter.typing = true;
            draw(&app);
            app.filter.typing = false;
            app.is_processing = true;
            app.drawer = Some(true);
            draw(&app);
            app.is_processing = false;
        }
    }
}

/// What people and files say is not the interface's to change.
#[tokio::test]
async fn at_42_ascii_leaves_messages_alone() {
    let mut app = app(vec![Say::Text("a → b, `c → d`\n\n```\ne → f\n```")]).await;
    app.theme.ascii = true;
    app.send_message("1 → 2".into()).await.unwrap();
    while app.is_processing {
        let event = app.next_event().await.unwrap();
        app.handle_event(event).await.unwrap();
    }
    app.set_input_text("3 → 4");
    let screen = render_to_string(&app, 80, 24);
    for text in ["1 → 2", "a → b", "`c → d`", "e → f", "3 → 4"] {
        assert!(screen.contains(text), "{text}\n{screen}");
    }
}

#[tokio::test]
async fn at_42_without_colour_a_state_is_still_told() {
    use ratatui::style::{Color, Modifier};
    for (mode, mut app) in every_screen().await {
        app.theme = Theme::NO_COLOR;
        let backend = ratatui::backend::TestBackend::new(80, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal
            .draw(|f| super::super::render::render(f, &app))
            .unwrap();
        let cells = &terminal.backend().buffer().content;
        let plain = |c: &ratatui::buffer::Cell| (c.fg, c.bg) == (Color::Reset, Color::Reset);
        assert!(cells.iter().all(plain), "{mode:?}");
        // The mode, in the last row, and the chosen row of a list.
        let reversed = |c: &&ratatui::buffer::Cell| c.modifier.contains(Modifier::REVERSED);
        assert!(
            cells.iter().rev().take(80).any(|c| reversed(&c)),
            "{mode:?}"
        );
        if matches!(mode, AppMode::Sessions | AppMode::Settings | AppMode::Mcp) {
            assert!(
                cells.iter().rev().skip(80).any(|c| reversed(&c)),
                "{mode:?}"
            );
        }
    }
}

#[tokio::test]
async fn still_animations_show_one_frame() {
    let mut app = app(vec![Say::Hang]).await;
    let mut config = crate::config::Config::default();
    config.ui.animations = false;
    app.set_config(Arc::new(config));
    app.send_message("hello".into()).await.unwrap();
    let mut frames = std::collections::BTreeSet::new();
    for _ in 0..40 {
        app.handle_event(TuiEvent::Tick).await.unwrap();
        let row = activity(&app);
        frames.insert(row.split("  ").next().unwrap().to_string());
    }
    assert_eq!(frames.len(), 1, "{frames:?}");
}

#[tokio::test]
async fn the_wheel_scrolls_and_answers_nothing() {
    let mut app = app(vec![]).await;
    app.say("line\n\n".repeat(60));
    render_to_string(&app, 80, 24);
    app.handle_event(TuiEvent::Wheel { up: true })
        .await
        .unwrap();
    assert_ne!(app.scroll, ScrollState::Follow);
    app.set_input_text("draft");
    app.handle_event(TuiEvent::Wheel { up: false })
        .await
        .unwrap();
    assert_eq!(app.scroll, ScrollState::Follow);
    assert_eq!(app.input_text(), "draft", "not the history");

    app.mode = AppMode::Settings;
    app.handle_event(TuiEvent::Wheel { up: false })
        .await
        .unwrap();
    assert_eq!(app.settings.selected, 1);
}
