//! The `/mcp` screen: the servers, their tools, and connecting one again
//! (docs/tui-redesign.md §7.12).

use super::app::App;
use super::events::{AppMode, Handed, TuiEvent};
use super::keymap;
use super::lists::holds;
use super::models::BUSY;
use super::review::Position;
use crate::llm::tools::registry::ToolRegistry;
use crate::mcp::McpServerStatus;
use anyhow::Result;
use crossterm::event::KeyEvent;
use std::sync::Arc;

/// State of the screen, and of the server being connected again.
#[derive(Default)]
pub struct McpView {
    pub position: Position,
    /// Whether the tools of the chosen server are listed.
    pub open: bool,
    /// The name of the server being connected again.
    pub connecting: Option<String>,
    /// Its new tools, while an answer uses the old ones.
    connected: Option<(McpServerStatus, ToolRegistry)>,
}

impl App {
    /// The state of the configured MCP servers after startup.
    pub fn set_mcp_status(&mut self, status: Vec<McpServerStatus>) {
        self.mcp_status = status;
    }

    pub(super) async fn open_mcp(&mut self) -> Result<()> {
        self.mcp.position = Position::default();
        self.mcp.open = false;
        self.switch_mode(AppMode::Mcp).await
    }

    /// The MCP servers the filter leaves.
    pub(super) fn shown_mcp_servers(&self) -> Vec<&McpServerStatus> {
        let shown = self.mcp_status.iter().filter(|status| {
            let server = &status.server;
            holds(&self.filter.query, &[&server.name, &server.command])
        });
        shown.collect()
    }

    pub(super) fn chosen_mcp_server(&self) -> Option<&McpServerStatus> {
        let shown = self.shown_mcp_servers();
        shown.get(self.mcp.position.selected).copied()
    }

    pub(super) async fn handle_mcp_key(&mut self, event: KeyEvent) -> Result<()> {
        if self.filter_key(&event) {
            return Ok(());
        }
        let len = self.shown_mcp_servers().len();
        if self.mcp.position.moves(&event, len) {
            return Ok(());
        }
        if keymap::BACK.pressed(&event) {
            return self.switch_mode(AppMode::Chat).await;
        }
        let Some(status) = self.chosen_mcp_server() else {
            return Ok(());
        };
        if keymap::OPEN.pressed(&event) {
            self.mcp.open = !self.mcp.open;
        } else if keymap::COPY_ERROR.pressed(&event) {
            if let Some(error) = &status.error {
                match self.clipboard.set_text(error.clone()) {
                    Ok(()) => self.notify("Error copied"),
                    Err(e) => self.error_message = Some(format!("Couldn't copy: {e}")),
                }
            }
        } else if keymap::RECONNECT.pressed(&event) {
            let server = status.server.clone();
            if let Some(name) = &self.mcp.connecting {
                self.notify(format!("Wait until {name} is connected"));
            } else if !self.is_idle() {
                self.notify(BUSY);
            } else {
                self.mcp.connecting = Some(server.name.clone());
                let sender = self.event_sender();
                tokio::spawn(async move {
                    let mut tools = ToolRegistry::new();
                    let status = tools.connect_mcp_server(&server).await;
                    let handed = Handed::new((status, tools));
                    let _ = sender.send(TuiEvent::McpReconnected(handed));
                });
            }
        }
        Ok(())
    }

    pub(super) fn mcp_reconnected(&mut self, handed: Handed<(McpServerStatus, ToolRegistry)>) {
        self.mcp.connected = handed.take();
        self.use_reconnected_mcp();
    }

    /// Give the agent the tools of the server connected again, once no answer
    /// uses the old ones. A server that no longer answers has none.
    pub(super) fn use_reconnected_mcp(&mut self) {
        if !self.is_idle() {
            return;
        }
        let Some((status, tools)) = self.mcp.connected.take() else {
            return;
        };
        let name = status.server.name.clone();
        let mut servers = self.mcp_status.iter_mut();
        let Some(old) = servers.find(|old| old.server.name == name) else {
            self.mcp.connecting = None;
            return;
        };
        let Some(service) = Arc::get_mut(&mut self.agent_service) else {
            self.mcp.connected = Some((status, tools));
            return;
        };
        service.replace_mcp_tools(&old.tools, tools);
        *old = status.clone();
        self.mcp.connecting = None;
        self.refresh_context_usage();
        if status.connected {
            self.notify(format!("{name} is connected again"));
        } else {
            self.notify(format!("{name} is not connected"));
        }
        let unknown = status.unknown_read_only.iter();
        let warnings: Vec<_> = unknown
            .map(|tool| crate::cli::unknown_read_only_tool(&name, tool))
            .collect();
        if !warnings.is_empty() {
            self.say(format!("! {}", warnings.join("\n")));
        }
    }
}

#[cfg(test)]
mod tests;
