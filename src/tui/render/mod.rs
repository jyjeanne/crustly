//! TUI Rendering
//!
//! Main rendering logic for the terminal interface.
//! `render` lays the zones out; each zone and each screen has a module.

mod chat;
mod file_picker;
mod header;
mod help;
mod input;
mod list;
mod llama_cpp;
mod mcp;
mod memory;
mod model_info;
mod ollama;
mod plan;
mod sessions;
mod settings;
mod skills;
mod status_bar;
mod welcome;

use super::approvals;
use crate::tui::app::App;
use crate::tui::events::AppMode;
use chat::render_chat;
use file_picker::render_file_picker;
use header::render_header;
use help::render_help;
use input::{input_box_height, render_input};
use llama_cpp::render_llama_cpp_models;
use mcp::render_mcp;
use memory::render_memory;
use model_info::render_model_info;
use ollama::{render_model_download, render_provider_switch};
use plan::{plan_help_height, render_plan, render_plan_help};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    Frame,
};
use sessions::render_sessions;
use settings::render_settings;
use skills::render_skills;
use status_bar::render_status_bar;

/// Render the entire UI
pub fn render(f: &mut Frame, app: &App) {
    let size = f.area();
    let asking = !app.approvals.is_empty();
    if asking && (size.width < approvals::MIN_WIDTH || size.height < approvals::MIN_HEIGHT) {
        approvals::render_too_small(f, app);
        return;
    }

    let dock_height = match app.mode {
        _ if asking => approvals::card_height(app, size.width, size.height),
        AppMode::Chat => input_box_height(app),
        AppMode::Plan => plan_help_height(size.width),
        _ => 0,
    };
    // On a small terminal the transcript needs the header's rows more.
    let header_height = if size.height < 16 { 0 } else { 4 };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(header_height), // Header (2 lines)
            Constraint::Min(3),                // Main content
            Constraint::Length(dock_height),   // Input, or what asks for one
            Constraint::Length(1),             // Status bar
        ])
        .split(size);

    render_status_bar(f, app, chunks[3]);
    if app.approvals.shows_details() {
        let area = Rect {
            height: size.height - 1,
            ..size
        };
        approvals::render_details(f, app, area);
        return;
    }

    // Render components based on mode
    render_header(f, app, chunks[0]);

    match app.mode {
        AppMode::Chat => {
            render_chat(f, app, chunks[1]);
            if !asking {
                render_input(f, app, chunks[2]);
            }
        }
        AppMode::Plan => {
            render_plan(f, app, chunks[1]);
            if !asking {
                render_plan_help(f, chunks[2]);
            }
        }
        AppMode::Sessions => {
            render_sessions(f, app, chunks[1]);
        }
        AppMode::Help => {
            render_help(f, app, chunks[1]);
        }
        AppMode::Settings => {
            render_settings(f, app, chunks[1]);
        }
        AppMode::FilePicker => {
            render_file_picker(f, app, chunks[1]);
        }
        AppMode::ModelDownload => {
            render_model_download(f, app, chunks[1]);
        }
        AppMode::ModelInfo => {
            render_model_info(f, app, chunks[1]);
        }
        AppMode::ProviderSwitch => {
            render_provider_switch(f, app, chunks[1]);
        }
        AppMode::LlamaCppModelPicker => {
            render_llama_cpp_models(f, app, chunks[1]);
        }
        AppMode::Proposal => super::architect::render_proposal(f, app, chunks[1]),
        AppMode::ProjectInit => super::project::render_init(f, app, chunks[1]),
        AppMode::ProjectText => super::project::render_text(f, app, chunks[1]),
        AppMode::Skills => {
            render_skills(f, app, chunks[1]);
        }
        AppMode::Mcp => {
            render_mcp(f, app, chunks[1]);
        }
        AppMode::Memory => {
            render_memory(f, app, chunks[1]);
        }
    }

    if asking {
        approvals::render_card(f, app, chunks[2]);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::db::Database;
    use crate::llm::agent::AgentService;
    use crate::llm::provider::{
        LLMRequest, LLMResponse, Provider, ProviderStream, Result as ProviderResult,
    };
    use crate::services::ServiceContext;
    use crate::tui::app::DisplayMessage;
    use async_trait::async_trait;
    use ratatui::backend::TestBackend;
    use ratatui::text::Line;
    use ratatui::Terminal;
    use std::sync::Arc;

    /// Minimal `Provider` stub - these tests only exercise rendering, never
    /// an actual `complete()`/`stream()` call.
    struct DummyProvider;

    #[async_trait]
    impl Provider for DummyProvider {
        async fn complete(&self, _request: LLMRequest) -> ProviderResult<LLMResponse> {
            unimplemented!("rendering tests never call complete()")
        }
        async fn stream(&self, _request: LLMRequest) -> ProviderResult<ProviderStream> {
            unimplemented!("rendering tests never call stream()")
        }
        fn name(&self) -> &str {
            "dummy"
        }
        fn default_model(&self) -> &str {
            "dummy-model"
        }
        fn supported_models(&self) -> Vec<String> {
            vec!["dummy-model".to_string()]
        }
        fn context_window(&self, _model: &str) -> Option<u32> {
            Some(4096)
        }
        fn calculate_cost(&self, _model: &str, _input: u32, _output: u32) -> f64 {
            0.0
        }
    }

    pub(super) async fn test_app() -> App {
        let db = Database::connect_in_memory().await.expect("in-memory db");
        db.run_migrations().await.expect("run migrations");
        let context = ServiceContext::new(db.pool().clone());
        let agent_service = Arc::new(AgentService::new(Arc::new(DummyProvider), context.clone()));
        App::new(agent_service, context)
    }

    /// Render `app` into a small offscreen buffer and return its text
    /// content as a single string, for substring assertions.
    pub(crate) fn render_to_string(app: &App, width: u16, height: u16) -> String {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).expect("create terminal");
        terminal.draw(|f| render(f, app)).expect("draw frame");

        let buffer = terminal.backend().buffer();
        let mut out = String::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                out.push_str(buffer[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    /// Flatten a rendered line's spans into plain text.
    pub(super) fn line_text(line: &Line<'_>) -> String {
        line.spans.iter().map(|s| s.content.as_ref()).collect()
    }

    pub(super) fn assistant_message(content: &str) -> DisplayMessage {
        DisplayMessage {
            id: uuid::Uuid::new_v4(),
            role: "assistant".to_string(),
            content: content.to_string(),
            earlier: Vec::new(),
            stored_id: None,
            thinking_text: None,
            thinking_expanded: false,
            timestamp: chrono::Utc::now(),
            token_count: None,
            cost: None,
            provider_name: None,
            perf_metrics: None,
            tokens_per_second: None,
        }
    }
}
