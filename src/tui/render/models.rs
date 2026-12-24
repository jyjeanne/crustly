//! The Models screen: a tab for Ollama, one for the `.gguf` files.

use super::activity::format_elapsed;
use super::header::spinner;
use super::list::{filter_line, nothing, render_list, Item, List};
use crate::tui::app::App;
use crate::tui::llama_cpp_download::{HardwareSummary, NOT_BUILT};
use crate::tui::models::{percent, size_text, stopped_at, Download, Engine, Row};
use crate::tui::ollama_download::CURATED_MODELS;
use crate::tui::text::visible;
use crate::tui::theme::Theme;
use ratatui::{
    layout::Rect,
    style::Color,
    text::{Line, Span},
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
    t: &Theme,
    estimated_memory_bytes: Option<u64>,
    estimated_memory_context_length: Option<u64>,
    budget_bytes: Option<u64>,
) -> Option<(String, Color)> {
    use crate::llm::provider::llama_cpp_models::HardwareFit;
    let (label, color) = match crate::llm::provider::llama_cpp_models::hardware_fit(
        estimated_memory_bytes,
        budget_bytes,
    ) {
        HardwareFit::Fits => ("Fits", t.success),
        HardwareFit::Tight => ("Tight", t.warning),
        HardwareFit::WontFit => ("Won't fit", t.danger),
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
    _t: &Theme,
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
    t: &Theme,
    model: &crate::tui::llama_cpp_download::LlamaCppModelSummary,
    is_selected: bool,
    budget_bytes: Option<u64>,
) -> Vec<Line<'static>> {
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
        Span::styled(visible(&name), t.text()),
        Span::styled(format!("  {size_gb:.2} GB, {quant}"), t.muted()),
    ];
    if let Some((label, color)) = llama_cpp_fit_tag(
        t,
        model.estimated_memory_bytes,
        model.estimated_memory_context_length,
        budget_bytes,
    ) {
        main_line_spans.push(Span::styled(format!("  {label}"), t.fg(color)));
    }
    let mut lines = vec![Line::from(main_line_spans)];

    if is_selected {
        let mut parts = Vec::new();
        if let Some(arch) = &model.architecture {
            parts.push(visible(arch));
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
                format!("  {}", parts.join(" · ")),
                t.muted(),
            )));
        }
    }

    lines
}

/// This machine, which the files must fit.
fn hardware_line(app: &App) -> Line<'static> {
    let style = app.theme.muted();
    let Some(hardware) = &app.models.hardware else {
        let says = if app.models.detecting {
            "detecting hardware…"
        } else {
            ""
        };
        return Line::styled(says, style);
    };
    let gpu = match (&hardware.gpu_name, hardware.vram_available_bytes) {
        (Some(name), Some(vram)) => format!("{name} ({} VRAM free)", size_text(vram)),
        (Some(name), None) => format!("{name} (VRAM unknown)"),
        (None, _) => "CPU-only".to_string(),
    };
    let ram = match hardware.system_ram_total_bytes {
        Some(bytes) => format!("RAM {}", size_text(bytes)),
        None => "RAM unknown".to_string(),
    };
    Line::styled(format!("{gpu} · {ram}"), style)
}

/// `[Ollama 3]   llama.cpp 2 ↓41%`.
fn tabs(app: &App) -> Line<'static> {
    let t = &app.theme;
    let mut spans = Vec::new();
    for engine in Engine::ALL {
        let models = &app.models;
        let count = match engine {
            Engine::Ollama => models.installed.len(),
            Engine::LlamaCpp => models.files.len(),
        };
        let mut title = engine.title().to_string();
        if count > 0 {
            title.push_str(&format!(" {count}"));
        }
        if engine == models.active {
            spans.push(Span::styled(format!("[{title}]"), t.bold(t.accent)));
        } else {
            spans.push(Span::styled(format!(" {title}"), t.muted()));
            match &models.tab(engine).download {
                Some(download) if download.failed.is_some() => {
                    spans.push(Span::styled(" !", t.bold(t.danger)));
                }
                Some(download) => {
                    let far = download.fraction.map(percent).unwrap_or_default();
                    spans.push(Span::styled(format!(" ↓{far}"), t.fg(t.accent)));
                }
                None => {}
            }
        }
        spans.push(Span::raw("  "));
    }
    Line::from(spans)
}

fn download_rows(app: &App, download: &Download) -> Vec<Line<'static>> {
    const BAR: usize = 30;
    let t = &app.theme;
    let name = Span::styled(visible(&download.name), t.text());
    if let Some(error) = &download.failed {
        return vec![
            Line::from(vec![
                Span::styled("✗ ", t.fg(t.danger)),
                name,
                Span::styled("  not downloaded  ", t.muted()),
                Span::styled("Enter retry", t.bold(t.text)),
            ]),
            Line::styled(visible(error), t.fg(t.danger)),
        ];
    }
    let mut first = vec![Span::styled("↓ ", t.fg(t.accent)), name];
    let status = if download.stopping {
        "stopping"
    } else {
        &download.status
    };
    first.push(Span::styled(format!("  {}", visible(status)), t.muted()));
    let mut rows = vec![Line::from(first)];
    if let Some(fraction) = download.fraction {
        let filled = ((fraction * BAR as f64) as usize).min(BAR);
        rows.push(Line::from(vec![
            Span::styled("█".repeat(filled), t.fg(t.success)),
            Span::styled("░".repeat(BAR - filled), t.muted()),
            Span::styled(format!(" {}", percent(fraction)), t.text()),
        ]));
    }
    rows
}

fn item(app: &App, engine: Engine, row: Row) -> Item<'static> {
    let (t, models) = (&app.theme, &app.models);
    let mark = if app.model_in_use(row) { "● " } else { "  " };
    let mark = Span::styled(mark, t.fg(t.success));
    let named = |name: &str, about: String| {
        Line::from(vec![
            mark.clone(),
            Span::styled(visible(name), t.text()),
            Span::styled(format!("  {about}"), t.muted()),
        ])
    };
    let mut item = Item::default();
    match row {
        Row::Download => {
            if let Some(download) = &models.tab(engine).download {
                item.lines = download_rows(app, download);
            }
        }
        Row::Installed(at) => {
            let model = &models.installed[at];
            let day: String = model.modified_at.chars().take(10).collect();
            let about = format!("{}  {}", size_text(model.size_bytes), visible(&day));
            item.group = Some("Installed".to_string());
            item.lines = vec![named(&model.name, about)];
            if let Some(Some(can)) = models.capabilities.get(&model.name) {
                let can = visible(&can.join(" · "));
                item.body = vec![Line::styled(format!("  {can}"), t.muted())];
            }
        }
        Row::Suggested(at) => {
            item.group = Some("Suggested".to_string());
            item.lines = vec![named(CURATED_MODELS[at], "not downloaded".to_string())];
        }
        Row::Partial(at) => {
            let partial = &models.partials[at];
            let about = format!("stopped at {}", stopped_at(partial));
            item.lines = vec![named(&partial.name, about)];
        }
        Row::File(at) => {
            let model = &models.files[at];
            let budget = models.hardware.as_ref();
            let budget = budget.and_then(HardwareSummary::budget_bytes);
            let mut lines = llama_cpp_model_lines(t, model, true, budget);
            item.body = lines.split_off(1);
            lines[0].spans.insert(0, mark);
            if models.loading.as_ref().is_some_and(|l| l.0 == model.path) {
                let time = format_elapsed(app.loading_elapsed().unwrap_or_default());
                let says = format!("  {} loading {time}", spinner(app));
                lines[0].spans.push(Span::styled(says, t.fg(t.accent)));
            }
            item.lines = lines;
        }
    }
    if models.tab(engine).deleting == Some(app.model_key(engine, row)) {
        if let Some(first) = item.lines.first_mut() {
            first.spans.push(Span::styled("  deleting", t.fg(t.danger)));
        }
    }
    item
}

pub(super) fn render_models(f: &mut Frame, app: &App, area: Rect) {
    let (t, models) = (&app.theme, &app.models);
    let engine = models.active;
    let mut head = vec![tabs(app)];
    if engine == Engine::LlamaCpp {
        head.push(hardware_line(app));
    }
    head.push(Line::default());
    if let Some(typed) = &models.typing {
        let example = match engine {
            Engine::Ollama => "a model name, e.g. qwen2.5-coder:7b",
            Engine::LlamaCpp => "a URL, or hf:org/repo/file.gguf",
        };
        let mut line = vec![Span::styled("Download: ", t.bold(t.accent))];
        if typed.is_empty() {
            line.push(t.cursor());
            line.push(Span::styled(example, t.muted()));
        } else {
            line.push(Span::styled(visible(typed), t.text()));
            line.push(t.cursor());
        }
        head.push(Line::from(line));
        head.push(Line::default());
    }
    head.extend(filter_line(app));

    let rows = app.model_rows(engine);
    let error = models.error.as_ref().filter(|_| engine == Engine::Ollama);
    if let Some(error) = error {
        head.push(Line::styled(visible(error), t.fg(t.danger)));
    }
    let filtered = !app.filter.query.is_empty();
    if app.reading_models(engine) {
        let says = format!("{} Reading the models", spinner(app));
        head.push(Line::styled(says, t.muted()));
    } else if app.models_awaited(engine) || error.is_some() {
    } else if filtered && rows.is_empty() {
        head.push(nothing(app, ""));
    } else if !filtered && engine == Engine::Ollama && models.installed.is_empty() {
        head.push(Line::styled(
            "No models yet. Enter pulls the suggested one, n pulls by name.",
            t.muted(),
        ));
    } else if !filtered && rows.is_empty() {
        let says = if cfg!(feature = "gguf-management") {
            let dir = models.models_dir.display();
            format!("No .gguf files in {dir}. Press n to download one.")
        } else {
            NOT_BUILT.to_string()
        };
        head.push(Line::styled(visible(&says), t.muted()));
    }
    let list = List {
        head,
        items: rows.iter().map(|row| item(app, engine, *row)).collect(),
        selected: models.tab(engine).selected,
        ..Default::default()
    };
    render_list(f, app, area, list);
}

#[cfg(test)]
mod tests {
    use super::*;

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

        let lines = llama_cpp_model_lines(&Theme::DARK, &model, false, None);
        let text: String = lines[0].spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(text.contains("qwen2.5-coder:7b"));
        assert!(!text.contains("sha256-abc123"));
    }

    #[test]
    fn llama_cpp_model_lines_labels_a_paired_and_an_unpaired_mmproj_entry_differently() {
        let mut paired = llama_cpp_model_fixture("/models/a.gguf");
        paired.mmproj_path = Some(std::path::PathBuf::from("/models/mmproj-a.gguf"));
        let paired_text: String = llama_cpp_model_lines(&Theme::DARK, &paired, false, None)[0]
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect();
        assert!(paired_text.contains("(+ mmproj)"));

        let mut unpaired = llama_cpp_model_fixture("/models/mmproj-b.gguf");
        unpaired.is_mmproj = true;
        let unpaired_text: String = llama_cpp_model_lines(&Theme::DARK, &unpaired, false, None)[0]
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect();
        assert!(unpaired_text.contains("[mmproj]"));
    }

    #[test]
    fn llama_cpp_model_lines_shows_a_detail_line_only_when_selected() {
        let model = llama_cpp_model_fixture("/models/a.gguf");

        let unselected = llama_cpp_model_lines(&Theme::DARK, &model, false, None);
        assert_eq!(unselected.len(), 1, "no detail line when not selected");

        let selected = llama_cpp_model_lines(&Theme::DARK, &model, true, None);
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
        let text: String = llama_cpp_model_lines(&Theme::DARK, &model, false, Some(10_000_000_000))
            [0]
        .spans
        .iter()
        .map(|s| s.content.as_ref())
        .collect();
        assert!(text.contains("Fits"), "got: {text}");
    }

    #[cfg(feature = "gguf-management")]
    #[test]
    fn llama_cpp_model_lines_shows_wont_fit_when_estimate_exceeds_budget() {
        let model = llama_cpp_model_fixture("/models/a.gguf"); // 5.2 GB estimate
        let text: String = llama_cpp_model_lines(&Theme::DARK, &model, false, Some(1_000_000_000))
            [0]
        .spans
        .iter()
        .map(|s| s.content.as_ref())
        .collect();
        assert!(text.contains("Won't fit"), "got: {text}");
    }

    #[cfg(feature = "gguf-management")]
    #[test]
    fn llama_cpp_model_lines_shows_the_context_length_the_estimate_used() {
        let mut model = llama_cpp_model_fixture("/models/a.gguf"); // 5.2 GB estimate
        model.estimated_memory_context_length = Some(8_192);
        let text: String = llama_cpp_model_lines(&Theme::DARK, &model, false, Some(10_000_000_000))
            [0]
        .spans
        .iter()
        .map(|s| s.content.as_ref())
        .collect();
        assert!(text.contains("Fits (ctx 8192)"), "got: {text}");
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
        let text: String = llama_cpp_model_lines(&Theme::DARK, &model, false, Some(10_000_000_000))
            [0]
        .spans
        .iter()
        .map(|s| s.content.as_ref())
        .collect();
        assert!(!text.contains("it"), "got: {text}");
    }

    #[test]
    fn llama_cpp_model_lines_shows_no_fit_tag_when_budget_is_unknown() {
        let model = llama_cpp_model_fixture("/models/a.gguf");
        let text: String = llama_cpp_model_lines(&Theme::DARK, &model, false, None)[0]
            .spans
            .iter()
            .map(|s| s.content.as_ref())
            .collect();
        assert!(!text.contains("it"), "got: {text}");
    }
}
