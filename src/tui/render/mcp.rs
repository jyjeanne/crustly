//! The `/mcp` screen.

use super::list::{filter_line, nothing, render_list, Item, List};
use crate::tui::app::App;
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    Frame,
};

pub(super) fn render_mcp(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let items = app.shown_mcp_servers().into_iter().map(|server| {
        let (mark, color, state) = if server.connected {
            let state = format!("connected, {} tools", server.tool_count);
            ("✓ ", t.success, state)
        } else {
            ("✗ ", t.danger, "not connected".to_string())
        };
        let mut lines = vec![Line::from(vec![
            Span::styled(mark, t.fg(color)),
            Span::styled(server.name.clone(), t.text()),
            Span::styled(format!("  {}  {state}", server.command), t.muted()),
        ])];
        if let Some(error) = &server.error {
            lines.push(Line::styled(format!("  {error}"), t.fg(t.danger)));
        }
        Item {
            lines,
            ..Default::default()
        }
    });
    let items: Vec<_> = items.collect();
    let mut head = filter_line(app);
    if items.is_empty() {
        head.push(nothing(
            app,
            "No MCP servers configured. Add entries under [[mcp.servers]] in config.toml.",
        ));
    }
    let list = List {
        head,
        items,
        selected: app.mcp_selected,
        ..Default::default()
    };
    render_list(f, app, area, list);
}

#[cfg(test)]
mod tests {
    use crate::tui::events::AppMode;
    use crate::tui::render::tests::{render_to_string, test_app};

    #[tokio::test]
    async fn mcp_view_shows_connected_server_with_tool_count() {
        let mut app = test_app().await;
        app.mode = AppMode::Mcp;
        app.mcp_status = vec![crate::mcp::McpServerStatus {
            name: "my-server".to_string(),
            command: "my-mcp-binary".to_string(),
            connected: true,
            tool_count: 5,
            error: None,
            unknown_read_only: Vec::new(),
        }];

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("my-server"));
        assert!(screen.contains("connected, 5 tools"));
    }

    #[tokio::test]
    async fn mcp_view_shows_connection_error() {
        let mut app = test_app().await;
        app.mode = AppMode::Mcp;
        app.mcp_status = vec![crate::mcp::McpServerStatus {
            name: "broken-server".to_string(),
            command: "nonexistent-binary".to_string(),
            connected: false,
            tool_count: 0,
            error: Some("No such file or directory".to_string()),
            unknown_read_only: Vec::new(),
        }];

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("broken-server"));
        assert!(screen.contains("not connected"));
        assert!(screen.contains("No such file or directory"));
    }

    #[tokio::test]
    async fn mcp_view_shows_empty_state_message() {
        let mut app = test_app().await;
        app.mode = AppMode::Mcp;

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("No MCP servers configured"));
    }
}
