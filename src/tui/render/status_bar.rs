//! The status bar.

use super::chat::format_elapsed;
use crate::config::PlanExecMode;
use crate::tui::app::App;
use crate::tui::events::AppMode;
use ratatui::{
    layout::Rect,
    style::{Color, Style},
    widgets::Paragraph,
    Frame,
};

/// Render the status bar
pub(super) fn render_status_bar(f: &mut Frame, app: &App, area: Rect) {
    let mode_text = match app.mode {
        AppMode::Chat => "CHAT",
        AppMode::Plan => "PLAN",
        AppMode::Proposal => "PROPOSAL",
        AppMode::Sessions => "SESSIONS",
        AppMode::Help => "HELP",
        AppMode::Settings => "SETTINGS",
        AppMode::FilePicker => "FILE PICKER",
        AppMode::ModelDownload => "MODEL DOWNLOAD",
        AppMode::ModelInfo => "MODEL INFO",
        AppMode::ProviderSwitch => "SWITCH PROVIDER",
        AppMode::LlamaCppModelPicker => "LOCAL MODELS",
        AppMode::ProjectInit => "/INIT",
        AppMode::ProjectText => "PROJECT",
        AppMode::Skills => "/SKILLS",
        AppMode::Mcp => "/MCP",
        AppMode::Memory => "MEMORIES",
    };

    let auto_mode = app.auto_mode();
    let auto_mode_label = match auto_mode {
        PlanExecMode::Interactive => "⚙ Interactive",
        PlanExecMode::AutoPlan => "⚡ AutoPlan",
        PlanExecMode::FullAuto => "⚡⚡ FullAuto",
    };

    let notice = app.notice();
    let status = if let Some(ref error) = app.error_message {
        format!(" [{}] {} │ ERROR: {}", mode_text, auto_mode_label, error)
    } else if let Some(notice) = notice {
        format!(" [{}] {} │ ✓ {}", mode_text, auto_mode_label, notice)
    } else if !app.approvals.is_empty() {
        format!(" [{mode_text}] {auto_mode_label} │ Permission needed │ Esc: Deny")
    } else if app.is_processing {
        let elapsed = app
            .processing_elapsed()
            .map(|d| format!(" {}", format_elapsed(d)))
            .unwrap_or_default();
        format!(
            " [{}] {} │ Processing...{} (Esc to cancel)",
            mode_text, auto_mode_label, elapsed
        )
    } else {
        format!(
            " [{}] {} │ Shift+Tab: Auto Mode │ Ctrl+H: Help │ Ctrl+Y: Copy │ Ctrl+D: Download Model │ Ctrl+G: Local Models │ Ctrl+O: Model Info │ Ctrl+W: Switch Model │ Ctrl+K: Clear │ Ctrl+L: Sessions │ Ctrl+N: New │ Ctrl+C twice: Quit",
            mode_text, auto_mode_label
        )
    };

    let status_color = if app.error_message.is_some() {
        Color::Red
    } else if notice.is_some() {
        Color::Cyan
    } else if app.is_processing || !app.approvals.is_empty() {
        Color::Yellow
    } else {
        match auto_mode {
            PlanExecMode::Interactive => Color::Green,
            PlanExecMode::AutoPlan => Color::Yellow,
            PlanExecMode::FullAuto => Color::Red,
        }
    };

    let status_bar =
        Paragraph::new(status).style(Style::default().fg(Color::Black).bg(status_color));

    f.render_widget(status_bar, area);
}

#[cfg(test)]
mod tests {
    use crate::tui::events::AppMode;
    use crate::tui::render::tests::{render_to_string, test_app};

    #[tokio::test]
    async fn status_bar_shows_interactive_by_default() {
        let mut app = test_app().await;
        app.mode = AppMode::Chat;

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("Interactive"));
    }

    #[tokio::test]
    async fn status_bar_shows_full_auto_when_active() {
        use crate::config::PlanExecMode;

        let mut app = test_app().await;
        app.mode = AppMode::Chat;
        app.set_auto_mode_state(std::sync::Arc::new(std::sync::Mutex::new(
            PlanExecMode::FullAuto,
        )));

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("FullAuto"));
        // The persistent indicator must survive an error state too - Auto
        // Mode being active should never become invisible.
        app.error_message = Some("boom".to_string());
        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("FullAuto"));
    }
}
