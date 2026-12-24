//! The menus of docs/tui-redesign.md §7.4.

use super::*;
use crate::llm::agent::test_support::{self, Scripted};
use crate::llm::agent::AgentService;
use crate::tui::render::tests::render_to_string;
use std::sync::Arc;
use std::time::Duration;

async fn app(files: &[&str]) -> (App, tempfile::TempDir) {
    let context = test_support::context().await;
    let model = Arc::new(Scripted::new(Vec::new()));
    let agent = AgentService::new(model, context.clone());
    let mut app = App::new(Arc::new(agent), context);
    app.create_new_session().await.unwrap();
    let dir = tempfile::tempdir().unwrap();
    for file in files {
        let path = dir.path().join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "").unwrap();
    }
    app.working_directory = dir.path().join("project");
    std::fs::create_dir_all(&app.working_directory).unwrap();
    (app, dir)
}

async fn press(app: &mut App, code: KeyCode) {
    let key = KeyEvent::new(code, KeyModifiers::NONE);
    app.handle_event(TuiEvent::Key(key)).await.unwrap();
}

/// Type `text` and wait for what is read in the background.
async fn type_in(app: &mut App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c)).await;
    }
    while let Ok(Some(event)) =
        tokio::time::timeout(Duration::from_millis(300), app.next_event()).await
    {
        app.handle_event(event).await.unwrap();
    }
}

fn offered(app: &App) -> Vec<&str> {
    let items = app.menu().map_or(&[][..], |menu| &menu.items);
    items.iter().map(|item| item.text.as_str()).collect()
}

#[tokio::test]
async fn a_command_is_found_by_its_name_and_run() {
    let (mut app, _dir) = app(&[]).await;
    type_in(&mut app, "/").await;
    let screen = render_to_string(&app, 80, 24);
    assert!(screen.contains("▌ /help"), "{screen}");
    let drawn = screen.lines().filter(|row| row.contains("  /"));
    assert!(drawn.count() <= ROWS, "{screen}");

    // The name typed in full comes first.
    type_in(&mut app, "memory").await;
    assert_eq!(offered(&app)[0], "/memory");
    app.clear_input();
    type_in(&mut app, "/sess").await;
    assert_eq!(offered(&app), ["/sessions"]);
    press(&mut app, KeyCode::Enter).await;
    assert_eq!(app.mode, AppMode::Sessions);
    assert_eq!(app.input_text(), "");
}

#[tokio::test]
async fn enter_only_completes_what_needs_an_argument() {
    let (mut app, _dir) = app(&[]).await;
    type_in(&mut app, "/rem").await;
    press(&mut app, KeyCode::Enter).await;
    assert_eq!(app.input_text(), "/remember ");
    assert!(app.messages.is_empty());
    assert!(!app.menu_is_open());

    app.clear_input();
    type_in(&mut app, "/set").await;
    press(&mut app, KeyCode::Tab).await;
    assert_eq!(app.input_text(), "/settings");
    assert_eq!(app.mode, AppMode::Chat);
}

#[tokio::test]
async fn esc_closes_the_menu_and_leaves_the_text() {
    let (mut app, _dir) = app(&[]).await;
    type_in(&mut app, "/pl").await;
    press(&mut app, KeyCode::Esc).await;
    assert_eq!(app.input_text(), "/pl");
    // Not back at the next letter.
    type_in(&mut app, "a").await;
    assert!(!app.menu_is_open());
    // Once that text is sent, the next one has its menu.
    for _ in 0..4 {
        press(&mut app, KeyCode::Backspace).await;
    }
    type_in(&mut app, "/settings").await;
    press(&mut app, KeyCode::Esc).await;
    press(&mut app, KeyCode::Enter).await;
    assert_eq!(app.mode, AppMode::Settings);
    press(&mut app, KeyCode::Esc).await;
    type_in(&mut app, "/").await;
    assert!(app.menu_is_open());
    // Nothing matches: no menu, and Enter is Enter.
    type_in(&mut app, "usr/bin/env").await;
    assert!(!app.menu_is_open());
}

#[tokio::test]
async fn a_slash_or_an_at_elsewhere_is_text() {
    let (mut app, _dir) = app(&["project/host.rs"]).await;
    for text in ["see /", "name@host", "a\n/"] {
        app.set_input_text("");
        type_in(&mut app, text).await;
        assert!(!app.menu_is_open(), "{text}");
    }
    app.set_input_text("");
    type_in(&mut app, "see @host").await;
    assert_eq!(offered(&app), ["host.rs"]);
}

#[tokio::test]
async fn paths_are_relative_and_leave_out_what_git_ignores() {
    let files = [
        "project/src/tui/parser.rs",
        "project/src/tui/plan.rs",
        "project/my notes.md",
        "project/target/parser.o",
        "project/.git/parser",
    ];
    let (mut app, dir) = app(&files).await;
    std::fs::write(dir.path().join("project/.gitignore"), "target\n").unwrap();
    type_in(&mut app, "read @pars").await;
    // `plan.rs` has these letters too, in order.
    assert_eq!(offered(&app), ["src/tui/parser.rs", "src/tui/plan.rs"]);
    press(&mut app, KeyCode::Enter).await;
    assert_eq!(app.input_text(), "read src/tui/parser.rs");

    // The letters in order are enough.
    type_in(&mut app, " @srpln").await;
    assert_eq!(offered(&app), ["src/tui/plan.rs"]);
    app.set_input_text("");
    type_in(&mut app, "@notes").await;
    press(&mut app, KeyCode::Enter).await;
    assert_eq!(app.input_text(), "\"my notes.md\"");

    // Tab goes into a directory.
    app.set_input_text("");
    type_in(&mut app, "@tui").await;
    assert_eq!(offered(&app)[0], "src/tui/");
    press(&mut app, KeyCode::Tab).await;
    assert_eq!(app.input_text(), "@src/tui/");
    assert!(offered(&app).contains(&"src/tui/plan.rs"));
}

#[tokio::test]
async fn changed_files_come_first() {
    let (mut app, _dir) = app(&["project/a.rs", "project/z.rs"]).await;
    let root = app.working_directory.clone();
    let repository = git2::Repository::init(&root).unwrap();
    let mut index = repository.index().unwrap();
    index.add_path(Path::new("a.rs")).unwrap();
    index.add_path(Path::new("z.rs")).unwrap();
    let tree = index.write_tree().unwrap();
    index.write().unwrap();
    let who = git2::Signature::now("t", "t@example.com").unwrap();
    let tree = repository.find_tree(tree).unwrap();
    repository
        .commit(Some("HEAD"), &who, &who, "m", &tree, &[])
        .unwrap();
    std::fs::write(root.join("z.rs"), "changed").unwrap();
    type_in(&mut app, "@").await;
    assert_eq!(offered(&app), ["z.rs", "a.rs"]);
    let screen = render_to_string(&app, 80, 24);
    assert!(screen.contains("z.rs  changed"), "{screen}");
}

#[tokio::test]
async fn other_directories_are_listed() {
    let (mut app, dir) = app(&["other/one.txt", "two.txt"]).await;
    type_in(&mut app, "@../").await;
    assert_eq!(offered(&app), ["../other/", "../project/", "../two.txt"]);
    type_in(&mut app, "oth").await;
    press(&mut app, KeyCode::Tab).await;
    type_in(&mut app, "").await;
    assert_eq!(offered(&app), ["../other/one.txt"]);
    press(&mut app, KeyCode::Enter).await;
    assert_eq!(app.input_text(), "../other/one.txt");

    app.set_input_text("");
    let absolute = format!("@{}/tw", dir.path().display());
    type_in(&mut app, &absolute).await;
    assert_eq!(offered(&app), [&absolute.replace("/tw", "/two.txt")[1..]]);
}

#[tokio::test]
async fn a_directory_with_a_space_is_entered_too() {
    let (mut app, _dir) = app(&["My Project/a file.txt", "My Project/sub dir/b.txt"]).await;
    type_in(&mut app, "see @../my").await;
    assert_eq!(offered(&app), ["../My Project/"]);
    press(&mut app, KeyCode::Tab).await;
    type_in(&mut app, "").await;
    assert_eq!(app.input_text(), "see @\"../My Project/");
    let inside = ["../My Project/sub dir/", "../My Project/a file.txt"];
    assert_eq!(offered(&app).len(), 2);
    assert!(inside.iter().all(|name| offered(&app).contains(name)));
    // A space is a letter like the others there.
    type_in(&mut app, "sub d").await;
    press(&mut app, KeyCode::Tab).await;
    type_in(&mut app, "").await;
    assert_eq!(app.input_text(), "see @\"../My Project/sub dir/");
    press(&mut app, KeyCode::Enter).await;
    assert_eq!(app.input_text(), "see \"../My Project/sub dir/b.txt\"");
    type_in(&mut app, " and @").await;
    assert!(!app.menu_word().unwrap().quoted, "that one is closed");
}

#[test]
fn a_large_project_is_read_in_part() {
    let mut files = Files {
        more: true,
        ..Default::default()
    };
    files.paths = (0..MOST_FILES).map(|i| format!("file-{i}")).collect();
    assert_eq!(best(&files, "").len(), MOST_OFFERED);
    assert_eq!(best(&files, "file-19999"), ["file-19999"]);
}

#[tokio::test]
async fn the_title_says_when_files_are_missing() {
    let (mut app, _dir) = app(&["project/a.rs"]).await;
    type_in(&mut app, "@").await;
    app.menus.files.as_mut().unwrap().more = true;
    let screen = render_to_string(&app, 80, 24);
    assert!(screen.contains("first 20,000 files"), "{screen}");
}

#[tokio::test]
async fn a_skill_of_the_name_of_a_command_is_not_offered() {
    let (mut app, _dir) = app(&[
        "project/.crustly/skills/plan/SKILL.md",
        "project/.crustly/skills/polish/SKILL.md",
    ])
    .await;
    type_in(&mut app, "/p").await;
    let count = |name| offered(&app).iter().filter(|text| **text == name).count();
    assert_eq!((count("/plan"), count("/polish")), (1, 1));
    assert!(hidden_by_a_command("plan") && !hidden_by_a_command("polish"));
}
