//! The Ollama dialogs: switch to a model, download or delete one.

use super::list::{render_list, List};
use crate::tui::app::App;
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
    Frame,
};

/// Render the Provider Switch dialog (Ctrl+W): pick a locally-installed
/// Ollama model and switch the active provider to it without restarting.
pub(super) fn render_provider_switch(f: &mut Frame, app: &App, area: Rect) {
    let mut lines: Vec<Line> = Vec::new();
    let mut items: Vec<Vec<Line>> = Vec::new();

    lines.push(Line::from(Span::styled(
        "Switch to a locally-installed Ollama model (↑/↓ navigate, Enter to switch, r to refresh, Esc to cancel)",
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(""));

    if app.provider_switch_loading {
        lines.push(Line::from(Span::styled(
            "Loading installed Ollama models…",
            Style::default().fg(Color::DarkGray),
        )));
    } else if let Some(error) = &app.provider_switch_error {
        lines.push(Line::from(Span::styled(
            error.clone(),
            Style::default().fg(Color::Red),
        )));
    } else if app.provider_switch_models.is_empty() {
        lines.push(Line::from(Span::styled(
            "No Ollama models installed. Use Ctrl+D to download one first.",
            Style::default().fg(Color::DarkGray),
        )));
    } else {
        for (idx, model) in app.provider_switch_models.iter().enumerate() {
            let is_selected = idx == app.provider_switch_selected;
            let prefix = if is_selected { "> " } else { "  " };
            let style = if is_selected {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            items.push(vec![Line::from(Span::styled(
                format!("{prefix}{model}"),
                style,
            ))]);
        }
    }

    render_list(
        f,
        area,
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan))
            .title(Span::styled(
                " Switch Provider ",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )),
        List {
            head: lines,
            items,
            selected: app.provider_switch_selected,
            foot: Vec::new(),
        },
    );
}

/// Render the Model Download dialog (Ctrl+D): either the model
/// name input + suggestions list, or a live progress bar while a pull is
/// in flight.
pub(super) fn render_model_download(f: &mut Frame, app: &App, area: Rect) {
    if let Some(model) = &app.model_download_confirm_delete {
        render_model_download_confirm_delete(f, model, area);
        return;
    }
    if let Some(model) = &app.model_download_deleting {
        render_model_download_deleting(f, model, area);
        return;
    }
    if app.model_download_running {
        render_model_download_progress(f, app, area);
        return;
    }

    let mut lines: Vec<Line> = Vec::new();
    let mut items: Vec<Vec<Line>> = Vec::new();

    lines.push(Line::from(vec![Span::styled(
        "🦙 Download an Ollama model",
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    )]));
    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled("  > ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            if app.model_download_input.is_empty() {
                "type a model name, e.g. qwen2.5-coder:7b"
            } else {
                app.model_download_input.as_str()
            },
            if app.model_download_input.is_empty() {
                Style::default().fg(Color::DarkGray)
            } else {
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD)
            },
        ),
    ]));
    if let Some(error) = &app.model_download_error {
        lines.push(Line::from(Span::styled(
            format!("  {error}"),
            Style::default().fg(Color::Red),
        )));
    }
    lines.push(Line::from(""));

    if app.model_download_suggestions.is_empty() {
        lines.push(Line::from(Span::styled(
            "  No matches - press Enter to pull this name anyway.",
            Style::default().fg(Color::DarkGray),
        )));
    } else {
        for (idx, name) in app.model_download_suggestions.iter().enumerate() {
            let is_selected = app.model_download_picked && idx == app.model_download_selected;
            let is_installed = app.model_download_installed.iter().any(|m| m == name);
            let style = if is_selected {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            let prefix = if is_selected { "▶ " } else { "  " };
            let status = if is_installed { " (installed)" } else { "" };
            items.push(vec![Line::from(vec![
                Span::styled(prefix, style),
                Span::styled(format!("{}{}", name, status), style),
            ])]);
        }
    }

    let mut foot = vec![Line::from("")];
    foot.push(Line::from(vec![
        Span::styled(
            "[↑↓]",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Navigate  ", Style::default().fg(Color::White)),
        Span::styled(
            "[Tab]",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Use suggestion  ", Style::default().fg(Color::White)),
        Span::styled(
            "[Enter]",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Pull  ", Style::default().fg(Color::White)),
        Span::styled(
            "[Del]",
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Delete installed  ", Style::default().fg(Color::White)),
        Span::styled(
            "[Ctrl+R]",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Refresh  ", Style::default().fg(Color::White)),
        Span::styled(
            "[Esc]",
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Cancel", Style::default().fg(Color::White)),
    ]));
    foot.push(Line::from(Span::styled(
        "Note: Ollama has no online search API - type any repo:tag you know, or pick a suggestion.",
        Style::default().fg(Color::DarkGray),
    )));

    render_list(
        f,
        area,
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan))
            .title(Span::styled(
                " Download Model ",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )),
        List {
            head: lines,
            items,
            selected: app.model_download_selected,
            foot,
        },
    );
}

/// How to stop the download on screen, or the question Esc asks.
pub(super) fn stop_download_line(app: &App) -> Line<'static> {
    if app.confirm_stop_download {
        Line::from(Span::styled(
            "  Stop the download?  [Y] Stop  [N/Esc] Continue",
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        ))
    } else {
        Line::from(Span::styled(
            "  (Esc stops the download)",
            Style::default().fg(Color::DarkGray),
        ))
    }
}

/// Render the live progress view of an in-flight model pull.
fn render_model_download_progress(f: &mut Frame, app: &App, area: Rect) {
    let mut lines: Vec<Line> = Vec::new();

    lines.push(Line::from(vec![Span::styled(
        format!("🦙 Downloading '{}'", app.model_download_target),
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    )]));
    lines.push(Line::from(""));

    let status = app.model_download_status.as_deref().unwrap_or("working…");
    lines.push(Line::from(vec![Span::styled(
        format!("  {}", status),
        Style::default().fg(Color::White),
    )]));

    if let Some(fraction) = app.model_download_fraction {
        const BAR_WIDTH: usize = 30;
        let filled = ((fraction * BAR_WIDTH as f64).round() as usize).min(BAR_WIDTH);
        let bar = format!(
            "[{}{}] {:>3.0}%",
            "█".repeat(filled),
            "░".repeat(BAR_WIDTH - filled),
            fraction * 100.0
        );
        lines.push(Line::from(vec![Span::styled(
            format!("  {}", bar),
            Style::default().fg(Color::Green),
        )]));
    }

    lines.push(Line::from(""));
    lines.push(stop_download_line(app));

    let widget = Paragraph::new(lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow))
                .title(Span::styled(
                    " Downloading… ",
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                )),
        )
        .wrap(Wrap { trim: false });

    f.render_widget(widget, area);
}

/// Render the confirmation step before deleting a locally-installed model
/// (Del in the suggestion list).
fn render_model_download_confirm_delete(f: &mut Frame, model: &str, area: Rect) {
    let lines = vec![
        Line::from(vec![Span::styled(
            format!("🗑️ Delete '{}'?", model),
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        )]),
        Line::from(""),
        Line::from(Span::styled(
            "  This removes the model from disk. You can re-pull it later.",
            Style::default().fg(Color::DarkGray),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                "[Y/Enter]",
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            ),
            Span::styled(" Confirm delete  ", Style::default().fg(Color::White)),
            Span::styled(
                "[N/Esc]",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" Cancel", Style::default().fg(Color::White)),
        ]),
    ];

    let widget = Paragraph::new(lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Red))
                .title(Span::styled(
                    " Confirm Delete ",
                    Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
                )),
        )
        .wrap(Wrap { trim: false });

    f.render_widget(widget, area);
}

/// Render the brief in-flight state while a delete request is running.
fn render_model_download_deleting(f: &mut Frame, model: &str, area: Rect) {
    let lines = vec![Line::from(vec![Span::styled(
        format!("🗑️ Deleting '{}'…", model),
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    )])];

    let widget = Paragraph::new(lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow))
                .title(Span::styled(
                    " Deleting… ",
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                )),
        )
        .wrap(Wrap { trim: false });

    f.render_widget(widget, area);
}

#[cfg(test)]
mod tests {
    use crate::tui::events::AppMode;
    use crate::tui::render::tests::{render_to_string, test_app};

    #[tokio::test]
    async fn model_download_dialog_shows_prompt_and_suggestions() {
        let mut app = test_app().await;
        app.mode = AppMode::ModelDownload;
        app.model_download_suggestions = vec!["qwen2.5-coder:7b".to_string()];

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("Download an Ollama model"));
        assert!(screen.contains("qwen2.5-coder:7b"));
    }

    #[tokio::test]
    async fn model_download_progress_shows_status_and_bar() {
        let mut app = test_app().await;
        app.mode = AppMode::ModelDownload;
        app.model_download_target = "qwen2.5-coder:7b".to_string();
        app.model_download_running = true;
        app.model_download_status = Some("pulling abc123".to_string());
        app.model_download_fraction = Some(0.5);

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("Downloading 'qwen2.5-coder:7b'"));
        assert!(screen.contains("pulling abc123"));
        assert!(screen.contains("50%"));
    }

    #[tokio::test]
    async fn model_download_confirm_delete_shows_prompt() {
        let mut app = test_app().await;
        app.mode = AppMode::ModelDownload;
        app.model_download_confirm_delete = Some("qwen2.5-coder:7b".to_string());

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("Delete 'qwen2.5-coder:7b'?"));
        assert!(screen.contains("Confirm delete"));
    }

    #[tokio::test]
    async fn model_download_deleting_shows_status() {
        let mut app = test_app().await;
        app.mode = AppMode::ModelDownload;
        app.model_download_deleting = Some("qwen2.5-coder:7b".to_string());

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("Deleting 'qwen2.5-coder:7b'"));
    }
}
