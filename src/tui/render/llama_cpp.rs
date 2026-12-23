//! The dialog of local `.gguf` models.

use super::list::{render_list, List};
use super::ollama::stop_download_line;
use crate::tui::app::App;
use ratatui::{
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
    Frame,
};

/// Formats a parameter count for compact display (`7_600_000_000 ->
/// "7.6B"`, `500_000_000 -> "500M"`, `1_500 -> "2K"`) - one significant
/// decimal place above the million mark, none below it, since a Ctrl+G row
/// doesn't have room for (and a user doesn't need) an exact count.
fn format_param_count(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.1}B", n as f64 / 1_000_000_000.0)
    } else if n >= 1_000_000 {
        format!("{:.0}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.0}K", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

/// Fit label + color against `budget_bytes`, with the context length the
/// estimate assumed appended when known (`"Fits (ctx 8192)"`) - matches
/// `crustly llama-cpp list --best-fit`'s wording (`src/cli/mod.rs`) so the
/// CLI and this dialog never disagree about the same model/hardware pair.
/// `#[cfg(feature = "gguf-management")]`-gated to match
/// `llama_cpp_models::hardware_fit`'s own gate exactly (that module's
/// declaration in `provider/mod.rs` - not just the code inside it - is
/// behind the same feature), calling through to it for the actual
/// three-threshold comparison rather than duplicating it, now that both
/// sides carry the identical gate and can never disagree about which build
/// they're compiled into. Under the `not(...)` build below, the caller's
/// `estimated_memory_bytes` is always `None` anyway (nothing populates
/// `LlamaCppModelSummary`'s estimate fields without this feature), so
/// always returning `None` here matches the real behavior, not just a
/// stub. `None` when either side is unknown - matches `HardwareFit::Unknown`'s
/// "no tag at all" treatment (see `llama_cpp_model_lines`'s caller).
#[cfg(feature = "gguf-management")]
fn llama_cpp_fit_tag(
    estimated_memory_bytes: Option<u64>,
    estimated_memory_context_length: Option<u64>,
    budget_bytes: Option<u64>,
) -> Option<(String, Color)> {
    use crate::llm::provider::llama_cpp_models::HardwareFit;
    let (label, color) = match crate::llm::provider::llama_cpp_models::hardware_fit(
        estimated_memory_bytes,
        budget_bytes,
    ) {
        HardwareFit::Fits => ("Fits", Color::Green),
        HardwareFit::Tight => ("Tight", Color::Yellow),
        HardwareFit::WontFit => ("Won't fit", Color::Red),
        HardwareFit::Unknown => return None,
    };
    let label = match estimated_memory_context_length {
        Some(ctx) => format!("{label} (ctx {ctx})"),
        None => label.to_string(),
    };
    Some((label, color))
}

#[cfg(not(feature = "gguf-management"))]
fn llama_cpp_fit_tag(
    _estimated_memory_bytes: Option<u64>,
    _estimated_memory_context_length: Option<u64>,
    _budget_bytes: Option<u64>,
) -> Option<(String, Color)> {
    None
}

/// Renders one Ctrl+G dialog entry: always a compact main line (using
/// `display_name` when set - previously this dialog always showed the raw
/// filename, which for an Ollama-sourced entry is a meaningless
/// `sha256-<hex>` blob name; a split-GGUF group or mmproj-paired entry
/// already carries a synthesized `display_name` too, from
/// `list_all_local_models`'s M3/M4/M5 merging - this was the one place
/// that data wasn't being shown). When `is_selected`, an additional
/// indented detail line - the "expandable detail line" the source plan
/// describes, expressed as "expands on selection" rather than a new
/// keybinding, reusing the dialog's existing up/down selection state.
///
/// `budget_bytes` (Phase M12) - this machine's detected VRAM+RAM budget, or
/// `None` when hardware detection hasn't completed/found anything yet -
/// appends a color-coded Fits/Tight/Won't fit tag to the main line, next to
/// the quantization label (glanceable per-row, not buried in the
/// selected-only detail line below).
fn llama_cpp_model_lines(
    model: &crate::tui::llama_cpp_download::LlamaCppModelSummary,
    is_selected: bool,
    budget_bytes: Option<u64>,
) -> Vec<Line<'static>> {
    let style = if is_selected {
        Style::default()
            .fg(Color::Black)
            .bg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::White)
    };
    let prefix = if is_selected { "▶ " } else { "  " };

    let mut name = model.display_name.clone().unwrap_or_else(|| {
        model
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    // A paired base model's projector is folded into this entry (its own
    // row was removed by `pair_mmproj_files`); an unpaired projector keeps
    // its own row, labeled so it's not just a mysteriously-named model -
    // same convention as the CLI's `list` printer (`src/cli/mod.rs`).
    if model.mmproj_path.is_some() {
        name.push_str(" (+ mmproj)");
    } else if model.is_mmproj {
        name.push_str(" [mmproj]");
    }

    let size_gb = model.size_bytes as f64 / 1_073_741_824.0;
    let quant = model.quantization_hint.as_deref().unwrap_or("unknown");

    let mut main_line_spans = vec![
        Span::styled(prefix, style),
        Span::styled(format!("{name}  ({size_gb:.2} GB, {quant})"), style),
    ];
    if let Some((label, color)) = llama_cpp_fit_tag(
        model.estimated_memory_bytes,
        model.estimated_memory_context_length,
        budget_bytes,
    ) {
        // When selected, keep the row's own highlight styling for the tag
        // too (bold, same fg/bg) rather than the distinct color - a
        // differently-colored span would punch an inconsistent-looking
        // hole in the selection highlight bar.
        let tag_style = if is_selected {
            style
        } else {
            Style::default().fg(color)
        };
        main_line_spans.push(Span::styled(format!("  [{label}]"), tag_style));
    }
    let mut lines = vec![Line::from(main_line_spans)];

    if is_selected {
        let mut parts = Vec::new();
        if let Some(arch) = &model.architecture {
            parts.push(arch.clone());
        }
        if let Some(params) = model.parameter_count {
            parts.push(format!("{} params", format_param_count(params)));
        }
        if let Some(ctx) = model.context_length {
            parts.push(format!("ctx {ctx}"));
        }
        if let Some(mem) = model.estimated_memory_bytes {
            let gb = mem as f64 / 1_073_741_824.0;
            parts.push(if model.estimated_memory_includes_kv_cache {
                format!("~{gb:.1} GB")
            } else {
                format!("~{gb:.1} GB weights")
            });
        }
        parts.push(
            if model.has_chat_template {
                "chat template"
            } else {
                "no chat template"
            }
            .to_string(),
        );

        if !parts.is_empty() {
            lines.push(Line::from(Span::styled(
                format!("      {}", parts.join(" · ")),
                Style::default().fg(Color::DarkGray),
            )));
        }
    }

    lines
}

/// The Ctrl+G dialog's one-line host-info row (Phase M11): "detecting
/// hardware…" while the background task from `App::open_llama_cpp_models`
/// is in flight, then a GPU/RAM summary once it completes, or nothing (an
/// empty line, keeping row positions stable) if detection somehow never
/// got kicked off - not expected via the normal `open_llama_cpp_models`
/// path, but a defensive fallback rather than a panic.
fn llama_cpp_hardware_line(app: &App) -> Line<'static> {
    let style = Style::default().fg(Color::DarkGray);
    if app.llama_cpp_hardware_loading {
        return Line::from(Span::styled("  detecting hardware…", style));
    }
    let Some(hardware) = &app.llama_cpp_hardware else {
        return Line::from("");
    };
    let gpu_part = match (&hardware.gpu_name, hardware.vram_available_bytes) {
        (Some(name), Some(vram)) => {
            format!(
                "🖥 {name} (~{:.1} GB VRAM free)",
                vram as f64 / 1_073_741_824.0
            )
        }
        (Some(name), None) => format!("🖥 {name} (VRAM unknown)"),
        (None, _) => "🖥 CPU-only".to_string(),
    };
    let ram_part = match hardware.system_ram_total_bytes {
        Some(bytes) => format!("RAM ~{:.1} GB", bytes as f64 / 1_073_741_824.0),
        None => "RAM unknown".to_string(),
    };
    Line::from(Span::styled(format!("  {gpu_part} · {ram_part}"), style))
}

/// Render the llama.cpp Local Models dialog (Ctrl+G): pick a locally-present
/// `.gguf` file to switch to, or type a URL/`hf:org/repo/file.gguf`
/// shorthand to download a new one.
pub(super) fn render_llama_cpp_models(f: &mut Frame, app: &App, area: Rect) {
    if let Some(path) = &app.llama_cpp_confirm_delete {
        render_llama_cpp_confirm_delete(f, path, area);
        return;
    }
    if let Some(path) = &app.llama_cpp_deleting {
        render_llama_cpp_deleting(f, path, area);
        return;
    }
    if let Some(path) = &app.llama_cpp_switching {
        render_llama_cpp_switching(f, path, area);
        return;
    }
    if app.llama_cpp_download_running {
        render_llama_cpp_download_progress(f, app, area);
        return;
    }

    let mut lines: Vec<Line> = Vec::new();
    let mut items: Vec<Vec<Line>> = Vec::new();

    lines.push(Line::from(vec![Span::styled(
        "⚙️ Local llama.cpp models",
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    )]));
    lines.push(llama_cpp_hardware_line(app));
    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled("  > ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            if app.llama_cpp_download_input.is_empty() {
                "type a URL or hf:org/repo/file.gguf to download a new model"
            } else {
                app.llama_cpp_download_input.as_str()
            },
            if app.llama_cpp_download_input.is_empty() {
                Style::default().fg(Color::DarkGray)
            } else {
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD)
            },
        ),
    ]));
    lines.push(Line::from(""));

    if app.llama_cpp_loading {
        lines.push(Line::from(Span::styled(
            "Scanning for local models…",
            Style::default().fg(Color::DarkGray),
        )));
    } else if app.llama_cpp_models.is_empty() {
        lines.push(Line::from(Span::styled(
            "  No local .gguf models found. Type a URL/hf: shorthand above and press Enter.",
            Style::default().fg(Color::DarkGray),
        )));
    } else {
        let budget_bytes = app
            .llama_cpp_hardware
            .as_ref()
            .and_then(crate::tui::llama_cpp_download::HardwareSummary::budget_bytes);
        for (idx, model) in app.llama_cpp_models.iter().enumerate() {
            items.push(llama_cpp_model_lines(
                model,
                idx == app.llama_cpp_selected,
                budget_bytes,
            ));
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
            "[Enter]",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            " Switch (or Download if typing)  ",
            Style::default().fg(Color::White),
        ),
        Span::styled(
            "[Del]",
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Delete  ", Style::default().fg(Color::White)),
        Span::styled(
            "[Esc]",
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Cancel", Style::default().fg(Color::White)),
    ]));
    foot.push(Line::from(Span::styled(
        "Note: switching loads the whole model file - this can take a while, unlike Ollama's instant swap.",
        Style::default().fg(Color::DarkGray),
    )));

    render_list(
        f,
        area,
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan))
            .title(Span::styled(
                " Local Models ",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )),
        List {
            head: lines,
            items,
            selected: app.llama_cpp_selected,
            foot,
        },
    );
}

/// Render the live progress view of an in-flight `.gguf` download.
fn render_llama_cpp_download_progress(f: &mut Frame, app: &App, area: Rect) {
    let mut lines: Vec<Line> = Vec::new();

    lines.push(Line::from(vec![Span::styled(
        format!("⚙️ Downloading '{}'", app.llama_cpp_download_input),
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    )]));
    lines.push(Line::from(""));

    let status = app
        .llama_cpp_download_status
        .as_deref()
        .unwrap_or("working…");
    lines.push(Line::from(vec![Span::styled(
        format!("  {}", status),
        Style::default().fg(Color::White),
    )]));

    if let Some(fraction) = app.llama_cpp_download_fraction {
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

/// Render the confirmation step before deleting a local model (Del in the
/// list).
fn render_llama_cpp_confirm_delete(f: &mut Frame, path: &std::path::Path, area: Rect) {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let lines = vec![
        Line::from(vec![Span::styled(
            format!("🗑️ Delete '{}'?", name),
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        )]),
        Line::from(""),
        Line::from(Span::styled(
            "  This removes the file from disk. You can re-download it later.",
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
fn render_llama_cpp_deleting(f: &mut Frame, path: &std::path::Path, area: Rect) {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let lines = vec![Line::from(vec![Span::styled(
        format!("🗑️ Deleting '{}'…", name),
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

/// Render the blocking "Loading model…" state while a picked model is being
/// loaded as the active provider (`llama-cpp-2-integration-plan.md` §4.5) -
/// deliberately not instant, unlike Ollama's Ctrl+W swap.
fn render_llama_cpp_switching(f: &mut Frame, path: &std::path::Path, area: Rect) {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    let lines = vec![
        Line::from(vec![Span::styled(
            format!("⏳ Loading '{}'…", name),
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )]),
        Line::from(""),
        Line::from(Span::styled(
            "  This reads the whole model file into memory - it can take a while for large files.",
            Style::default().fg(Color::DarkGray),
        )),
    ];

    let widget = Paragraph::new(lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow))
                .title(Span::styled(
                    " Loading Model… ",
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
    use super::*;
    use crate::tui::events::AppMode;
    use crate::tui::render::tests::{render_to_string, test_app};

    #[tokio::test]
    async fn llama_cpp_models_dialog_shows_prompt_and_local_models() {
        let mut app = test_app().await;
        app.mode = AppMode::LlamaCppModelPicker;
        app.llama_cpp_models = vec![crate::tui::llama_cpp_download::LlamaCppModelSummary {
            path: std::path::PathBuf::from("/models/qwen2.5-coder-7b-Q4_K_M.gguf"),
            size_bytes: 4_294_967_296,
            quantization_hint: Some("Q4_K_M".to_string()),
            architecture: None,
            parameter_count: None,
            context_length: None,
            has_chat_template: false,
            display_name: None,
            estimated_memory_bytes: None,
            estimated_memory_includes_kv_cache: false,
            estimated_memory_context_length: None,
            is_mmproj: false,
            mmproj_path: None,
        }];

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("Local llama.cpp models"));
        assert!(screen.contains("qwen2.5-coder-7b-Q4_K_M.gguf"));
        assert!(screen.contains("Q4_K_M"));
    }

    fn llama_cpp_model_fixture(name: &str) -> crate::tui::llama_cpp_download::LlamaCppModelSummary {
        crate::tui::llama_cpp_download::LlamaCppModelSummary {
            path: std::path::PathBuf::from(name),
            size_bytes: 4_294_967_296,
            quantization_hint: Some("Q4_K_M".to_string()),
            architecture: Some("qwen2".to_string()),
            parameter_count: Some(7_000_000_000),
            context_length: Some(32768),
            has_chat_template: true,
            display_name: None,
            estimated_memory_bytes: Some(5_200_000_000),
            estimated_memory_includes_kv_cache: true,
            estimated_memory_context_length: None,
            is_mmproj: false,
            mmproj_path: None,
        }
    }

    #[test]
    fn format_param_count_formats_at_the_expected_scale() {
        assert_eq!(format_param_count(7_600_000_000), "7.6B");
        assert_eq!(format_param_count(500_000_000), "500M");
        assert_eq!(format_param_count(1_500), "2K");
        assert_eq!(format_param_count(42), "42");
    }

    #[test]
    fn llama_cpp_model_lines_prefers_display_name_over_the_raw_filename() {
        let mut model = llama_cpp_model_fixture("/models/sha256-abc123.gguf");
        model.display_name = Some("qwen2.5-coder:7b".to_string());

        let lines = llama_cpp_model_lines(&model, false, None);
        let text: String = lines[0].spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(text.contains("qwen2.5-coder:7b"));
        assert!(!text.contains("sha256-abc123"));
    }

    #[test]
    fn llama_cpp_model_lines_labels_a_paired_and_an_unpaired_mmproj_entry_differently() {
        let mut paired = llama_cpp_model_fixture("/models/a.gguf");
        paired.mmproj_path = Some(std::path::PathBuf::from("/models/mmproj-a.gguf"));
        let paired_text: String = llama_cpp_model_lines(&paired, false, None)[0]
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect();
        assert!(paired_text.contains("(+ mmproj)"));

        let mut unpaired = llama_cpp_model_fixture("/models/mmproj-b.gguf");
        unpaired.is_mmproj = true;
        let unpaired_text: String = llama_cpp_model_lines(&unpaired, false, None)[0]
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect();
        assert!(unpaired_text.contains("[mmproj]"));
    }

    #[test]
    fn llama_cpp_model_lines_shows_a_detail_line_only_when_selected() {
        let model = llama_cpp_model_fixture("/models/a.gguf");

        let unselected = llama_cpp_model_lines(&model, false, None);
        assert_eq!(unselected.len(), 1, "no detail line when not selected");

        let selected = llama_cpp_model_lines(&model, true, None);
        assert_eq!(selected.len(), 2, "a detail line appears when selected");
        let detail: String = selected[1]
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect();
        assert!(detail.contains("qwen2"));
        assert!(detail.contains("7.0B params"));
        assert!(detail.contains("ctx 32768"));
        assert!(detail.contains("4.8 GB")); // 5.2e9 bytes as GiB (1_073_741_824 divisor)
        assert!(detail.contains("chat template"));
    }

    // The three tests below exercise `llama_cpp_fit_tag`'s real threshold
    // logic, which only exists (and is only ever fed a non-`None` estimate
    // in practice) when `gguf-management` is compiled in - see that
    // function's doc comment. `llama_cpp_model_lines_shows_no_fit_tag_when_budget_is_unknown`
    // just below isn't gated, since "no tag when budget is unknown" holds
    // in every build.

    #[cfg(feature = "gguf-management")]
    #[test]
    fn llama_cpp_model_lines_shows_a_fit_tag_when_budget_is_known() {
        let model = llama_cpp_model_fixture("/models/a.gguf"); // 5.2 GB estimate
        let text: String = llama_cpp_model_lines(&model, false, Some(10_000_000_000))[0]
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect();
        assert!(text.contains("[Fits]"), "got: {text}");
    }

    #[cfg(feature = "gguf-management")]
    #[test]
    fn llama_cpp_model_lines_shows_wont_fit_when_estimate_exceeds_budget() {
        let model = llama_cpp_model_fixture("/models/a.gguf"); // 5.2 GB estimate
        let text: String = llama_cpp_model_lines(&model, false, Some(1_000_000_000))[0]
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect();
        assert!(text.contains("[Won't fit]"), "got: {text}");
    }

    #[cfg(feature = "gguf-management")]
    #[test]
    fn llama_cpp_model_lines_shows_the_context_length_the_estimate_used() {
        let mut model = llama_cpp_model_fixture("/models/a.gguf"); // 5.2 GB estimate
        model.estimated_memory_context_length = Some(8_192);
        let text: String = llama_cpp_model_lines(&model, false, Some(10_000_000_000))[0]
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect();
        assert!(text.contains("[Fits (ctx 8192)]"), "got: {text}");
    }

    #[cfg(not(feature = "gguf-management"))]
    #[test]
    fn llama_cpp_model_lines_shows_no_fit_tag_without_the_gguf_management_feature() {
        // Nothing in a `not(gguf-management)` build ever actually populates
        // `estimated_memory_bytes`, but even if a caller set it directly
        // (as this fixture does), the tag must stay suppressed - matches
        // `llama_cpp_fit_tag`'s `not(feature = ...)` stub always returning
        // `None`.
        let model = llama_cpp_model_fixture("/models/a.gguf"); // 5.2 GB estimate
        let text: String = llama_cpp_model_lines(&model, false, Some(10_000_000_000))[0]
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect();
        assert!(!text.contains('['), "got: {text}");
    }

    #[test]
    fn llama_cpp_model_lines_shows_no_fit_tag_when_budget_is_unknown() {
        let model = llama_cpp_model_fixture("/models/a.gguf");
        let text: String = llama_cpp_model_lines(&model, false, None)[0]
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect();
        assert!(!text.contains('['), "got: {text}");
    }

    #[tokio::test]
    async fn llama_cpp_models_dialog_shows_hardware_detecting_state() {
        let mut app = test_app().await;
        app.mode = AppMode::LlamaCppModelPicker;
        app.llama_cpp_hardware_loading = true;

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("detecting hardware"));
    }

    #[tokio::test]
    async fn llama_cpp_models_dialog_shows_hardware_summary_once_detected() {
        let mut app = test_app().await;
        app.mode = AppMode::LlamaCppModelPicker;
        app.llama_cpp_hardware = Some(crate::tui::llama_cpp_download::HardwareSummary {
            gpu_name: Some("Test GPU 9000".to_string()),
            vram_available_bytes: Some(21_474_836_480),
            system_ram_total_bytes: Some(34_359_738_368),
        });

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("Test GPU 9000"));
        assert!(screen.contains("RAM"));
    }

    #[tokio::test]
    async fn llama_cpp_models_dialog_shows_display_name_not_the_raw_path() {
        let mut app = test_app().await;
        app.mode = AppMode::LlamaCppModelPicker;
        let mut model = llama_cpp_model_fixture("/models/sha256-deadbeef.gguf");
        model.display_name = Some("qwen2.5-coder:7b".to_string());
        app.llama_cpp_models = vec![model];

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("qwen2.5-coder:7b"));
        assert!(!screen.contains("sha256-deadbeef"));
    }

    #[tokio::test]
    async fn llama_cpp_models_dialog_shows_loading_state() {
        let mut app = test_app().await;
        app.mode = AppMode::LlamaCppModelPicker;
        app.llama_cpp_loading = true;

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("Scanning for local models"));
    }

    #[tokio::test]
    async fn llama_cpp_download_progress_shows_status_and_bar() {
        let mut app = test_app().await;
        app.mode = AppMode::LlamaCppModelPicker;
        app.llama_cpp_download_input = "hf:org/repo/model.gguf".to_string();
        app.llama_cpp_download_running = true;
        app.llama_cpp_download_status = Some("12.0 / 24.0 MB".to_string());
        app.llama_cpp_download_fraction = Some(0.5);

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("Downloading 'hf:org/repo/model.gguf'"));
        assert!(screen.contains("12.0 / 24.0 MB"));
        assert!(screen.contains("50%"));
    }

    #[tokio::test]
    async fn llama_cpp_confirm_delete_shows_prompt() {
        let mut app = test_app().await;
        app.mode = AppMode::LlamaCppModelPicker;
        app.llama_cpp_confirm_delete = Some(std::path::PathBuf::from("/models/qwen.gguf"));

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("Delete 'qwen.gguf'?"));
        assert!(screen.contains("Confirm delete"));
    }

    #[tokio::test]
    async fn llama_cpp_switching_shows_loading_message() {
        let mut app = test_app().await;
        app.mode = AppMode::LlamaCppModelPicker;
        app.llama_cpp_switching = Some(std::path::PathBuf::from("/models/qwen.gguf"));

        let screen = render_to_string(&app, 100, 20);
        assert!(screen.contains("Loading 'qwen.gguf'"));
    }
}
