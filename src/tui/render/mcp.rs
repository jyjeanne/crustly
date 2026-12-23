//! The `/mcp` screen.

use super::list::{render_list, List};
use crate::tui::app::App;
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders},
    Frame,
};

/// Render the `/mcp` list view.
pub(super) fn render_mcp(f: &mut Frame, app: &App, area: Rect) {
    let mut lines: Vec<Line> = Vec::new();
    let mut items: Vec<Vec<Line>> = Vec::new();

    lines.push(Line::from(Span::styled(
        "Configured MCP servers (↑/↓ to navigate, Esc to close)",
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(""));

    if app.mcp_status.is_empty() {
        lines.push(Line::from(Span::styled(
            "No MCP servers configured. Add entries under [[mcp.servers]] in config.toml.",
            Style::default().fg(Color::DarkGray),
        )));
    } else {
        for (idx, server) in app.mcp_status.iter().enumerate() {
            let is_selected = idx == app.mcp_selected;
            let prefix = if is_selected { "> " } else { "  " };
            let style = if is_selected {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            let status = if server.connected {
                format!("connected, {} tools", server.tool_count)
            } else {
                "not connected".to_string()
            };

            let mut item = vec![Line::from(Span::styled(
                format!("{prefix}{} — {} ({status})", server.name, server.command),
                style,
            ))];
            if let Some(err) = &server.error {
                item.push(Line::from(Span::styled(
                    format!("      {err}"),
                    Style::default().fg(Color::Red),
                )));
            }
            items.push(item);
        }
    }

    render_list(
        f,
        area,
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan))
            .title(Span::styled(
                " /mcp ",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )),
        List {
            head: lines,
            items,
            selected: app.mcp_selected,
            foot: Vec::new(),
        },
    );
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
