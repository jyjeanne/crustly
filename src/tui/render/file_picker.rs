//! The file picker.

use super::list::{render_list, List};
use crate::tui::app::App;
use crate::tui::attachments::is_image_path;
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    Frame,
};

pub(super) fn render_file_picker(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let items = app.file_picker_files.iter().map(|entry| {
        let name = if entry.path.ends_with("..") {
            "..".to_string()
        } else {
            let name = entry.path.file_name().unwrap_or(entry.path.as_os_str());
            name.to_string_lossy().into_owned()
        };
        let line = if entry.is_dir {
            Line::from(vec![
                Span::styled(name, t.fg(t.accent)),
                Span::styled("/", t.muted()),
            ])
        } else if is_image_path(&entry.path) {
            Line::from(vec![
                Span::styled(name, t.text()),
                Span::styled("  image", t.muted()),
            ])
        } else {
            Line::styled(name, t.text())
        };
        line.into()
    });
    let list = List {
        head: vec![
            Line::styled(app.directory_shown(&app.file_picker_current_dir), t.muted()),
            Line::default(),
        ],
        items: items.collect(),
        selected: app.file_picker_selected,
        ..Default::default()
    };
    render_list(f, app, area, list);
}
