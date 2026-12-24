use super::*;
use crate::config::{McpExpose, McpServerConfig};
use crate::llm::agent::test_support::{self, Scripted};
use crate::llm::agent::AgentService;
use crate::tui::render::tests::render_to_string;
use crossterm::event::KeyCode;

async fn app(servers: Vec<McpServerStatus>) -> App {
    let context = test_support::context().await;
    let agent = AgentService::new(Arc::new(Scripted::new(vec![])), context.clone());
    let mut app = App::new(Arc::new(agent), context);
    app.set_mcp_status(servers);
    assert!(app.try_handle_slash_command("/mcp").await.unwrap());
    app
}

async fn key(app: &mut App, code: KeyCode) {
    let event = TuiEvent::Key(KeyEvent::from(code));
    app.handle_event(event).await.unwrap();
}

fn status(name: &str, command: &str, args: &[&str]) -> McpServerStatus {
    McpServerStatus {
        server: McpServerConfig {
            name: name.to_string(),
            command: command.to_string(),
            args: args.iter().map(|arg| arg.to_string()).collect(),
            expose: McpExpose::FullProfile,
            read_only_tools: vec!["look".to_string()],
        },
        ..Default::default()
    }
}

#[tokio::test]
async fn a_server_shows_its_tools_and_only_how_many_arguments() {
    let secret = "argument-to-keep-out";
    let mut server = status("files", "npx", &["-y", secret]);
    server.connected = true;
    let tools = (0..40).map(|i| format!("mcp__files__tool-{i:02}"));
    server.tools = std::iter::once("mcp__files__look".to_string())
        .chain(tools)
        .collect();
    let mut app = app(vec![server]).await;
    assert_eq!(app.mode, AppMode::Mcp);
    let shown = render_to_string(&app, 100, 24);
    for says in [
        "files  connected, 41 tools",
        "npx · 2 arguments · offered with the full tool profile only",
    ] {
        assert!(shown.contains(says), "{says}\n{shown}");
    }
    assert!(!shown.contains("tool-00"));

    key(&mut app, KeyCode::Enter).await;
    let shown = render_to_string(&app, 100, 24);
    assert!(shown.contains("look  read-only") && shown.contains("tool-00"));
    // More of them than rows.
    let mut shown = String::new();
    for _ in 0..5 {
        shown = render_to_string(&app, 100, 24);
        assert!(!shown.contains(secret));
        key(&mut app, KeyCode::PageDown).await;
    }
    assert!(shown.contains("tool-39"), "{shown}");
    key(&mut app, KeyCode::Enter).await;
    assert!(!render_to_string(&app, 100, 24).contains("tool-39"));
}

#[tokio::test]
async fn y_copies_the_error() {
    use std::result::Result;
    #[derive(Default)]
    struct Fake(std::sync::Mutex<String>);
    impl crate::tui::clipboard::Clipboard for Fake {
        fn text(&self) -> Result<Option<String>, String> {
            Err("not read".to_string())
        }
        fn image(&self) -> Result<Option<crate::tui::clipboard::Pixels>, String> {
            Err("not read".to_string())
        }
        fn set_text(&self, text: String) -> Result<(), String> {
            *self.0.lock().unwrap() = text;
            Ok(())
        }
    }
    let clipboard = Arc::new(Fake::default());
    let mut server = status("broken", "nope", &[]);
    server.error = Some("failed to spawn".to_string());
    let mut app = app(vec![server]).await;
    app.clipboard = clipboard.clone();
    assert!(render_to_string(&app, 100, 24).contains("failed to spawn"));
    key(&mut app, KeyCode::Char('y')).await;
    assert_eq!(app.notice(), Some("Error copied"));
    assert_eq!(*clipboard.0.lock().unwrap(), "failed to spawn");
}

/// The agent gets the tools of the server as it is now, and nothing changes
/// under an answer in progress.
#[cfg(unix)]
#[tokio::test]
async fn r_connects_a_server_again() {
    const SERVER: &str = r#"
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
  case "$line" in
    *'"initialize"'*) r='{}' ;;
    *) r="{\"tools\":[{\"name\":\"$(cat "$1")\",\"description\":\"d\",\"inputSchema\":{\"type\":\"object\"}}]}" ;;
  esac
  printf '{"jsonrpc":"2.0","id":%s,"result":%s}\n' "$id" "$r"
done
"#;
    let dir = tempfile::tempdir().unwrap();
    let says = dir.path().join("tool");
    std::fs::write(&says, "first").unwrap();
    let server = status("srv", "sh", &["-c", SERVER, "sh", says.to_str().unwrap()]);

    let mut registry = ToolRegistry::new();
    let connected = registry.connect_mcp_server(&server.server).await;
    assert_eq!(connected.tools, ["mcp__srv__first"]);
    let mut app = app(vec![connected]).await;
    let service = Arc::get_mut(&mut app.agent_service).unwrap();
    service.replace_mcp_tools(&[], registry);
    let offers = |app: &App| {
        let tools = app
            .agent_service
            .exposed_tool_names(crate::llm::agent::ChatMode::Code);
        tools.into_iter().collect::<Vec<_>>()
    };
    assert_eq!(offers(&app), ["mcp__srv__first"]);

    app.is_processing = true;
    key(&mut app, KeyCode::Char('r')).await;
    assert_eq!(app.notice(), Some(BUSY));
    assert!(app.mcp.connecting.is_none());
    app.is_processing = false;

    std::fs::write(&says, "second").unwrap();
    key(&mut app, KeyCode::Char('r')).await;
    assert!(render_to_string(&app, 100, 24).contains("connecting"));
    let event = loop {
        let event = app.next_event().await.unwrap();
        if matches!(event, TuiEvent::McpReconnected(_)) {
            break event;
        }
    };
    // An answer began meanwhile: it keeps its tools until its end.
    app.is_processing = true;
    app.handle_event(event).await.unwrap();
    assert_eq!(offers(&app), ["mcp__srv__first"]);
    app.is_processing = false;
    app.handle_event(TuiEvent::Tick).await.unwrap();
    assert_eq!(offers(&app), ["mcp__srv__second"]);
    assert_eq!(app.mcp_status[0].tools, ["mcp__srv__second"]);
    assert_eq!(app.notice(), Some("srv is connected again"));
    // `look`, which it does not have, is said.
    assert!(app.messages.last().unwrap().content.contains("look"));

    // It is gone: so are its tools.
    app.mcp_status[0].server.command = "definitely-not-a-real-binary".to_string();
    key(&mut app, KeyCode::Char('r')).await;
    while app.mcp.connecting.is_some() {
        let event = app.next_event().await.unwrap();
        app.handle_event(event).await.unwrap();
    }
    assert!(offers(&app).is_empty());
    assert!(!app.mcp_status[0].connected && app.mcp_status[0].error.is_some());
}
