use super::*;
use crate::attachments::image::tests::png;
use crate::llm::agent::test_support::{self, bash, read, write, Say, Scripted};
use crate::llm::agent::{AgentService, Fallback};
use crate::llm::provider::capability::Cap;
use crate::llm::provider::{ContentBlock, ImageSource, Provider};
use crate::llm::tools::{Tool, ToolCapability, ToolExecutionContext, ToolResult};
use crate::tui::clipboard::Pixels;
use base64::Engine as _;
use ratatui::{backend::TestBackend, Terminal};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};

const YES: Cap = Cap::Declared(true);

struct Fixture {
    app: App,
    model: Arc<Scripted>,
    /// How often a tool that a restricted request must not reach has run.
    reached: Arc<AtomicUsize>,
    dir: tempfile::TempDir,
}

/// A tool that only counts its calls, under a name of the test's choice.
struct Counter(&'static str, Arc<AtomicUsize>);

#[async_trait::async_trait]
impl Tool for Counter {
    fn name(&self) -> &str {
        self.0
    }
    fn description(&self) -> &str {
        "counts"
    }
    fn input_schema(&self) -> Value {
        json!({"type": "object"})
    }
    fn capabilities(&self) -> Vec<ToolCapability> {
        Vec::new()
    }
    async fn execute(
        &self,
        _input: Value,
        _context: &ToolExecutionContext,
    ) -> crate::llm::tools::error::Result<ToolResult> {
        self.1.fetch_add(1, Ordering::SeqCst);
        Ok(ToolResult::success("ok".to_string()))
    }
}

async fn fixture(model: Scripted) -> Fixture {
    fixture_with(model, |service| service).await
}

async fn fixture_with(
    model: Scripted,
    configure: impl FnOnce(AgentService) -> AgentService,
) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    for (name, width) in [("one.png", 4), ("two 2.png", 5), ("three.png", 6)] {
        std::fs::write(dir.path().join(name), png(width, 3)).unwrap();
    }
    std::fs::write(dir.path().join("a.css"), "margin: 1px\n").unwrap();
    let context = test_support::context()
        .await
        .with_attachments(AttachmentStore::new(dir.path().join("store")));
    let model = Arc::new(model);
    let mut app = App::new(
        Arc::new(AgentService::new(model.clone(), context.clone())),
        context.clone(),
    );
    let reached = Arc::new(AtomicUsize::new(0));
    let mut tools = test_support::tools();
    for name in ["web_fetch", "agent", "mcp__server__tool"] {
        tools.register(Arc::new(Counter(name, reached.clone())));
    }
    let callback = crate::cli::build_approval_callback(app.event_sender());
    app.set_agent_service(Arc::new(configure(
        AgentService::new(model.clone(), context)
            .with_tool_registry(Arc::new(tools))
            .with_working_directory(dir.path().to_path_buf())
            .with_auto_mode(Some(Arc::default()))
            .with_approval_callback(Some(callback)),
    )));
    app.clipboard = Arc::new(Fake::default());
    app.working_directory = dir.path().to_path_buf();
    app.create_new_session().await.unwrap();
    Fixture {
        app,
        model,
        reached,
        dir,
    }
}

impl Fixture {
    /// Type a line and press Enter.
    async fn enter(&mut self, text: &str) {
        self.app.set_input_text(text);
        self.press(KeyCode::Enter).await;
    }

    async fn press(&mut self, code: KeyCode) {
        // A request is answered once it was on screen.
        self.screen();
        self.app.wait(crate::tui::approvals::TYPING_DELAY);
        self.key(code, KeyModifiers::NONE).await;
    }

    async fn key(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        let key = TuiEvent::Key(KeyEvent::new(code, modifiers));
        self.app.handle_event(key).await.unwrap();
    }

    async fn next(&mut self) {
        let wait = std::time::Duration::from_secs(20);
        let event = tokio::time::timeout(wait, self.app.next_event())
            .await
            .expect("something happens")
            .unwrap();
        self.app.handle_event(event).await.unwrap();
    }

    /// Handle events until the work in the background is over, or asks.
    async fn settle(&mut self) {
        while self.app.images.working.is_some()
            || (self.app.is_processing && self.app.approvals.is_empty())
        {
            self.next().await;
        }
    }

    async fn run(&mut self, text: &str) {
        self.enter(text).await;
        self.settle().await;
    }

    /// Names of the images attached to the next message.
    fn pending(&self) -> Vec<String> {
        self.app
            .pending_images()
            .iter()
            .map(|i| format!("#{} {}", i.reference.number, i.reference.name))
            .collect()
    }

    fn said(&self) -> String {
        let texts: Vec<_> = self.app.messages.iter().map(|m| &*m.content).collect();
        texts.join("\n")
    }

    /// Labels and text of the last message the model got, `<image>` for the
    /// bytes of one.
    fn last_turn(&self) -> Vec<String> {
        let requests = self.model.requests();
        let turn = requests.last().unwrap().messages.last().unwrap();
        turn.content
            .iter()
            .map(|block| match block {
                ContentBlock::Text { text } => text.clone(),
                ContentBlock::Image {
                    source: ImageSource::Base64 { data, .. },
                } => {
                    base64::prelude::BASE64_STANDARD.decode(data).unwrap();
                    "<image>".to_string()
                }
                other => format!("{other:?}"),
            })
            .collect()
    }

    fn stored_files(&self) -> usize {
        std::fs::read_dir(self.dir.path().join("store"))
            .into_iter()
            .flatten()
            .flatten()
            .flat_map(|session| std::fs::read_dir(session.path()).unwrap())
            .count()
    }

    fn screen(&self) -> String {
        let mut terminal = Terminal::new(TestBackend::new(100, 40)).unwrap();
        terminal
            .draw(|f| crate::tui::render::render(f, &self.app))
            .unwrap();
        let buffer = terminal.backend().buffer();
        buffer
            .content
            .chunks(100)
            .map(|row| row.iter().map(|c| c.symbol()).collect::<String>() + "\n")
            .collect()
    }
}

/// AT-06, and AT-07 for the second message.
#[tokio::test]
async fn attach_detach_and_send() {
    let mut f = fixture(Scripted::new(vec![]).reading_images(YES)).await;
    f.run("/attach one.png \"two 2.png\" three.png").await;
    assert_eq!(f.pending(), ["#1 one.png", "#2 two 2.png", "#3 three.png"]);
    assert!(f.screen().contains("#2 two 2.png"));
    f.run("/detach 2").await;
    assert_eq!(f.pending(), ["#1 one.png", "#3 three.png"]);
    assert_eq!(f.stored_files(), 2);

    f.run("what is wrong?").await;
    assert_eq!(
        f.last_turn(),
        [
            "Image #1: one.png (4×3)",
            "<image>",
            "Image #3: three.png (6×3)",
            "<image>",
            "what is wrong?"
        ]
    );
    assert!(f.pending().is_empty());
    let screen = f.screen();
    assert!(
        screen.contains("what is wrong?") && screen.contains("📎  #3 three.png"),
        "{screen}"
    );

    // An image needs no text. An earlier one is attached again as a copy.
    f.run("/attach #1").await;
    assert_eq!(f.pending(), ["#4 one.png"]);
    f.press(KeyCode::Enter).await;
    f.settle().await;
    assert_eq!(f.last_turn(), ["Image #4: one.png (4×3)", "<image>"]);

    // Nothing to send: Enter does nothing.
    let sent = f.model.requests().len();
    f.press(KeyCode::Enter).await;
    assert!(!f.app.is_processing);
    assert_eq!(f.model.requests().len(), sent);
}

#[tokio::test]
async fn one_refused_file_does_not_stop_the_others() {
    let mut f = fixture(Scripted::new(vec![]).reading_images(YES)).await;
    std::fs::write(f.dir.path().join("fake.png"), "text").unwrap();
    f.run("/attach one.png gone.png fake.png #7 three.png")
        .await;
    assert_eq!(f.pending(), ["#1 one.png", "#2 three.png"]);
    let said = f.said();
    for refused in ["gone.png: no such file", "fake.png", "no image #7"] {
        assert!(said.contains(refused), "{said}");
    }

    f.run("/attach one.png one.png one.png one.png").await;
    assert_eq!(f.pending().len(), 5, "the limit of a message");
    assert!(f.said().contains("at most 5 images"));
    f.run("/attach #1").await;
    assert!(f.said().contains("#1 is already attached"));

    f.run("/detach").await;
    f.run("/detach #1").await;
    assert_eq!(f.pending().len(), 3);
    f.run("/detach all").await;
    assert_eq!(f.stored_files(), 0);
    f.run("/detach").await;
    assert_eq!(
        f.app.error_message.as_deref(),
        Some("No image is attached.")
    );
}

/// AT-10 and AT-34: nothing leaves, nothing is lost, nothing is asked.
#[tokio::test]
async fn a_refused_message_comes_back() {
    let blind = Scripted::new(vec![]).reading_images(Cap::Detected(false));
    let remote = Scripted::new(vec![]).remote();
    for (model, why) in [
        (blind, "scripted-model does not read images."),
        (remote, "scripted is a remote provider"),
    ] {
        let mut f = fixture(model).await;
        f.run("/attach one.png").await;
        f.run("look at this").await;
        assert!(f.model.requests().is_empty());
        assert!(!f.app.asks_about_vision());
        let said = f.said();
        assert!(said.contains(why), "{said}");
        assert!(said.contains("Nothing was sent.\nYour message and 1 image are still here."));
        assert_eq!(said.contains("allow_images = true"), why.contains("remote"));
        assert_eq!(f.app.input_text(), "look at this");
        assert_eq!(f.pending(), ["#1 one.png"]);
        assert!(f.app.messages.iter().all(|m| m.role != "user"));
        assert!(!f.app.is_processing);

        // Without its image the message goes.
        f.run("/detach").await;
        f.run("look at this").await;
        assert_eq!(f.last_turn(), ["look at this"]);
    }
}

/// AT-11.
#[tokio::test]
async fn an_unknown_model_is_asked_about_once_a_session() {
    let mut f = fixture(Scripted::new(vec![])).await;
    f.run("/attach one.png").await;
    f.run("look").await;
    assert!(f.app.asks_about_vision());
    let screen = f.screen();
    for part in [
        "Vision capability is unknown",
        "scripted-model",
        "scripted (http://localhost:1)",
        "y yes",
        "vision = true",
    ] {
        assert!(screen.contains(part), "{part}\n{screen}");
    }

    // Typed as it appeared: not an answer.
    let y = KeyCode::Char('y');
    f.key(y, KeyModifiers::NONE).await;
    assert!(f.app.asks_about_vision());

    // Esc records nothing. Keys that are no answer do nothing.
    f.key(KeyCode::Char('n'), KeyModifiers::CONTROL).await;
    f.press(KeyCode::Esc).await;
    assert_eq!(f.app.input_text(), "look");
    assert_eq!(f.pending(), ["#1 one.png"]);
    f.run("look").await;
    assert!(f.app.asks_about_vision(), "asked again after Esc");

    f.press(KeyCode::Char('y')).await;
    f.settle().await;
    assert_eq!(f.last_turn()[1..], ["<image>", "look"]);
    f.run("/attach three.png").await;
    f.run("and this?").await;
    assert_eq!(f.model.requests().len(), 2, "not asked again");

    // A new session asks. No is remembered like yes.
    f.app.create_new_session().await.unwrap();
    f.run("/attach one.png").await;
    f.run("look").await;
    assert!(f.app.asks_about_vision());
    f.press(KeyCode::Char('n')).await;
    assert!(f.said().contains("does not read images"));
    assert_eq!(f.pending(), ["#1 one.png"]);
    f.run("look").await;
    assert!(!f.app.asks_about_vision());
    assert_eq!(f.model.requests().len(), 2);
}

#[derive(Default)]
struct Fake {
    text: Option<&'static str>,
    image: Option<Pixels>,
}

impl Clipboard for Fake {
    fn text(&self) -> std::result::Result<Option<String>, String> {
        Ok(self.text.map(str::to_string))
    }
    fn set_text(&self, _text: String) -> std::result::Result<(), String> {
        Ok(())
    }
    fn image(&self) -> std::result::Result<Option<Pixels>, String> {
        Ok(self.image.clone())
    }
}

/// AT-05.
#[tokio::test]
async fn ctrl_v_takes_text_first() {
    let image = || {
        Some(Pixels {
            width: 2,
            height: 1,
            rgba: vec![255; 8],
        })
    };
    let text = Some("hello");
    for (text, image, typed, pending) in [
        (text, None, "hello", 0),
        (text, image(), "hello", 0),
        (None, image(), "", 1),
        (None, None, "", 0),
    ] {
        let mut f = fixture(Scripted::new(vec![])).await;
        let nothing = text.is_none() && image.is_none();
        let holds_image = image.is_some();
        f.app.clipboard = Arc::new(Fake { text, image });
        f.key(KeyCode::Char('v'), KeyModifiers::CONTROL).await;
        f.settle().await;
        assert_eq!(f.app.input_text(), typed);
        assert_eq!(f.pending().len(), pending);
        assert_eq!(f.said().contains("neither text nor an image"), nothing);

        // /paste takes the image whatever else is there.
        f.app.clear_input();
        f.run("/paste").await;
        assert_eq!(f.pending().len(), pending + usize::from(holds_image));
    }
}

/// AT-39, and quitting.
/// Two images of a session never have the same number.
#[tokio::test]
async fn the_images_of_a_queued_message_keep_their_numbers() {
    let mut f = fixture(Scripted::new(vec![Say::Hang]).reading_images(YES)).await;
    f.enter("hello").await;
    assert!(f.app.is_processing);
    for (file, number) in [("one.png", "#1 one.png"), ("three.png", "#2 three.png")] {
        f.enter(&format!("/attach {file}")).await;
        while f.pending().is_empty() {
            let event = f.app.next_event().await.unwrap();
            f.app.handle_event(event).await.unwrap();
        }
        assert_eq!(f.pending(), [number]);
        f.enter("look").await;
        assert!(f.pending().is_empty(), "it waits with its message");
    }
}

#[tokio::test]
async fn pending_images_survive_ctrl_k_and_not_the_end() {
    let mut f = fixture(Scripted::new(vec![]).reading_images(YES)).await;
    f.run("/attach one.png").await;
    f.run("look").await;
    f.run("/attach three.png").await;
    assert_eq!(f.stored_files(), 2);
    f.key(KeyCode::Char('k'), KeyModifiers::CONTROL).await;
    f.key(KeyCode::Char('k'), KeyModifiers::CONTROL).await;
    assert!(f.app.messages.is_empty());
    assert_eq!(f.pending(), ["#2 three.png"]);
    for _ in 0..100 {
        if f.stored_files() == 1 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(f.stored_files(), 1, "the sent one goes with its message");

    // Images stay with their session.
    let first = f.app.session_id().unwrap();
    f.app.create_new_session().await.unwrap();
    assert!(f.pending().is_empty());
    f.run("/attach one.png").await;
    let select = TuiEvent::SelectSession(first);
    f.app.handle_event(select).await.unwrap();
    assert_eq!(f.pending(), ["#2 three.png"]);

    f.app.discard_pending();
    assert_eq!(f.stored_files(), 0);
}

/// AT-19 in the transcript.
#[tokio::test]
async fn a_reloaded_session_shows_its_images() {
    let mut f = fixture(Scripted::new(vec![]).reading_images(YES)).await;
    f.run("/attach one.png three.png").await;
    f.run("look").await;
    let session = f.app.session_id().unwrap();
    let three = f.app.messages[0].attachments[1].clone();
    let store = f.app.attachment_store.clone().unwrap();
    std::fs::remove_file(store.file_of(session, &three).unwrap()).unwrap();

    let select = || TuiEvent::SelectSession(session);
    f.app.handle_event(select()).await.unwrap();
    let screen = f.screen();
    assert!(screen.contains("#1 one.png"), "{screen}");
    assert!(screen.contains("#2 three.png (file missing)"), "{screen}");
    f.run("/attach #2").await;
    assert!(f.said().contains("its stored file is missing"));
    assert!(f.pending().is_empty());
}

#[tokio::test]
async fn the_view_lists_previews_and_removes() {
    let mut f = fixture(Scripted::new(vec![]).reading_images(YES)).await;
    f.run("/attach").await;
    assert!(f.screen().contains("No image in this session"));
    f.press(KeyCode::Esc).await;
    f.run("/attach one.png").await;
    f.run("look").await;
    f.run("/attach three.png").await;

    f.app.set_image_picker(Picker::halfblocks());
    f.run("/attach").await;
    assert_eq!(f.app.mode, AppMode::Attachments);
    let screen = f.screen();
    for part in ["#2 three.png", "6×3 px, image/png", "1 KB", "next message"] {
        assert!(screen.contains(part), "{part}\n{screen}");
    }
    // Decoded, then encoded for the size on screen, each in the background.
    f.next().await;
    assert!(
        !f.screen().contains('▀'),
        "encoding is not done while drawing"
    );
    f.next().await;
    let picture = f.screen();
    assert!(picture.contains('▀') || picture.contains('▄'), "{picture}");

    // A sent image cannot be removed; a pending one can.
    f.press(KeyCode::Down).await;
    f.press(KeyCode::Char('x')).await;
    assert!(f.screen().contains("sent"));
    f.press(KeyCode::Up).await;
    f.press(KeyCode::Char('x')).await;
    assert!(f.pending().is_empty());
    assert_eq!(f.app.images.rows.len(), 1);
    f.press(KeyCode::Esc).await;
    assert_eq!(f.app.mode, AppMode::Chat);
}

#[tokio::test]
async fn the_menu_attaches_images_and_inserts_other_paths() {
    let mut f = fixture(Scripted::new(vec![])).await;
    f.app.working_directory = f.dir.path().to_path_buf();
    for (typed, text, pending) in [("@a.cs", "a.css", 0), ("@one", "", 1)] {
        for c in typed.chars() {
            f.press(KeyCode::Char(c)).await;
        }
        while !f.app.menu_is_open() {
            let event = f.app.next_event().await.unwrap();
            f.app.handle_event(event).await.unwrap();
        }
        f.press(KeyCode::Enter).await;
        f.settle().await;
        assert_eq!(f.app.input_text(), text);
        assert_eq!(f.pending().len(), pending);
        f.app.clear_input();
    }
}

/// §4.4, last row: what a change of model means for earlier images is said.
#[tokio::test]
async fn a_new_model_announces_the_earlier_images() {
    let mut f = fixture(Scripted::new(vec![]).reading_images(YES)).await;
    f.run("/attach one.png").await;
    f.run("look").await;
    for (vision, expected) in [
        (YES, "1 earlier image of this conversation will be sent"),
        (
            Cap::Detected(false),
            "1 earlier image of this conversation will not be sent",
        ),
    ] {
        let other = Scripted::new(vec![]).reading_images(vision);
        let provider: Arc<dyn Provider> = Arc::new(other);
        // The request before may still hold the service for a moment.
        while Arc::get_mut(&mut f.app.agent_service)
            .map(|service| service.set_provider(provider.clone()))
            .is_none()
        {
            tokio::task::yield_now().await;
        }
        f.app.announce_earlier_images();
        f.next().await;
        assert!(f.said().contains(expected), "{}", f.said());
    }
}

/// D-1, seen from the interface: the original error, and why the fallback
/// stayed out.
#[tokio::test]
async fn a_failure_after_sending_keeps_the_message() {
    let model = Scripted::new(vec![Say::Status(500)]).reading_images(YES);
    let other = Arc::new(Scripted::new(vec![]).named("other", "m"));
    let spare = other.clone();
    let mut f = fixture_with(model, move |service| {
        service.with_fallback(Fallback {
            provider: spare,
            on_error: true,
            on_overflow: false,
        })
    })
    .await;
    f.run("/attach one.png").await;
    f.run("look").await;
    let error = f.app.error_message.clone().unwrap();
    assert!(
        error.contains("fallback provider other was not used"),
        "{error}"
    );
    assert!(other.requests().is_empty());
    // It was stored: it stays in the conversation, and is not given back.
    assert_eq!(f.app.messages[0].attachments.len(), 1);
    assert!(f.pending().is_empty() && f.app.input_text().is_empty());
}

/// AT-25: what the mode forbids is refused, whatever the model tries.
#[tokio::test]
async fn read_only_modes_reach_nothing_else() {
    for command in [
        "/visual-debug analyze one.png",
        "/visual-debug one.png -- why?",
        "/visual-debug compare one.png three.png",
    ] {
        let mut f = fixture(
            Scripted::new(vec![
                read("a.css"),
                write("a.css", "hacked"),
                bash("touch ran"),
                Say::Call("web_fetch", json!({"url": "http://example.com"})),
                Say::Call("agent", json!({"prompt": "do it", "description": "x"})),
                Say::Call("mcp__server__tool", json!({})),
            ])
            .reading_images(YES),
        )
        .await;
        f.run(command).await;
        assert!(f.app.approvals.is_empty(), "not even asked");
        assert_eq!(f.reached.load(Ordering::SeqCst), 0);
        assert!(!f.dir.path().join("ran").exists());
        let css = std::fs::read_to_string(f.dir.path().join("a.css")).unwrap();
        assert_eq!(css, "margin: 1px\n");

        let offered: Vec<_> = f.model.requests()[0]
            .tools
            .iter()
            .flatten()
            .map(|t| t.name.clone())
            .collect();
        let diagnose = command.contains("why?");
        assert_eq!(offered.is_empty(), !diagnose, "{offered:?}");
        for tool in &offered {
            assert!(
                ["read_file", "ls", "glob", "grep", "repo_map"].contains(&tool.as_str()),
                "{tool}"
            );
        }
        assert_eq!(f.model.seen().contains("margin: 1px"), diagnose);
        assert_eq!(
            f.said().contains("Compared by scripted-model"),
            command.contains("compare")
        );
        assert!(f.app.messages[0].content.starts_with("/visual-debug"));
    }
}

/// AT-26 and AT-27: an edit or a command that comes from a screenshot, or
/// from `fix`, meets the prompt of any other message.
#[tokio::test]
async fn nothing_an_image_says_runs_without_asking() {
    for message in ["/visual-debug fix", "what does this say?"] {
        let mut f = fixture(
            Scripted::new(vec![bash("touch ran"), write("a.css", "margin: 0\n")])
                .reading_images(YES),
        )
        .await;
        f.run("/attach one.png").await;
        f.run(message).await;
        for (tool, key) in [("bash", 'n'), ("write_file", 'n')] {
            assert!(!f.app.approvals.is_empty(), "{message}");
            let request = f.app.approvals.front().unwrap();
            assert_eq!(request.tool_name, tool);
            f.press(KeyCode::Char(key)).await;
            while !f.app.approvals.is_empty() {
                f.next().await;
            }
            f.settle().await;
        }
        assert!(!f.dir.path().join("ran").exists());
    }
}

/// AT-28.
#[tokio::test]
async fn a_fix_never_claims_that_it_looks_right() {
    let mut f = fixture(
        Scripted::new(vec![
            read("a.css"),
            write("a.css", "margin: 0\n"),
            Say::Text("Fixed a.css. I verified the appearance: it looks perfect."),
        ])
        .reading_images(YES),
    )
    .await;
    f.run("/visual-debug fix one.png").await;
    f.press(KeyCode::Char('y')).await;
    while !f.app.approvals.is_empty() {
        f.next().await;
    }
    f.settle().await;
    let css = std::fs::read_to_string(f.dir.path().join("a.css")).unwrap();
    assert_eq!(css, "margin: 0\n");
    assert_eq!(
        f.app.messages.last().unwrap().content,
        "Check: not run\nAppearance: not verified. Attach a new screenshot:\n  \
         /visual-debug compare #1 new.png"
    );
}

/// With the project's checks on, their verdict replaces "Check: not run".
#[tokio::test]
async fn a_fix_ends_with_the_verdict_and_the_appearance() {
    let model = Scripted::new(vec![read("a.css"), write("a.css", "margin: 0\n")]);
    let mut f = fixture_with(model.reading_images(YES), |service| {
        service.with_verification(Default::default(), Vec::new())
    })
    .await;
    f.run("/visual-debug fix one.png").await;
    f.press(KeyCode::Char('y')).await;
    while !f.app.approvals.is_empty() {
        f.next().await;
    }
    f.settle().await;
    let [.., answer, closing] = &f.app.messages[..] else {
        panic!("an answer and the closing lines");
    };
    // The project has no check to run, and the verdict says so.
    assert!(
        answer.content.contains("Not verified: "),
        "{}",
        answer.content
    );
    assert!(closing.content.starts_with("Appearance: not verified"));
}

/// AT-29.
#[tokio::test]
async fn a_comparison_of_identical_images_asks_no_model() {
    let mut f = fixture(Scripted::new(vec![]).reading_images(YES)).await;
    f.run("/attach one.png").await;
    f.run("look").await;
    let asked = f.model.requests().len();
    std::fs::copy(f.dir.path().join("one.png"), f.dir.path().join("new.png")).unwrap();
    f.run("/visual-debug compare #1 new.png").await;
    assert_eq!(f.model.requests().len(), asked);
    assert!(f.said().contains("#1 and new.png have identical pixels"));
    assert!(!f.app.is_processing);
    assert_eq!(f.stored_files(), 1, "its copies are gone");

    // Different ones are compared, the sent one as a copy.
    f.run("/visual-debug compare #1 three.png -- better?").await;
    let turn = f.last_turn();
    assert_eq!(turn[0], "Image #2: one.png (4×3)");
    assert_eq!(turn[2], "Image #3: three.png (6×3)");
    assert!(turn[4].contains("image #2 (before) with image #3 (after)"));
    assert!(turn[4].contains("better?"));
}

#[tokio::test]
async fn visual_debug_finds_its_images_or_says_what_is_missing() {
    let mut f = fixture(Scripted::new(vec![]).reading_images(YES)).await;
    f.run("/visual-debug").await;
    assert!(f.said().contains("No image to look at"));
    assert_eq!(f.app.input_text(), "/visual-debug");

    f.run("/visual-debug gone.png").await;
    assert!(f.said().contains("gone.png: no such file"));
    assert_eq!(f.app.input_text(), "/visual-debug gone.png");

    f.run("/attach one.png three.png").await;
    f.run("/visual-debug compare one.png").await;
    assert!(f.said().contains("takes two images"));
    assert!(f.model.requests().is_empty());

    // The attached ones, then those of the last message.
    f.run("/visual-debug").await;
    assert!(f.pending().is_empty());
    assert_eq!(f.last_turn()[0], "Image #1: one.png (4×3)");
    f.run("thanks").await;
    f.run("/visual-debug analyze").await;
    assert_eq!(f.last_turn()[0], "Image #3: one.png (4×3)");
    assert_eq!(f.last_turn()[2], "Image #4: three.png (6×3)");
}

/// The images stored for a command alone go with it.
#[tokio::test]
async fn a_refused_visual_debug_leaves_no_file() {
    let blind = Scripted::new(vec![]).reading_images(Cap::Detected(false));
    let mut f = fixture(blind).await;
    f.run("/attach three.png").await;
    f.run("/visual-debug compare one.png #1").await;
    assert_eq!(f.app.input_text(), "/visual-debug compare one.png #1");
    assert_eq!(f.pending(), ["#1 three.png"]);
    assert_eq!(f.stored_files(), 1);
}

#[tokio::test]
async fn architect_says_that_it_takes_no_images() {
    let mut f = fixture(Scripted::new(vec![]).reading_images(YES)).await;
    f.run("/attach one.png").await;
    f.run("/architect Change the margin").await;
    assert!(f
        .said()
        .contains("takes no images: 1 image is still attached"));
    assert_eq!(f.pending(), ["#1 one.png"]);
}

/// Images and Ask (docs/ask-code-modes.md): `/ask` takes the attached images
/// along, and `/visual-debug` follows the session's mode, `fix` aside.
#[tokio::test]
async fn images_follow_the_mode_of_the_message() {
    let mut f = fixture(Scripted::new(vec![Say::Text("a margin")]).reading_images(YES)).await;
    f.run("/attach one.png").await;
    f.run("/ask what is wrong?").await;
    assert!(f.last_turn().contains(&"<image>".to_string()));
    assert!(f.pending().is_empty());
    assert_eq!(
        f.app.messages.last().unwrap().chat_mode,
        Some(ChatMode::Ask)
    );

    f.run("/ask").await;
    f.model
        .say(vec![write("a.css", "hacked"), Say::Text("the margin")]);
    f.run("/visual-debug one.png").await;
    let requests = f.model.requests();
    let system = requests.last().unwrap().system.as_deref().unwrap();
    assert!(system.contains(crate::llm::agent::chat_mode::ASK_SYSTEM_PROMPT));
    assert!(f.app.approvals.is_empty());

    f.model
        .say(vec![read("a.css"), write("a.css", "margin: 0\n")]);
    f.run("/visual-debug fix one.png").await;
    assert!(!f.app.approvals.is_empty(), "{}", f.said());
    assert_eq!(f.app.shown_mode().label(), "Code, this message");
    assert_eq!(f.app.session_mode(), ChatMode::Ask);
}

/// What was typed comes back with its mode when the images are refused.
#[tokio::test]
async fn a_refused_ask_message_comes_back_whole() {
    let mut f = fixture(Scripted::new(vec![]).reading_images(Cap::Declared(false))).await;
    f.run("/attach one.png").await;
    f.run("/ask what is wrong?").await;
    assert!(f.model.requests().is_empty());
    assert_eq!(f.app.input_text(), "/ask what is wrong?");
    assert_eq!(f.pending(), ["#1 one.png"]);
}
