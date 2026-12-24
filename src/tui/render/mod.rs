//! Drawing: `render` lays the zones out; each zone and each screen has a
//! module. It reads the `App` and nothing else, neither the clock nor the
//! disk (docs/tui-redesign.md §8.3).

mod activity;
mod chat;
mod confirm;
mod drawer;
mod file_picker;
mod header;
pub(super) mod help;
mod input;
pub(super) mod list;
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
pub(super) mod tools;
mod welcome;

use super::{approvals, attachments, layout};
use crate::tui::app::App;
use crate::tui::events::AppMode;
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    widgets::{Paragraph, Widget, Wrap},
    Frame,
};
use ratatui_textarea::CursorMove;

/// Render the entire UI
pub fn render(f: &mut Frame, app: &App) {
    app.terminal.set(f.area());
    draw(f, app);
    app.theme.finish(f.buffer_mut());
}

fn draw(f: &mut Frame, app: &App) {
    let area = f.area();
    let asking = !app.approvals.is_empty();
    if layout::too_small(area) {
        if asking {
            approvals::render_too_small(f, app);
        } else {
            let says = format!(
                "Terminal too small. Crustly needs {}×{}.",
                layout::MIN_WIDTH,
                layout::MIN_HEIGHT
            );
            f.render_widget(Paragraph::new(says).wrap(Wrap { trim: true }), area);
        }
        return;
    }

    let chat = app.mode == AppMode::Chat;
    let dock = if asking {
        approvals::card_height(app, area.width, area.height)
    } else if app.confirm.is_some() {
        confirm::confirm_height(app, area.width)
    } else if chat {
        let input = layout::input_rows(visual_rows(app, area.width), area.height);
        attachments::input_height(app, area.width, input)
    } else {
        0
    };
    let drawer = chat && layout::drawer_shown(area, app.drawer);
    let zones = layout::zones(area, dock, chat, drawer);

    status_bar::render_status_bar(f, app, zones.status);
    if app.approvals.shows_details() {
        let above = Rect {
            height: area.height - zones.status.height,
            ..area
        };
        return approvals::render_details(f, app, above);
    }

    if chat {
        header::render_header(f, app, zones.header);
        chat::render_chat(f, app, zones.transcript);
        activity::render_activity(f, app, zones.activity);
        if let Some(drawer) = zones.drawer {
            drawer::render_drawer(f, app, drawer);
        }
    } else {
        header::render_title(f, app, zones.header);
        // A margin on the sides, and a blank row under the title when there
        // is room for one.
        let above = u16::from(area.height >= 20 && app.mode != AppMode::Help);
        let screen = Rect {
            x: zones.transcript.x + 1,
            y: zones.transcript.y + above,
            width: zones.transcript.width - 2,
            height: zones.transcript.height - above,
        };
        render_screen(f, app, screen);
    }

    if asking {
        approvals::render_card(f, app, zones.dock);
    } else if app.confirm.is_some() {
        confirm::render_confirm(f, app, zones.dock);
    } else if chat {
        if let Some(place) = attachments::render_above_input(f, app, zones.dock) {
            input::render_input(f, app, place);
        }
    }
}

fn render_screen(f: &mut Frame, app: &App, area: Rect) {
    match app.mode {
        AppMode::Chat => {}
        AppMode::Plan => plan::render_plan(f, app, area),
        AppMode::Proposal => super::architect::render_proposal(f, app, area),
        AppMode::GitReview => super::git::render_git(f, app, area),
        AppMode::Verify => super::verify::render(f, app, area),
        AppMode::Attachments => attachments::render_view(f, app, area),
        AppMode::Sessions => sessions::render_sessions(f, app, area),
        AppMode::Help => help::render_help(f, app, area),
        AppMode::Settings => settings::render_settings(f, app, area),
        AppMode::FilePicker => file_picker::render_file_picker(f, app, area),
        AppMode::ModelDownload => ollama::render_model_download(f, app, area),
        AppMode::ModelInfo => model_info::render_model_info(f, app, area),
        AppMode::ProviderSwitch => ollama::render_provider_switch(f, app, area),
        AppMode::LlamaCppModelPicker => llama_cpp::render_llama_cpp_models(f, app, area),
        AppMode::ProjectInit => super::project::render_init(f, app, area),
        AppMode::ProjectText => super::project::render_text(f, app, area),
        AppMode::Skills => skills::render_skills(f, app, area),
        AppMode::Mcp => mcp::render_mcp(f, app, area),
        AppMode::Memory => memory::render_memory(f, app, area),
    }
}

/// Rows the draft takes in an input box as wide as the terminal. The widget
/// wraps the text itself and only says so once drawn: a copy is.
fn visual_rows(app: &App, width: u16) -> u16 {
    let mut draft = app.textarea.clone();
    let inside = Rect::new(0, 0, width.saturating_sub(2), 1);
    (&draft).render(inside, &mut Buffer::empty(inside));
    draft.move_cursor(CursorMove::Bottom);
    draft.move_cursor(CursorMove::End);
    u16::try_from(draft.screen_cursor().row + 1).unwrap_or(u16::MAX)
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

    pub(crate) async fn test_app() -> App {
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
            chat_mode: None,
            attachments: Vec::new(),
        }
    }
}
