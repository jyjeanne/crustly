//! The settings screen: nothing to change here yet.

use crate::tui::app::App;
use ratatui::{layout::Rect, text::Line, widgets::Paragraph, Frame};

pub(super) fn render_settings(f: &mut Frame, app: &App, area: Rect) {
    let says = "Settings are in config.toml for now; `crustly init` writes one.";
    f.render_widget(Paragraph::new(Line::styled(says, app.theme.muted())), area);
}
