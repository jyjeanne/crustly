//! What the llama.cpp tab of the Models screen (`models.rs`) does with
//! `.gguf` files: list, download, delete and load them.
//!
//! There is no server and no online search: a file is downloaded from a URL or
//! `hf:org/repo/file.gguf`.
//!
//! Every function exists in every build. Files need `gguf-management` (a
//! default feature); loading one needs `llama-cpp`. Without them the
//! functions find nothing, or return an error naming the feature to build
//! with.

use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A locally-present `.gguf` file, decoupled from the `llama-cpp` feature so
/// it can live on the always-compiled `TuiEvent`/`App` state - the TUI
/// equivalent of `llama_cpp_models::LocalGgufModel`. Field-for-field mirror
/// (see `list_local`'s mapping) so header-parsed metadata added in
/// `LocalGgufModel` (Phase M1) isn't dropped at this boundary even before a
/// later phase renders it.
#[derive(Debug, Clone)]
pub struct LlamaCppModelSummary {
    pub path: PathBuf,
    pub size_bytes: u64,
    pub quantization_hint: Option<String>,
    pub architecture: Option<String>,
    pub parameter_count: Option<u64>,
    pub context_length: Option<u64>,
    pub has_chat_template: bool,
    pub display_name: Option<String>,
    pub estimated_memory_bytes: Option<u64>,
    pub estimated_memory_includes_kv_cache: bool,
    /// The context length `estimated_memory_bytes` was actually computed
    /// at - see `LocalGgufModel::estimated_memory_context_length`. Appended
    /// to the Ctrl+G dialog's fit tag (`render.rs`'s `llama_cpp_fit_tag`,
    /// e.g. `"Fits (ctx 8192)"`) so the assumption behind an estimate is
    /// never hidden - the same figure `crustly llama-cpp list --best-fit`
    /// shows for the identical model.
    pub estimated_memory_context_length: Option<u64>,
    pub is_mmproj: bool,
    pub mmproj_path: Option<PathBuf>,
}

/// An unfinished download, the mirror of `llama_cpp_models::PartialDownload`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Partial {
    pub name: String,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub source: Option<String>,
}

#[cfg(feature = "gguf-management")]
impl From<crate::llm::provider::llama_cpp_models::PartialDownload> for Partial {
    fn from(partial: crate::llm::provider::llama_cpp_models::PartialDownload) -> Self {
        Self {
            name: partial.name,
            downloaded: partial.downloaded,
            total: partial.total,
            source: partial.source,
        }
    }
}

/// GPU offload / quantization details for the Model Info panel (Ctrl+O)
/// when the active provider is `llama-cpp`. Context size is already shown
/// generically via `App::provider_context_window()` - not duplicated here,
/// though it can legitimately differ from `context_length` below (the
/// *configured* `n_ctx` vs. the model's own *native/trained* context).
#[derive(Debug, Clone)]
pub struct LlamaCppModelDetails {
    pub n_gpu_layers: u32,
    pub quantization_hint: Option<String>,
    pub context_length: Option<u64>,
    pub has_chat_template: bool,
}

/// The Local Models dialog's (Ctrl+G) host-info row - the TUI equivalent of
/// `hardware_detect::HardwareInfo`, decoupled from the `gguf-management`
/// feature the same way `LlamaCppModelSummary` is decoupled from
/// `LocalGgufModel` (Phase M11).
#[derive(Debug, Clone)]
pub struct HardwareSummary {
    pub gpu_name: Option<String>,
    pub vram_available_bytes: Option<u64>,
    pub system_ram_total_bytes: Option<u64>,
}

impl HardwareSummary {
    /// Mirrors `hardware_detect::HardwareInfo::budget_bytes` - kept here
    /// too (not just called through to it) since the not-compiled-in
    /// variant of `detect_hardware_summary` below has no `HardwareInfo` to
    /// call through to at all.
    pub fn budget_bytes(&self) -> Option<u64> {
        match (self.vram_available_bytes, self.system_ram_total_bytes) {
            (None, None) => None,
            (vram, ram) => Some(vram.unwrap_or(0) + ram.unwrap_or(0)),
        }
    }
}

/// Detects this machine's hardware for the dialog's host-info row - see
/// `hardware_detect`'s own module doc for the "when this runs" rule this
/// respects (only called once, the first time the dialog opens - see
/// `App::open_llama_cpp_models`). Blocking (subprocess spawns), so this
/// wraps the real detection in `spawn_blocking` rather than calling it
/// directly on the async runtime.
#[cfg(feature = "gguf-management")]
pub async fn detect_hardware_summary() -> HardwareSummary {
    tokio::task::spawn_blocking(|| {
        let info = crate::llm::provider::hardware_detect::detect_hardware();
        HardwareSummary {
            gpu_name: info.gpu.as_ref().and_then(|g| g.name.clone()),
            vram_available_bytes: info.gpu.as_ref().and_then(|g| g.vram_available_bytes()),
            system_ram_total_bytes: info.system_ram_total_bytes,
        }
    })
    .await
    .unwrap_or(HardwareSummary {
        gpu_name: None,
        vram_available_bytes: None,
        system_ram_total_bytes: None,
    })
}

#[cfg(not(feature = "gguf-management"))]
pub async fn detect_hardware_summary() -> HardwareSummary {
    HardwareSummary {
        gpu_name: None,
        vram_available_bytes: None,
        system_ram_total_bytes: None,
    }
}

/// List `.gguf` files from `models_dir`, `extra_model_paths`, and (when
/// `Some`) Ollama's manifest tree - see
/// `llama_cpp_models::list_all_local_models` for the merge/dedup behavior.
/// Returns an empty list (never an error) when the feature isn't compiled
/// in or nothing could be scanned - the dialog just shows "no local
/// models" rather than surfacing a scan failure the user can't act on.
/// Blocking (synchronous directory scan + a GGUF header parse per file, and
/// a possibly-large Ollama manifest tree walk), so - like
/// `detect_hardware_summary` and `spawn_switch`'s model load just below -
/// this runs the real work via `spawn_blocking` rather than directly on the
/// calling task, so it can't stall other work sharing that runtime worker
/// thread (event handling, streaming responses) while a large model
/// directory scans.
#[cfg(feature = "gguf-management")]
pub async fn list_local(
    models_dir: PathBuf,
    extra_model_paths: Vec<PathBuf>,
    ollama_models_dir: Option<PathBuf>,
) -> Vec<LlamaCppModelSummary> {
    use crate::llm::provider::llama_cpp_models::{self, LocalGgufModel};

    tokio::task::spawn_blocking(move || {
        llama_cpp_models::list_all_local_models(
            &models_dir,
            &extra_model_paths,
            ollama_models_dir.as_deref(),
        )
        .unwrap_or_default()
        .into_iter()
        .map(|m| {
            // Destructured with every field named and no `..` rest pattern
            // - deliberately, as a poor man's exhaustiveness check: a field
            // added to `LocalGgufModel` fails to compile right here instead
            // of silently never reaching this TUI-side mirror. See
            // `cli/mod.rs`'s `LlamaCppModelJson::from` for the identical
            // safeguard on the `--json` side's own mirror of this struct.
            let LocalGgufModel {
                path,
                size_bytes,
                modified_at: _,
                quantization_hint,
                architecture,
                parameter_count,
                context_length,
                has_chat_template,
                display_name,
                estimated_memory_bytes,
                estimated_memory_includes_kv_cache,
                estimated_memory_context_length,
                is_mmproj,
                mmproj_path,
            } = m;
            LlamaCppModelSummary {
                path,
                size_bytes,
                quantization_hint,
                architecture,
                parameter_count,
                context_length,
                has_chat_template,
                display_name,
                estimated_memory_bytes,
                estimated_memory_includes_kv_cache,
                estimated_memory_context_length,
                is_mmproj,
                mmproj_path,
            }
        })
        .collect()
    })
    .await
    .unwrap_or_default()
}

#[cfg(not(feature = "gguf-management"))]
pub async fn list_local(
    _models_dir: PathBuf,
    _extra_model_paths: Vec<PathBuf>,
    _ollama_models_dir: Option<PathBuf>,
) -> Vec<LlamaCppModelSummary> {
    Vec::new()
}

/// Build an `LlamaCppProvider` for `model_path`, applying `config` (the
/// user's `[providers.llama_cpp]` section) for every setting except
/// `model_path` itself, which is always overridden to the picked file -
/// mirrors `ollama_download::build_ollama_provider`'s config-preservation
/// rationale. Blocking: loads the whole model file and spawns its worker
/// thread - callers must run this via `tokio::task::spawn_blocking`, never
/// directly on an async task.
#[cfg(feature = "llama-cpp")]
pub fn build_llama_cpp_provider(
    model_path: PathBuf,
    config: Option<&crate::config::LlamaCppProviderConfig>,
) -> Result<Arc<dyn crate::llm::provider::Provider>, String> {
    let mut cfg = config.cloned().unwrap_or_default();
    cfg.model_path = model_path;
    crate::llm::provider::LlamaCppProvider::new(&cfg)
        .map(|p| Arc::new(p) as Arc<dyn crate::llm::provider::Provider>)
        .map_err(|e| e.to_string())
}

#[cfg(not(feature = "llama-cpp"))]
pub fn build_llama_cpp_provider(
    _model_path: PathBuf,
    _config: Option<&crate::config::LlamaCppProviderConfig>,
) -> Result<Arc<dyn crate::llm::provider::Provider>, String> {
    Err(
        "This build of crustly was compiled without the 'llama-cpp' feature. \
         Rebuild with `--features llama-cpp`."
            .to_string(),
    )
}

/// Whether the estimate of `model` exceeds what this machine has.
#[cfg(feature = "gguf-management")]
pub fn wont_fit(model: &LlamaCppModelSummary, hardware: Option<&HardwareSummary>) -> bool {
    use crate::llm::provider::llama_cpp_models::{hardware_fit, HardwareFit};
    let budget = hardware.and_then(HardwareSummary::budget_bytes);
    hardware_fit(model.estimated_memory_bytes, budget) == HardwareFit::WontFit
}

#[cfg(not(feature = "gguf-management"))]
pub fn wont_fit(_model: &LlamaCppModelSummary, _hardware: Option<&HardwareSummary>) -> bool {
    false
}

/// Said by a build without them.
pub const NOT_BUILT: &str =
    "This build cannot manage .gguf files. Rebuild with --features gguf-management.";

/// The name `source` (a URL or `hf:org/repo/file.gguf`) is saved under, or
/// what is wrong with it.
#[cfg(feature = "gguf-management")]
pub fn file_name(source: &str) -> Result<String, String> {
    crate::llm::provider::llama_cpp_models::download_file_name(source)
        .ok_or_else(|| "Type a URL, or hf:org/repo/file.gguf".to_string())
}

#[cfg(not(feature = "gguf-management"))]
pub fn file_name(_source: &str) -> Result<String, String> {
    Err(NOT_BUILT.to_string())
}

/// The unfinished download of the file `name`, if there is one.
#[cfg(feature = "gguf-management")]
pub fn partial(models_dir: &Path, name: &str) -> Option<Partial> {
    crate::llm::provider::llama_cpp_models::partial_download(models_dir, name).map(Partial::from)
}

#[cfg(not(feature = "gguf-management"))]
pub fn partial(_models_dir: &Path, _name: &str) -> Option<Partial> {
    None
}

/// Whether the unfinished download of `name` comes from `source`. None when
/// that was not written down.
#[cfg(feature = "gguf-management")]
pub fn comes_from(models_dir: &Path, name: &str, source: &str) -> Option<bool> {
    crate::llm::provider::llama_cpp_models::part_comes_from(models_dir, name, source)
}

#[cfg(not(feature = "gguf-management"))]
pub fn comes_from(_models_dir: &Path, _name: &str, _source: &str) -> Option<bool> {
    None
}

/// Every unfinished download.
#[cfg(feature = "gguf-management")]
pub fn partials(models_dir: &Path) -> Vec<Partial> {
    let found = crate::llm::provider::llama_cpp_models::partial_downloads(models_dir);
    found.into_iter().map(Partial::from).collect()
}

#[cfg(not(feature = "gguf-management"))]
pub fn partials(_models_dir: &Path) -> Vec<Partial> {
    Vec::new()
}

/// Delete the unfinished download of the file `name`.
#[cfg(feature = "gguf-management")]
pub fn delete_partial(models_dir: &Path, name: &str) -> Result<(), String> {
    let deleted = crate::llm::provider::llama_cpp_models::delete_partial(models_dir, name);
    deleted.map_err(|e| format!("{e:#}"))
}

#[cfg(not(feature = "gguf-management"))]
pub fn delete_partial(_models_dir: &Path, _name: &str) -> Result<(), String> {
    Err(NOT_BUILT.to_string())
}

/// Download `source`, telling `progress` the bytes so far and in all.
#[cfg(feature = "gguf-management")]
pub async fn download(
    source: &str,
    models_dir: &Path,
    progress: impl Fn(u64, Option<u64>),
) -> Result<(), String> {
    let (sender, mut reports) = tokio::sync::mpsc::unbounded_channel();
    let fetch = crate::llm::provider::llama_cpp_models::fetch_model(source, models_dir, sender);
    let follow = async {
        while let Some(report) = reports.recv().await {
            progress(report.bytes_downloaded, report.total_bytes);
        }
    };
    let (fetched, ()) = tokio::join!(fetch, follow);
    fetched.map(|_| ()).map_err(|e| format!("{e:#}"))
}

#[cfg(not(feature = "gguf-management"))]
pub async fn download(
    _source: &str,
    _models_dir: &Path,
    _progress: impl Fn(u64, Option<u64>),
) -> Result<(), String> {
    Err(NOT_BUILT.to_string())
}

/// Delete the `.gguf` file at `path`.
#[cfg(feature = "gguf-management")]
pub fn delete(path: &Path) -> Result<(), String> {
    let deleted = crate::llm::provider::llama_cpp_models::delete_model(path);
    deleted.map_err(|e| format!("{e:#}"))
}

#[cfg(not(feature = "gguf-management"))]
pub fn delete(_path: &Path) -> Result<(), String> {
    Err(NOT_BUILT.to_string())
}

#[cfg(test)]
mod tests {
    #[allow(unused_imports)] // Not in every build.
    use super::*;

    #[cfg(not(feature = "gguf-management"))]
    #[tokio::test]
    async fn list_local_without_feature_is_empty() {
        assert!(list_local(PathBuf::from("/tmp/anything"), Vec::new(), None)
            .await
            .is_empty());
    }

    #[cfg(not(feature = "llama-cpp"))]
    #[tokio::test]
    async fn build_provider_without_feature_reports_a_clear_error() {
        let err = match build_llama_cpp_provider(PathBuf::from("/tmp/model.gguf"), None) {
            Err(e) => e,
            Ok(_) => panic!("expected an error without the llama-cpp feature"),
        };
        assert!(
            err.contains("llama-cpp"),
            "error should name the feature: {err}"
        );
    }
}
