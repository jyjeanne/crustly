use super::*;
use crate::config::GitConfig;
use crate::git::test_support::Repo;
use crate::llm::agent::test_support::{self, read, write, Say, Scripted};
use crate::llm::agent::AgentService;
use crossterm::event::KeyModifiers;
use ratatui::{backend::TestBackend, Terminal};

struct Fixture {
    app: App,
    repo: Repo,
    model: Arc<Scripted>,
}

async fn fixture(script: Vec<Say>) -> Fixture {
    let repo = Repo::new(&[("a.txt", "one\n"), ("b.txt", "one\n")]);
    let context = test_support::context().await;
    let root = repo.path().to_path_buf();
    let model = Arc::new(Scripted::new(script));
    let git = GitService::new(context.pool(), GitConfig::default(), root.clone());
    let service = AgentService::new(model.clone(), context.clone())
        .with_tool_registry(Arc::new(test_support::tools()))
        .with_working_directory(root.clone())
        .with_auto_approve_tools(true)
        .with_git(Some(Arc::new(git)));
    let mut app = App::new(Arc::new(service), context);
    app.working_directory = root;
    app.create_new_session().await.unwrap();
    Fixture { app, repo, model }
}

/// A request that edits `a.txt`, then what the model says next.
fn edit(more: Vec<Say>) -> Vec<Say> {
    let mut script = vec![read("a.txt"), write("a.txt", "two\n"), Say::Text("done")];
    script.extend(more);
    script
}

impl Fixture {
    async fn command(&mut self, text: &str) {
        assert!(self.app.try_handle_slash_command(text).await.unwrap());
    }

    async fn next(&mut self) {
        let wait = std::time::Duration::from_secs(20);
        let event = tokio::time::timeout(wait, self.app.next_event())
            .await
            .expect("an event comes")
            .unwrap();
        self.app.handle_event(event).await.unwrap();
    }

    async fn until(&mut self, text: &str) {
        while !self.said().contains(text) && !self.screen().contains(text) {
            self.next().await;
        }
    }

    async fn press(&mut self, code: KeyCode) {
        self.app.wait(crate::tui::approvals::TYPING_DELAY);
        let key = TuiEvent::Key(KeyEvent::new(code, KeyModifiers::NONE));
        self.app.handle_event(key).await.unwrap();
    }

    async fn work(&mut self) {
        self.app.send_message("go".to_string()).await.unwrap();
        self.until("1 file(s) changed. /git commit").await;
    }

    fn said(&self) -> String {
        let texts: Vec<_> = self.app.messages.iter().map(|m| &*m.content).collect();
        texts.join("\n")
    }

    fn screen(&self) -> String {
        let mut terminal = Terminal::new(TestBackend::new(110, 50)).unwrap();
        terminal
            .draw(|f| crate::tui::render::render(f, &self.app))
            .unwrap();
        let buffer = terminal.backend().buffer();
        buffer
            .content
            .chunks(110)
            .map(|row| row.iter().map(|c| c.symbol()).collect::<String>() + "\n")
            .collect()
    }
}

#[tokio::test]
async fn a_task_is_offered_committed_and_reverted() {
    let mut f = fixture(edit(vec![Say::Text("feat: write two")])).await;
    f.work().await;
    f.command("/git").await;
    assert!(f.said().contains("Changed by Crustly") && f.said().contains("a.txt"));
    f.command("/git diff").await;
    assert_eq!(f.app.mode, AppMode::ProjectText);
    assert!(f.screen().contains("+two"));
    f.press(KeyCode::Esc).await;

    f.command("/git commit").await;
    assert_eq!(f.app.mode, AppMode::GitReview);
    f.until("feat: write two").await;
    let screen = f.screen();
    assert!(screen.contains("[x] a.txt") && screen.contains("no check was run"));
    f.press(KeyCode::Char('d')).await;
    assert!(f.screen().contains("+two"));

    // The user's words replace the model's.
    f.press(KeyCode::Char('e')).await;
    assert_eq!(f.app.input_text(), "/git message\nfeat: write two");
    f.command("/git message\nfix: mine\n\nBody.").await;
    assert!(f.screen().contains("fix: mine"));
    let head = f.repo.head();
    f.press(KeyCode::Enter).await;
    f.until("Committed ").await;
    assert_ne!(f.repo.head(), head);
    let log = f.repo.git(&["log", "-1", "--format=%B"]);
    assert_eq!(log.trim(), "fix: mine\n\nBody.");
    f.command("/git commit").await;
    assert!(f.said().contains("Nothing to commit"));

    let command = format!("/git revert {}", &f.repo.head()[..10]);
    f.command(&command).await;
    assert!(f.screen().contains("revert: fix: mine"));
    f.press(KeyCode::Enter).await;
    f.until(": revert: fix: mine").await;
    assert_eq!(f.repo.read("a.txt").unwrap(), "one\n");
}

/// AT-22: after an undo the model edits only what it read again.
#[tokio::test]
async fn an_undo_is_told_to_the_model() {
    let script = edit(vec![
        write("a.txt", "blind\n"),
        Say::Text("I read it again."),
    ]);
    let mut f = fixture(script).await;
    f.work().await;
    f.command("/git undo").await;
    assert!(f.screen().contains("[x] restore  a.txt"));
    f.press(KeyCode::Enter).await;
    assert_eq!(f.app.mode, AppMode::Chat);
    assert!(f.said().contains("Restored 1 file(s): a.txt"));
    assert_eq!(f.repo.read("a.txt").unwrap(), "one\n");

    f.app.send_message("go on".to_string()).await.unwrap();
    f.until("I read it again.").await;
    // Not read since: refused.
    assert_eq!(f.repo.read("a.txt").unwrap(), "one\n");
    assert!(f.model.seen().contains("The user undid changes of yours"));
}

#[tokio::test]
async fn a_conflict_needs_a_deliberate_key() {
    let mut f = fixture(edit(vec![])).await;
    f.work().await;
    f.repo.write("a.txt", "mine\n");
    f.command("/git undo").await;
    assert!(f.screen().contains("changed after Crustly's last edit"));
    for key in [KeyCode::Enter, KeyCode::Char(' '), KeyCode::Char('p')] {
        f.press(key).await;
        assert_eq!(f.app.mode, AppMode::GitReview);
    }
    assert!(f.screen().contains("No file is selected"));
    f.press(KeyCode::Esc).await;
    assert_eq!(f.repo.read("a.txt").unwrap(), "mine\n");
}

/// AT-30, AT-34, GIT-39.
#[tokio::test]
async fn a_breaking_or_changed_commit_is_looked_at_again() {
    let breaking = "feat!: x\n\nBREAKING CHANGE: y";
    let mut f = fixture(edit(vec![Say::Text(breaking)])).await;
    f.work().await;
    f.command("/git commit").await;
    f.until("feat!: x").await;
    let head = f.repo.head();
    f.press(KeyCode::Enter).await;
    assert_eq!(f.app.mode, AppMode::GitReview);
    assert!(f.screen().contains("Press y to confirm"));
    f.repo.write("a.txt", "mine\n");
    f.press(KeyCode::Char('y')).await;
    f.until("Something changed since the last review").await;
    assert_eq!(f.repo.head(), head);
    assert!(f.screen().contains("[x] a.txt"));
    f.press(KeyCode::Char(' ')).await;
    f.press(KeyCode::Char(' ')).await;
    assert!(f.screen().contains("Includes your changes"));
}

/// The typing delay does not come between two selections.
#[tokio::test]
async fn files_are_selected_as_fast_as_keys_are_pressed() {
    let mut f = fixture(vec![
        read("a.txt"),
        read("b.txt"),
        write("a.txt", "two\n"),
        write("b.txt", "two\n"),
        Say::Text("done"),
        Say::Text("feat: two"),
    ])
    .await;
    f.app.send_message("go".to_string()).await.unwrap();
    f.until("2 file(s) changed. /git commit").await;
    f.command("/git commit").await;
    f.until("feat: two").await;
    // What was being typed when the review opened is not a selection.
    let fast = |code| TuiEvent::Key(KeyEvent::new(code, KeyModifiers::NONE));
    f.app.handle_event(fast(KeyCode::Char('a'))).await.unwrap();
    f.app.handle_event(fast(KeyCode::Char(' '))).await.unwrap();
    assert_eq!(f.app.input_text(), "a ");
    assert!(f.screen().contains("[x] a.txt") && f.screen().contains("[x] b.txt"));

    f.press(KeyCode::Char(' ')).await;
    f.app.handle_event(fast(KeyCode::Down)).await.unwrap();
    f.app.handle_event(fast(KeyCode::Char(' '))).await.unwrap();
    let screen = f.screen();
    assert!(
        screen.contains("[ ] a.txt") && screen.contains("[ ] b.txt"),
        "{screen}"
    );
    // A letter that decides still waits.
    let head = f.repo.head();
    f.app.handle_event(fast(KeyCode::Char('y'))).await.unwrap();
    assert_eq!(f.app.input_text(), "a y");
    assert_eq!(f.repo.head(), head);
}

#[tokio::test]
async fn checkpoints_are_taken_and_listed() {
    let mut f = fixture(vec![]).await;
    f.command("/git checkpoint before lunch").await;
    f.command("/git checkpoints").await;
    assert_eq!(f.said().matches("before lunch").count(), 2);
    f.command("/git undo").await;
    assert!(f.said().contains("Nothing to undo."));
    f.command("/git what").await;
    assert!(f.said().contains("/git revert <commit>"));
}
