//! Lot 4b of docs/tui-redesign.md: AT-43 to AT-47 (AT-44 is also in
//! `ollama_download.rs`).

use super::*;
use crate::llm::agent::test_support::{self, Scripted};
use crate::llm::agent::AgentService;
use crate::tui::render::tests::render_to_string;
use crossterm::event::KeyModifiers;
use std::sync::Mutex;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Notify;

async fn app(dir: &Path) -> App {
    let context = test_support::context().await;
    let agent = AgentService::new(Arc::new(Scripted::new(vec![])), context.clone());
    let mut app = App::new(Arc::new(agent), context);
    app.create_new_session().await.unwrap();
    app.set_llama_cpp_models_dir(dir.to_path_buf());
    // Nobody listens there.
    app.set_ollama_host("http://127.0.0.1:1".to_string());
    app
}

async fn key(app: &mut App, code: KeyCode) {
    held(app, code, KeyModifiers::NONE).await;
}

async fn held(app: &mut App, code: KeyCode, modifiers: KeyModifiers) {
    let event = TuiEvent::Key(KeyEvent::new(code, modifiers));
    app.handle_event(event).await.unwrap();
}

async fn letter(app: &mut App, c: char) {
    key(app, KeyCode::Char(c)).await;
}

/// Handle events until `done`.
async fn until(app: &mut App, done: impl Fn(&App) -> bool) {
    while !done(app) {
        let event = tokio::time::timeout(Duration::from_secs(20), app.next_event());
        let event = event.await.expect("it happens").unwrap();
        app.handle_event(event).await.unwrap();
    }
}

fn idle(app: &App, engine: Engine) -> bool {
    !app.models_awaited(engine) && app.models.tab(engine).deleting.is_none()
}

fn screen(app: &App) -> String {
    render_to_string(app, 100, 30)
}

fn suggestion(app: &App) -> &'static str {
    match app.chosen_model() {
        Some(Row::Suggested(at)) => CURATED_MODELS[at],
        row => panic!("{row:?}"),
    }
}

fn file(path: PathBuf, needs: Option<u64>) -> LlamaCppModelSummary {
    LlamaCppModelSummary {
        path,
        size_bytes: 1_000_000,
        quantization_hint: None,
        architecture: None,
        parameter_count: None,
        context_length: None,
        has_chat_template: false,
        display_name: None,
        estimated_memory_bytes: needs,
        estimated_memory_includes_kv_cache: false,
        estimated_memory_context_length: None,
        is_mmproj: false,
        mmproj_path: None,
    }
}

fn installed(names: &[&str]) -> TuiEvent {
    let models = names.iter().map(|name| OllamaModel {
        name: name.to_string(),
        size_bytes: 5_046_586_573,
        modified_at: "2026-11-02T10:00:00Z".to_string(),
    });
    TuiEvent::Models(ModelsEvent::Installed(Ok(models.collect())))
}

/// Answers every request with the head and the body `answer` gives, the body
/// in two parts: the second waits for `go`.
struct Server {
    url: String,
    #[cfg_attr(not(feature = "ollama"), allow(dead_code))]
    go: Arc<Notify>,
    requests: Arc<Mutex<Vec<String>>>,
}

type Answer = (String, Vec<u8>, Vec<u8>);

async fn server(answer: impl Fn(&str) -> Answer + Send + Sync + 'static) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (go, requests) = (Arc::new(Notify::new()), Arc::new(Mutex::new(Vec::new())));
    let (gate, log, answer) = (go.clone(), requests.clone(), Arc::new(answer));
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let (gate, log, answer) = (gate.clone(), log.clone(), answer.clone());
            tokio::spawn(async move {
                let mut request = Vec::new();
                while !request.windows(4).any(|end| end == b"\r\n\r\n") {
                    let mut bytes = [0u8; 1024];
                    match socket.read(&mut bytes).await {
                        Ok(read) if read > 0 => request.extend_from_slice(&bytes[..read]),
                        _ => return,
                    }
                }
                let request = String::from_utf8_lossy(&request).into_owned();
                let (head, first, rest) = answer(&request);
                log.lock().unwrap().push(request);
                let head = format!("HTTP/1.1 {head}\r\nConnection: close\r\n\r\n");
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(&first).await;
                let _ = socket.flush().await;
                if !rest.is_empty() {
                    gate.notified().await;
                    let _ = socket.write_all(&rest).await;
                }
                let _ = socket.shutdown().await;
            });
        }
    });
    Server { url, go, requests }
}

#[cfg(feature = "gguf-management")]
fn weights() -> Vec<u8> {
    (0..1000u32).map(|i| (i % 251) as u8).collect()
}

/// A 1000-byte file of which 410 come, then the rest once told to. It can be
/// resumed.
#[cfg(feature = "gguf-management")]
async fn file_server() -> Server {
    server(|request| {
        let from = request
            .to_lowercase()
            .split_once("range: bytes=")
            .and_then(|(_, range)| range.split('-').next()?.parse::<usize>().ok());
        let body = weights();
        match from {
            Some(from) => (
                format!(
                    "206 Partial Content\r\nContent-Range: bytes {from}-999/1000\r\nContent-Length: {}",
                    1000 - from
                ),
                body[from..].to_vec(),
                Vec::new(),
            ),
            None => (
                "200 OK\r\nContent-Length: 1000".to_string(),
                body[..410].to_vec(),
                body[410..].to_vec(),
            ),
        }
    })
    .await
}

/// `Ctrl+G`, `n`, the address, `Enter`.
#[cfg(feature = "gguf-management")]
async fn download_file(app: &mut App, source: &str) {
    held(app, KeyCode::Char('g'), KeyModifiers::CONTROL).await;
    until(app, |app| idle(app, Engine::LlamaCpp)).await;
    letter(app, 'n').await;
    let paste = TuiEvent::Paste(format!("{source}\nignored"));
    app.handle_event(paste).await.unwrap();
    key(app, KeyCode::Enter).await;
}

#[cfg(feature = "gguf-management")]
fn far(app: &App) -> Option<String> {
    let download = app.models.llama_cpp.download.as_ref()?;
    download.fraction.map(percent)
}

/// AT-43 and AT-45: a download outlives the screen, and `k` outlives the
/// application.
#[cfg(feature = "gguf-management")]
#[tokio::test]
async fn at_43_at_45_a_download_goes_on_stops_and_is_resumed() {
    let dir = tempfile::tempdir().unwrap();
    let server = file_server().await;
    let url = format!("{}/repo/m.gguf", server.url);
    let part = dir.path().join("m.gguf.part");
    let record = dir.path().join("m.gguf.part.json");

    let mut first = app(dir.path()).await;
    download_file(&mut first, &url).await;
    until(&mut first, |app| far(app).as_deref() == Some("41%")).await;
    let shown = screen(&first);
    assert!(
        shown.contains("41%") && shown.contains("▌ ↓ m.gguf"),
        "{shown}"
    );
    let id = first.models.llama_cpp.download.as_ref().unwrap().id;

    key(&mut first, KeyCode::Esc).await;
    assert_eq!(first.mode, AppMode::Chat);
    assert_eq!(first.notice(), Some("Download continues in the background"));
    let shown = screen(&first);
    assert!(shown.lines().next().unwrap().contains("↓ 41%"), "{shown}");
    held(&mut first, KeyCode::Char('c'), KeyModifiers::CONTROL).await;
    let stops = "1 download will stop. Press Ctrl+C again to quit";
    assert_eq!(first.notice(), Some(stops));

    // The other tab says how far it is.
    held(&mut first, KeyCode::Char('w'), KeyModifiers::CONTROL).await;
    let shown = screen(&first);
    assert!(
        shown.contains("[Ollama]") && shown.contains("llama.cpp ↓41%"),
        "{shown}"
    );
    key(&mut first, KeyCode::Tab).await;
    until(&mut first, |app| idle(app, Engine::LlamaCpp)).await;
    assert_eq!(first.models.llama_cpp.download.as_ref().unwrap().id, id);
    assert_eq!(far(&first).as_deref(), Some("41%"));

    for no in [KeyCode::Char('n'), KeyCode::Esc] {
        letter(&mut first, 'x').await;
        let shown = screen(&first);
        for says in ["Stop downloading m.gguf?", "k stop and keep", "n continue"] {
            assert!(shown.contains(says), "{says}\n{shown}");
        }
        key(&mut first, no).await;
        let download = first.models.llama_cpp.download.as_ref().unwrap();
        assert!(first.confirm.is_none() && !download.stopping);
    }
    letter(&mut first, 'x').await;
    letter(&mut first, 'k').await;
    until(&mut first, |app| app.models.llama_cpp.download.is_none()).await;
    assert_eq!(std::fs::read(&part).unwrap(), weights()[..410]);
    assert!(record.exists());
    let shown = screen(&first);
    assert!(shown.contains("m.gguf  stopped at 41%"), "{shown}");
    drop(first);

    let mut second = app(dir.path()).await;
    held(&mut second, KeyCode::Char('g'), KeyModifiers::CONTROL).await;
    until(&mut second, |app| idle(app, Engine::LlamaCpp)).await;
    assert!(screen(&second).contains("stopped at 41%"));
    key(&mut second, KeyCode::Enter).await;
    until(&mut second, |app| app.models.llama_cpp.download.is_none()).await;
    assert!(server.requests.lock().unwrap()[1]
        .to_lowercase()
        .contains("range: bytes=410-"));
    assert_eq!(std::fs::read(dir.path().join("m.gguf")).unwrap(), weights());
    assert!(!part.exists() && !record.exists());
    assert_eq!(second.notice(), Some("Downloaded m.gguf"));
    // Listed at once, chosen, and not in use.
    let chosen = second.chosen_model().unwrap();
    assert!(matches!(chosen, Row::File(0)) && !second.model_in_use(chosen));

    download_file(&mut second, &url).await;
    assert_eq!(second.notice(), Some("m.gguf is already here"));
}

#[cfg(feature = "gguf-management")]
#[tokio::test]
async fn at_45_y_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let server = file_server().await;
    let mut app = app(dir.path()).await;
    download_file(&mut app, &format!("{}/m.gguf", server.url)).await;
    until(&mut app, |app| far(app).as_deref() == Some("41%")).await;
    letter(&mut app, 'x').await;
    letter(&mut app, 'y').await;
    assert!(screen(&app).contains("stopping"));
    until(&mut app, |app| app.models.llama_cpp.download.is_none()).await;
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    assert!(screen(&app).contains("No .gguf files in"));
}

/// The address of a download can hold a secret: then a later run cannot
/// resume it, and what was begun from elsewhere is not mixed with it.
#[cfg(feature = "gguf-management")]
#[tokio::test]
async fn a_part_from_another_address_is_not_resumed() {
    let dir = tempfile::tempdir().unwrap();
    let server = file_server().await;
    let place = server.url.strip_prefix("http://").unwrap();
    let signed = format!("http://me:{}@{place}/m.gguf", "word");
    let mut first = app(dir.path()).await;
    download_file(&mut first, &signed).await;
    until(&mut first, |app| far(app).as_deref() == Some("41%")).await;
    letter(&mut first, 'x').await;
    letter(&mut first, 'k').await;
    until(&mut first, |app| app.models.llama_cpp.download.is_none()).await;
    assert!(!dir.path().join("m.gguf.part.json").exists());

    let mut second = app(dir.path()).await;
    held(&mut second, KeyCode::Char('g'), KeyModifiers::CONTROL).await;
    until(&mut second, |app| idle(app, Engine::LlamaCpp)).await;
    key(&mut second, KeyCode::Enter).await;
    assert!(second.models.llama_cpp.download.is_none());
    assert!(second.notice().unwrap().contains("not saved"));
    download_file(&mut second, &signed).await;
    let shown = screen(&second);
    assert!(shown.contains("Start m.gguf again?"), "{shown}");
    letter(&mut second, 'y').await;
    until(&mut second, |app| far(app).as_deref() == Some("41%")).await;
    let last = server.requests.lock().unwrap().last().cloned().unwrap();
    assert!(!last.to_lowercase().contains("range:"), "{last}");

    // The run that began it knows where it comes from.
    first.models.llama_cpp.selected = 0;
    key(&mut first, KeyCode::Enter).await;
    assert!(first.models.llama_cpp.download.is_some() && first.confirm.is_none());
}

#[cfg(feature = "gguf-management")]
#[tokio::test]
async fn a_failure_waits_for_the_screen_and_can_be_tried_again() {
    let dir = tempfile::tempdir().unwrap();
    let failing = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let fails = failing.clone();
    let server = server(move |_| {
        if fails.load(std::sync::atomic::Ordering::SeqCst) {
            (
                "404 Not Found\r\nContent-Length: 0".into(),
                Vec::new(),
                Vec::new(),
            )
        } else {
            (
                "200 OK\r\nContent-Length: 1000".into(),
                weights(),
                Vec::new(),
            )
        }
    })
    .await;
    let mut app = app(dir.path()).await;
    download_file(&mut app, &format!("{}/m.gguf", server.url)).await;
    key(&mut app, KeyCode::Esc).await;
    until(&mut app, |app| app.models.mark().as_deref() == Some("↓ !")).await;
    assert_eq!(app.mode, AppMode::Chat);
    let shown = screen(&app);
    assert!(shown.lines().next().unwrap().contains("↓ !"), "{shown}");

    held(&mut app, KeyCode::Char('w'), KeyModifiers::CONTROL).await;
    assert!(screen(&app).contains("llama.cpp !"));
    key(&mut app, KeyCode::Right).await;
    let shown = screen(&app);
    assert!(
        shown.contains("404") && shown.contains("Enter retry"),
        "{shown}"
    );
    assert_eq!(app.models.mark(), None, "it was seen");

    failing.store(false, std::sync::atomic::Ordering::SeqCst);
    key(&mut app, KeyCode::Enter).await;
    until(&mut app, |app| app.models.llama_cpp.download.is_none()).await;
    assert!(dir.path().join("m.gguf").exists());

    // Its deletion asks, and says when it is in use.
    until(&mut app, |app| idle(app, Engine::LlamaCpp)).await;
    letter(&mut app, 'x').await;
    assert!(screen(&app).contains("Delete the file m.gguf?"));
    letter(&mut app, 'y').await;
    until(&mut app, |app| idle(app, Engine::LlamaCpp)).await;
    assert!(!dir.path().join("m.gguf").exists());
    assert_eq!(app.notice(), Some("Deleted m.gguf"));
}

/// AT-46.
#[tokio::test]
async fn at_46_the_end_of_a_download_changes_no_screen() {
    let dir = tempfile::tempdir().unwrap();
    for (ends, says) in [
        (Ok(()), "Downloaded m:1b"),
        (Err("no space".to_string()), "m:1b was not downloaded"),
    ] {
        for asking in [false, true] {
            let mut app = app(dir.path()).await;
            app.models.ollama.download = Some(Download {
                id: 7,
                source: "m:1b".into(),
                name: "m:1b".into(),
                status: "starting".into(),
                fraction: None,
                failed: None,
                seen: true,
                stopping: false,
                task: None,
            });
            app.switch_mode(AppMode::Sessions).await.unwrap();
            let (response_tx, mut answers) = tokio::sync::mpsc::unbounded_channel();
            if asking {
                let request = crate::tui::events::ToolApprovalRequest {
                    request_id: uuid::Uuid::new_v4(),
                    requester: crate::llm::agent::Requester {
                        session_id: app.current_session.as_ref().unwrap().id,
                        agent: None,
                    },
                    tool_name: "bash".into(),
                    tool_description: "Runs".into(),
                    tool_input: serde_json::json!({"command": "ls"}),
                    capabilities: vec![],
                    preview: None,
                    diff: None,
                    outside_proposal: None,
                    warning: None,
                    response_tx,
                };
                let event = TuiEvent::ToolApprovalRequested(request);
                app.handle_event(event).await.unwrap();
            }
            let ended = |id| TuiEvent::Models(ModelsEvent::Ended(Engine::Ollama, id, ends.clone()));
            // One that was stopped before says nothing.
            app.handle_event(ended(6)).await.unwrap();
            assert_eq!(app.notice(), None);
            app.handle_event(ended(7)).await.unwrap();
            assert_eq!(app.mode, AppMode::Sessions);
            assert_eq!(app.notice(), Some(says));
            assert_eq!(app.approvals.is_empty(), !asking);
            assert!(answers.try_recv().is_err());
        }
    }
}

/// AT-47.
#[tokio::test]
async fn at_47_each_tab_keeps_its_filter() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path()).await;
    held(&mut app, KeyCode::Char('w'), KeyModifiers::CONTROL).await;
    until(&mut app, |app| {
        Engine::ALL.iter().all(|engine| idle(app, *engine))
    })
    .await;
    app.handle_event(installed(&["aaa:1b", "bbb:1b", "bbc:1b"]))
        .await
        .unwrap();
    app.models.files = vec![
        file("/m/one.gguf".into(), None),
        file("/m/two.gguf".into(), None),
    ];

    for c in ['/', 'b', 'b'] {
        letter(&mut app, c).await;
    }
    key(&mut app, KeyCode::Enter).await;
    key(&mut app, KeyCode::Down).await;
    assert_eq!(
        app.model_key(Engine::Ollama, app.chosen_model().unwrap()),
        "bbc:1b"
    );
    key(&mut app, KeyCode::Tab).await;
    assert_eq!(app.models.active, Engine::LlamaCpp);
    assert_eq!(app.filter.query, "");
    assert_eq!(app.model_rows(Engine::LlamaCpp).len(), 2);
    // Found by the name it is shown under, or its file's.
    app.models.files[1].display_name = Some("qwen".into());
    app.filter.query = "qwen".into();
    assert_eq!(app.model_rows(Engine::LlamaCpp), [Row::File(1)]);
    app.filter.query.clear();
    for c in ['/', 't', 'w'] {
        letter(&mut app, c).await;
    }
    key(&mut app, KeyCode::Enter).await;
    key(&mut app, KeyCode::Left).await;
    assert_eq!(app.filter.query, "bb");
    assert_eq!(
        app.model_key(Engine::Ollama, app.chosen_model().unwrap()),
        "bbc:1b"
    );

    let before = app.auto_mode();
    held(&mut app, KeyCode::BackTab, KeyModifiers::SHIFT).await;
    assert_ne!(app.auto_mode(), before);
    assert_eq!(app.models.active, Engine::Ollama);

    // Until the screen closes.
    key(&mut app, KeyCode::Esc).await;
    assert_eq!(app.filter.query, "", "Esc clears the filter first");
    key(&mut app, KeyCode::Esc).await;
    assert_eq!(app.mode, AppMode::Chat);
    held(&mut app, KeyCode::Char('g'), KeyModifiers::CONTROL).await;
    assert_eq!(
        (app.models.active, app.filter.query.as_str()),
        (Engine::LlamaCpp, "")
    );
}

/// AT-14: an Ollama that does not answer is not one without models.
#[cfg(feature = "ollama")]
#[tokio::test]
async fn at_14_a_stopped_ollama_is_not_an_empty_list() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path()).await;
    held(&mut app, KeyCode::Char('w'), KeyModifiers::CONTROL).await;
    until(&mut app, |app| idle(app, Engine::Ollama)).await;
    let shown = screen(&app);
    let says = "Ollama does not answer at 127.0.0.1:1. Start it with ollama serve, then press r.";
    assert!(shown.contains(says), "{shown}");
    assert!(!shown.contains("No models yet"), "{shown}");

    // It is there now, and empty.
    let server = server(|_| {
        let body = br#"{"models":[]}"#.to_vec();
        (
            format!("200 OK\r\nContent-Length: {}", body.len()),
            body,
            Vec::new(),
        )
    })
    .await;
    app.set_ollama_host(server.url.clone());
    letter(&mut app, 'r').await;
    until(&mut app, |app| idle(app, Engine::Ollama)).await;
    let shown = screen(&app);
    assert!(shown.contains("No models yet. Enter pulls the suggested one, n pulls by name."));
    assert!(shown.contains(CURATED_MODELS[0]), "{shown}");
}

/// What Ollama says of its models, and a pull by name from start to end.
#[cfg(feature = "ollama")]
#[tokio::test]
async fn an_ollama_model_is_pulled_by_name_and_used() {
    let dir = tempfile::tempdir().unwrap();
    let pulled = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let done = pulled.clone();
    let server = server(move |request| {
        let ok = "200 OK\r\nContent-Type: application/json".to_string();
        if request.starts_with("POST /api/pull") {
            done.store(true, std::sync::atomic::Ordering::SeqCst);
            let first = concat!(
                "{\"status\":\"pulling manifest\"}\n",
                "{\"status\":\"pulling a\",\"digest\":\"a\",\"total\":100,\"completed\":100}\n",
                "{\"status\":\"pulling b\",\"digest\":\"b\",\"total\":300,\"completed\":64}\n",
            );
            (ok, first.into(), "{\"status\":\"success\"}\n".into())
        } else if request.starts_with("POST /api/show") {
            (ok, br#"{"capabilities":["tools","vision"]}"#.to_vec(), Vec::new())
        } else {
            let there = done.load(std::sync::atomic::Ordering::SeqCst);
            let body = if there {
                r#"{"models":[{"name":"mine:latest","size":5046586573,"modified_at":"2026-11-02T10:00:00Z"}]}"#
            } else {
                r#"{"models":[]}"#
            };
            (ok, body.into(), Vec::new())
        }
    })
    .await;
    let mut app = app(dir.path()).await;
    app.set_ollama_host(server.url.clone());

    held(&mut app, KeyCode::Char('d'), KeyModifiers::CONTROL).await;
    assert!(screen(&app).contains("Download: "), "the name is asked for");
    for c in "miner".chars() {
        letter(&mut app, c).await;
    }
    key(&mut app, KeyCode::Backspace).await;
    key(&mut app, KeyCode::Enter).await;
    let at = |app: &App| {
        let download = app.models.ollama.download.as_ref();
        download.and_then(|download| download.fraction).map(percent)
    };
    until(&mut app, |app| at(app).as_deref() == Some("41%")).await;
    // Only `y` stops this one: Ollama keeps its own files.
    letter(&mut app, 'x').await;
    letter(&mut app, 'k').await;
    assert!(app.confirm.is_some());
    assert!(!screen(&app).contains("k stop"));
    // The question goes with the download.
    server.go.notify_one();
    until(&mut app, |app| app.models.ollama.download.is_none()).await;
    assert!(app.confirm.is_none());
    assert_eq!(app.notice(), Some("Downloaded mine"));
    let capable = |app: &App| {
        let known = app.models.capabilities.get("mine:latest");
        known.is_some_and(|known| known.is_some())
    };
    until(&mut app, capable).await;
    let shown = screen(&app);
    for says in ["[Ollama 1]", "4.7 GB  2026-11-02", "tools · vision"] {
        assert!(shown.contains(says), "{says}\n{shown}");
    }
    assert_ne!(app.provider_name(), "ollama", "it is not activated");

    // An answer in progress keeps its model.
    app.is_processing = true;
    key(&mut app, KeyCode::Enter).await;
    assert_eq!(app.notice(), Some(BUSY));
    assert_eq!(app.mode, AppMode::Models);
    app.is_processing = false;
    key(&mut app, KeyCode::Enter).await;
    assert_eq!(
        (app.provider_name(), app.provider_model()),
        ("ollama", "mine:latest")
    );
    assert_eq!(app.mode, AppMode::Chat);
    let session = app.current_session.as_ref().unwrap();
    assert_eq!(session.model.as_deref(), Some("mine:latest"));
    assert_eq!(session.provider.as_deref(), Some("ollama"));
    // `/model` opens on it, marked and chosen.
    assert!(app.try_handle_slash_command("/model").await.unwrap());
    until(&mut app, |app| idle(app, Engine::Ollama)).await;
    assert!(screen(&app).contains("● mine:latest"));
    app.handle_event(installed(&["aaa:1b", "mine:latest"]))
        .await
        .unwrap();
    assert_eq!(app.chosen_model(), Some(Row::Installed(1)));
}

#[tokio::test]
async fn the_choice_stays_on_its_model() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path()).await;
    held(&mut app, KeyCode::Char('w'), KeyModifiers::CONTROL).await;
    assert_eq!(app.chosen_model(), None, "not before they are read");
    app.handle_event(installed(&["m:1b"])).await.unwrap();
    key(&mut app, KeyCode::Down).await;
    let chosen = suggestion(&app);
    app.handle_event(installed(&["aaa:1b", "m:1b"]))
        .await
        .unwrap();
    assert_eq!(suggestion(&app), chosen);
    app.handle_event(installed(&["aaa:1b", "m:1b", chosen]))
        .await
        .unwrap();
    let row = app.chosen_model().unwrap();
    assert!(matches!(row, Row::Installed(2)));
}

/// A file is loaded beside the model in use, which stays until then.
#[tokio::test]
async fn a_file_is_used_once_loaded_and_no_answer_is_in_progress() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path()).await;
    let before = app.provider_model().to_string();
    held(&mut app, KeyCode::Char('g'), KeyModifiers::CONTROL).await;
    until(&mut app, |app| {
        idle(app, Engine::LlamaCpp) && app.models.hardware.is_some()
    })
    .await;
    let path = dir.path().join("m.gguf");
    app.models.files = vec![file(path.clone(), Some(20 << 30))];
    app.models.hardware = Some(HardwareSummary {
        gpu_name: None,
        vram_available_bytes: None,
        system_ram_total_bytes: Some(8 << 30),
    });
    if cfg!(feature = "gguf-management") {
        assert!(screen(&app).contains("Won't fit"));
        key(&mut app, KeyCode::Enter).await;
        let shown = screen(&app);
        assert!(shown.contains("It needs about 20.0 GB"), "{shown}");
        letter(&mut app, 'n').await;
        assert!(app.models.loading.is_none());
        key(&mut app, KeyCode::Enter).await;
        letter(&mut app, 'y').await;
        // There is no such file, or no llama.cpp in this build.
        assert!(app.models.loading.is_some());
        until(&mut app, |app| app.models.loading.is_none()).await;
        let error = app.error_message.clone().unwrap();
        assert!(error.contains("m.gguf was not loaded"), "{error}");
        assert_eq!(app.provider_model(), before);
    }

    let since = Instant::now().checked_sub(Duration::from_secs(14)).unwrap();
    app.models.loading = Some((path.clone(), since));
    let shown = screen(&app);
    assert!(
        shown.contains("loading 1") || shown.contains("loading 2"),
        "{shown}"
    );
    key(&mut app, KeyCode::Enter).await;
    if !cfg!(feature = "gguf-management") {
        assert_eq!(app.notice(), Some("Wait until m.gguf is loaded"));
    }
    app.confirm = None;
    app.is_processing = true;
    let provider: Arc<dyn Provider> = Arc::new(Scripted::new(vec![]));
    let loaded = ModelsEvent::Loaded(path.clone(), Ok(Handed::new(provider)));
    app.handle_event(TuiEvent::Models(loaded)).await.unwrap();
    app.handle_event(TuiEvent::Tick).await.unwrap();
    assert_eq!(app.models.active_file, None, "an answer uses the other");
    app.is_processing = false;
    app.handle_event(TuiEvent::Tick).await.unwrap();
    assert_eq!(app.models.active_file, Some(path));
    assert_eq!(app.notice(), Some("Switched to m.gguf"));
    assert_eq!(app.mode, AppMode::Models);
    let session = app.current_session.as_ref().unwrap();
    assert_eq!(session.provider.as_deref(), Some("llama-cpp"));
}

#[tokio::test]
async fn a_model_being_deleted_is_not_used_nor_one_being_loaded_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = app(dir.path()).await;
    let before = app.provider_model().to_string();
    held(&mut app, KeyCode::Char('w'), KeyModifiers::CONTROL).await;
    until(&mut app, |app| idle(app, Engine::Ollama)).await;
    app.handle_event(installed(&["demo:1b"])).await.unwrap();
    app.models.ollama.deleting = Some("demo:1b".into());
    key(&mut app, KeyCode::Enter).await;
    assert_eq!(app.notice(), Some("demo:1b is being deleted"));
    assert_eq!(app.provider_model(), before);
    assert_eq!(app.mode, AppMode::Models);

    key(&mut app, KeyCode::Tab).await;
    until(&mut app, |app| idle(app, Engine::LlamaCpp)).await;
    let path = dir.path().join("m.gguf");
    app.models.files = vec![file(path.clone(), None)];
    app.models.llama_cpp.deleting = Some("m.gguf".into());
    key(&mut app, KeyCode::Enter).await;
    assert_eq!(app.notice(), Some("m.gguf is being deleted"));
    assert!(app.models.loading.is_none());

    app.models.llama_cpp.deleting = None;
    app.models.loading = Some((path.clone(), Instant::now()));
    letter(&mut app, 'x').await;
    assert!(app.confirm.is_none());
    app.models.loading = None;
    // Loaded, it waits for the end of an answer.
    app.is_processing = true;
    let provider: Arc<dyn Provider> = Arc::new(Scripted::new(vec![]));
    app.models.loaded = Some((path, provider));
    letter(&mut app, 'x').await;
    assert!(app.confirm.is_none());
    assert_eq!(app.notice(), Some("m.gguf is about to be used"));
}

#[test]
fn a_percentage_is_100_only_at_the_end() {
    assert_eq!(percent(0.999), "99%");
    assert_eq!(percent(1.0), "100%");
    assert_eq!(tagged("qwen"), "qwen:latest");
    assert_eq!(tagged("host:80/org/qwen"), "host:80/org/qwen:latest");
    assert_eq!(tagged("qwen:7b"), "qwen:7b");
}
