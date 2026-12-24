//! The `/mcp` screen.

use super::header::spinner;
use super::list::{filter_line, nothing, render_list, Item, List};
use crate::config::{McpExpose, McpServerConfig};
use crate::tui::app::{plural, App};
use crate::tui::text::visible;
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    Frame,
};

/// What `expose` says, in words.
fn exposure(server: &McpServerConfig) -> &'static str {
    match server.expose {
        McpExpose::Always => "always offered to the model",
        McpExpose::FullProfile => "offered with the full tool profile only",
        McpExpose::Never => "never offered to the model",
    }
}

pub(super) fn render_mcp(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let items = app.shown_mcp_servers().into_iter().map(|status| {
        let server = &status.server;
        let connecting = app.mcp.connecting.as_ref() == Some(&server.name);
        let (mark, color, state) = if connecting {
            (spinner(app), t.accent, "connecting".to_string())
        } else if status.connected {
            let state = format!("connected, {}", plural(status.tools.len(), "tool"));
            ("✓", t.success, state)
        } else {
            ("✗", t.danger, "not connected".to_string())
        };
        let mut lines = vec![Line::from(vec![
            Span::styled(format!("{mark} "), t.fg(color)),
            Span::styled(visible(&server.name), t.text()),
            Span::styled(format!("  {state}"), t.muted()),
        ])];
        if let Some(error) = status.error.as_ref().filter(|_| !connecting) {
            let error = format!("  {}", visible(error));
            lines.push(Line::styled(error, t.fg(t.danger)));
        }
        // How many arguments, never which: one can be a token.
        let arguments = plural(server.args.len(), "argument");
        let about = format!(
            "  {} · {arguments} · {}",
            visible(&server.command),
            exposure(server)
        );
        let mut body = vec![Line::styled(about, t.muted())];
        if app.mcp.open {
            let prefix = format!("mcp__{}__", server.name);
            let tools = status.tools.iter().map(|tool| {
                let name = tool.strip_prefix(&prefix).unwrap_or(tool);
                let mut line = vec![Span::styled(format!("    {}", visible(name)), t.text())];
                if server.read_only_tools.iter().any(|only| only == name) {
                    line.push(Span::styled("  read-only", t.muted()));
                }
                Line::from(line)
            });
            body.extend(tools);
            if status.tools.is_empty() {
                body.push(Line::styled("    No tools", t.muted()));
            }
        }
        Item {
            lines,
            body,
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
        selected: app.mcp.position.selected,
        position: Some(&app.mcp.position),
        ..Default::default()
    };
    render_list(f, app, area, list);
}

#[cfg(test)]
mod tests {
    use crate::tui::events::AppMode;
    use crate::tui::render::tests::{render_to_string, test_app};

    #[tokio::test]
    async fn mcp_view_shows_empty_state_message() {
        let mut app = test_app().await;
        app.mode = AppMode::Mcp;

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("No MCP servers configured"));
    }
}
