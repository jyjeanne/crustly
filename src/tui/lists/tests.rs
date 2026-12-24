use super::*;
use crate::tui::render::tests::{render_to_string, test_app};

async fn press(app: &mut App, code: KeyCode) {
    app.handle_key_event(code.into()).await.unwrap();
}

async fn typed(app: &mut App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c)).await;
    }
}

/// An app on the sessions screen, with one session per title.
async fn with_sessions(titles: &[&str]) -> App {
    let mut app = test_app().await;
    for title in titles {
        app.create_new_session().await.unwrap();
        let id = app.current_session.as_ref().unwrap().id;
        let title = Some(title.to_string());
        app.session_service
            .update_session_title(id, title)
            .await
            .unwrap();
    }
    app.switch_mode(AppMode::Sessions).await.unwrap();
    app
}

fn titles(app: &App) -> Vec<String> {
    let shown = app.shown_sessions().into_iter();
    let mut titles: Vec<_> = shown.filter_map(|s| s.title.clone()).collect();
    titles.sort();
    titles
}

#[tokio::test]
async fn a_filter_narrows_the_list_until_escape() {
    let mut app = with_sessions(&["Parser", "Docs", "parse errors"]).await;
    press(&mut app, KeyCode::Char('/')).await;
    typed(&mut app, "PARSx").await;
    press(&mut app, KeyCode::Backspace).await;
    assert_eq!(titles(&app), ["Parser", "parse errors"]);
    press(&mut app, KeyCode::Enter).await;
    let screen = render_to_string(&app, 80, 24);
    assert!(!screen.contains("Docs"), "{screen}");
    assert!(screen.contains("1/2"), "{screen}");
    press(&mut app, KeyCode::Esc).await;
    assert_eq!(app.mode, AppMode::Sessions);
    assert_eq!(titles(&app).len(), 3);
    press(&mut app, KeyCode::Esc).await;
    assert_eq!(app.mode, AppMode::Chat);
}

/// The list is read page by page; a filter looks at all of it.
#[tokio::test]
async fn a_filter_finds_a_session_that_was_not_read_yet() {
    let mut app = test_app().await;
    let all: Vec<String> = (0..230).map(|n| format!("s-{n:03}")).collect();
    for title in &all {
        let title = Some(title.clone());
        app.session_service.create_session(title).await.unwrap();
    }
    app.switch_mode(AppMode::Sessions).await.unwrap();
    let read = titles(&app);
    let unread = all.iter().find(|title| !read.contains(title)).unwrap();
    press(&mut app, KeyCode::Char('/')).await;
    typed(&mut app, unread).await;
    assert_eq!(titles(&app), [unread.as_str()]);
    let screen = render_to_string(&app, 80, 24);
    assert!(screen.contains(unread.as_str()), "{screen}");
}

#[tokio::test]
async fn a_session_is_renamed_on_its_row() {
    let mut app = with_sessions(&["Parser"]).await;
    press(&mut app, KeyCode::Char('e')).await;
    typed(&mut app, " 2").await;
    // Shortcuts of the screen are text meanwhile.
    typed(&mut app, "xn").await;
    let screen = render_to_string(&app, 80, 24);
    assert!(screen.contains("Parser 2xn█"), "{screen}");
    press(&mut app, KeyCode::Enter).await;
    assert_eq!(titles(&app), ["Parser 2xn"]);
    let current = app.current_session.as_ref().unwrap();
    assert_eq!(current.title.as_deref(), Some("Parser 2xn"));

    press(&mut app, KeyCode::Char('e')).await;
    typed(&mut app, "!").await;
    press(&mut app, KeyCode::Esc).await;
    assert_eq!(titles(&app), ["Parser 2xn"]);
}

#[tokio::test]
async fn a_session_is_archived_before_it_can_be_deleted() {
    let mut app = with_sessions(&["Parser", "Docs"]).await;
    press(&mut app, KeyCode::Char('/')).await;
    typed(&mut app, "parser").await;
    press(&mut app, KeyCode::Enter).await;
    press(&mut app, KeyCode::Char('x')).await;
    press(&mut app, KeyCode::Esc).await;
    assert_eq!(titles(&app), ["Docs"]);

    press(&mut app, KeyCode::Char('v')).await;
    assert_eq!(titles(&app), ["Parser"]);
    press(&mut app, KeyCode::Char('u')).await;
    assert_eq!(titles(&app).len(), 0);
    press(&mut app, KeyCode::Char('v')).await;
    assert_eq!(titles(&app), ["Docs", "Parser"]);

    // Archive both: the one on screen gives its place to a new one.
    press(&mut app, KeyCode::Char('x')).await;
    press(&mut app, KeyCode::Char('x')).await;
    assert_eq!(app.mode, AppMode::Sessions);
    press(&mut app, KeyCode::Char('v')).await;
    assert_eq!(titles(&app), ["Docs", "Parser"]);

    press(&mut app, KeyCode::Delete).await;
    let screen = render_to_string(&app, 80, 24);
    assert!(screen.contains("Delete the session"), "{screen}");
    assert!(screen.contains("deleted for good"), "{screen}");
    // Neither of these is an answer.
    press(&mut app, KeyCode::Enter).await;
    press(&mut app, KeyCode::Down).await;
    assert!(app.confirm.is_some());
    press(&mut app, KeyCode::Char('n')).await;
    assert!(app.confirm.is_none());
    assert_eq!(titles(&app).len(), 2);
    press(&mut app, KeyCode::Delete).await;
    press(&mut app, KeyCode::Char('y')).await;
    assert_eq!(titles(&app).len(), 1);
}

#[tokio::test]
async fn a_session_at_work_is_not_archived() {
    let mut app = with_sessions(&["Parser"]).await;
    let id = app.current_session.as_ref().unwrap().id;
    app.processing_session = Some(id);
    press(&mut app, KeyCode::Char('x')).await;
    assert_eq!(titles(&app), ["Parser"]);
    assert!(app.notice().unwrap().contains("Wait"));
}

#[tokio::test]
async fn sessions_are_read_a_page_at_a_time() {
    let mut app = test_app().await;
    for i in 0..130 {
        app.session_service
            .create_session(Some(format!("s{i}")))
            .await
            .unwrap();
    }
    app.switch_mode(AppMode::Sessions).await.unwrap();
    assert_eq!(app.sessions.len(), 100);
    press(&mut app, KeyCode::End).await;
    assert_eq!(app.sessions.len(), 130);
    assert_eq!(app.selected_session_index, 99);
}

#[tokio::test]
async fn slash_clear_asks_and_other_commands_open_their_screen() {
    let mut app = with_sessions(&["Parser"]).await;
    app.switch_mode(AppMode::Chat).await.unwrap();
    app.say("a note");
    app.try_handle_slash_command("/clear").await.unwrap();
    assert_eq!(app.messages.len(), 1);
    let screen = render_to_string(&app, 80, 24);
    assert!(screen.contains("Clear this session?"), "{screen}");
    press(&mut app, KeyCode::Char('y')).await;
    assert!(app.messages.is_empty());

    for (command, mode) in [
        ("/sessions", AppMode::Sessions),
        ("/info", AppMode::ModelInfo),
        ("/help", AppMode::Help),
    ] {
        app.try_handle_slash_command(command).await.unwrap();
        assert_eq!(app.mode, mode);
    }
}
