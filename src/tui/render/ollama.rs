//! The Ollama dialogs: switch to a model, download or delete one.

use super::list::{render_list, List};
use crate::tui::app::App;
use ratatui::{
    layout::Rect,
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
    Frame,
};

/// Pick an installed Ollama model to use from now on.
pub(super) fn render_provider_switch(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let mut list = List {
        selected: app.provider_switch_selected,
        ..Default::default()
    };
    if app.provider_switch_loading {
        list.head = vec![Line::styled("Loading the installed models…", t.muted())];
    } else if let Some(error) = &app.provider_switch_error {
        list.head = vec![Line::styled(error.clone(), t.fg(t.danger))];
    } else if app.provider_switch_models.is_empty() {
        list.head = vec![Line::styled(
            "No Ollama models yet. Ctrl+D in the chat downloads one.",
            t.muted(),
        )];
    } else {
        let current = (app.provider_name() == "ollama").then(|| app.provider_model());
        let items = app.provider_switch_models.iter().map(|model| {
            let mark = if Some(model.as_str()) == current {
                "● "
            } else {
                "  "
            };
            let line = vec![
                Span::styled(mark, t.fg(t.success)),
                Span::styled(model.as_str(), t.text()),
            ];
            Line::from(line).into()
        });
        list.items = items.collect();
    }
    render_list(f, app, area, list);
}

/// What is typed into a dialog, or what to type.
pub(super) fn field<'a>(app: &App, typed: &'a str, example: &'a str) -> Line<'a> {
    let t = &app.theme;
    let mut line = vec![Span::styled("> ", t.bold(t.accent))];
    if typed.is_empty() {
        line.push(Span::styled(example, t.muted()));
    } else {
        line.push(Span::styled(typed, t.bold(t.text)));
        line.push(Span::styled("█", t.fg(t.accent)));
    }
    Line::from(line)
}

/// Download a model by name or from the suggestions, or follow a download.
pub(super) fn render_model_download(f: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    if let Some(model) = &app.model_download_deleting {
        return render_work(f, app, area, &format!("Deleting '{model}'…"), None, None);
    }
    if app.model_download_running {
        let title = format!("Downloading '{}'", app.model_download_target);
        let status = app.model_download_status.as_deref().unwrap_or("working…");
        let fraction = app.model_download_fraction;
        return render_work(f, app, area, &title, Some(status), fraction);
    }

    let mut head = vec![field(
        app,
        &app.model_download_input,
        "type a model name, e.g. qwen2.5-coder:7b",
    )];
    if let Some(error) = &app.model_download_error {
        head.push(Line::styled(error.clone(), t.fg(t.danger)));
    }
    head.push(Line::default());
    if app.model_download_suggestions.is_empty() {
        head.push(Line::styled(
            "No known model of that name. Enter pulls it anyway.",
            t.muted(),
        ));
    }
    let items = app.model_download_suggestions.iter().map(|name| {
        let mut line = vec![Span::styled(name.as_str(), t.text())];
        if app.model_download_installed.contains(name) {
            line.push(Span::styled("  installed", t.muted()));
        }
        Line::from(line).into()
    });
    let selected = if app.model_download_picked {
        app.model_download_selected
    } else {
        usize::MAX
    };
    let list = List {
        head,
        items: items.collect(),
        selected,
        foot: vec![
            Line::default(),
            Line::styled(
                "Ollama has no online search: type any repo:tag, or pick a suggestion.",
                t.muted(),
            ),
        ],
        ..Default::default()
    };
    render_list(f, app, area, list);
}

/// Something that takes time: what, how far, and how to stop a download.
pub(super) fn render_work(
    f: &mut Frame,
    app: &App,
    area: Rect,
    title: &str,
    status: Option<&str>,
    fraction: Option<f64>,
) {
    let t = &app.theme;
    let mut lines = vec![Line::styled(title.to_string(), t.bold(t.accent))];
    if let Some(status) = status {
        lines.push(Line::styled(status.to_string(), t.text()));
    }
    if let Some(fraction) = fraction {
        const BAR_WIDTH: usize = 30;
        let filled = ((fraction * BAR_WIDTH as f64).round() as usize).min(BAR_WIDTH);
        lines.push(Line::from(vec![
            Span::styled("█".repeat(filled), t.fg(t.success)),
            Span::styled("░".repeat(BAR_WIDTH - filled), t.muted()),
            Span::styled(format!(" {:.0}%", fraction * 100.0), t.text()),
        ]));
    }
    if app.model_download_running || app.llama_cpp_download_running {
        lines.push(Line::default());
        lines.push(if app.confirm_stop_download {
            Line::styled("Stop the download?  y stop  n continue", t.bold(t.danger))
        } else {
            Line::styled("Esc stops the download", t.muted())
        });
    }
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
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
        assert!(screen.contains("Download a model"));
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
    async fn model_download_deleting_shows_status() {
        let mut app = test_app().await;
        app.mode = AppMode::ModelDownload;
        app.model_download_deleting = Some("qwen2.5-coder:7b".to_string());

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("Deleting 'qwen2.5-coder:7b'"));
    }
}
