//! Backend glue for the TUI's "Model Download" dialog (Ctrl+D in Chat mode).
//!
//! Lets the user type/pick an Ollama model name and pull it without leaving
//! Crustly. Ollama has no API to *search* its online library - only to pull
//! a model whose `repo:tag` name is already known (like `ollama pull <name>`
//! on the CLI) - so suggestions here are a curated static list plus whatever
//! is already installed locally, not a text search over a remote catalog.
//!
//! The actual pull only runs when this crate is built with `--features
//! ollama`; otherwise `spawn_pull` immediately reports a clear error instead
//! of silently doing nothing.

use super::events::TuiEvent;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinHandle;

/// Curated list of models known to work well for coding, mirroring the
/// "Recommended Local Models" section in the README. Purely a starting
/// point for the suggestions list - the user can type any other name.
pub const CURATED_MODELS: &[&str] = &[
    "qwen2.5-coder:7b",
    "gemma3:12b",
    "gemma4:26b",
    "llama3.1:8b",
    "llama3.2:3b",
    "mistral:latest",
    "deepseek-r1:14b",
    "ornith:9b",
];

/// One progress update from an in-flight pull, decoupled from the `ollama`
/// feature so it can live on the always-compiled `TuiEvent` enum.
#[derive(Debug, Clone)]
pub struct ModelPullProgress {
    pub status: String,
    pub total: Option<u64>,
    pub completed: Option<u64>,
}

impl ModelPullProgress {
    /// Completion fraction for the current layer (0.0-1.0), if known.
    pub fn fraction(&self) -> Option<f64> {
        let total = self.total.filter(|t| *t > 0)? as f64;
        let completed = self.completed? as f64;
        Some((completed / total).clamp(0.0, 1.0))
    }
}

/// Build the suggestion list for the current query: locally-installed
/// models first (already downloaded, marked separately by the caller),
/// then curated picks, filtered by a case-insensitive substring match.
/// Empty query returns the unfiltered combined list.
pub fn filter_suggestions(query: &str, installed: &[String]) -> Vec<String> {
    let query_lc = query.trim().to_lowercase();

    let mut seen = std::collections::HashSet::new();
    let mut suggestions = Vec::new();

    for name in installed
        .iter()
        .cloned()
        .chain(CURATED_MODELS.iter().map(|s| s.to_string()))
    {
        if !query_lc.is_empty() && !name.to_lowercase().contains(&query_lc) {
            continue;
        }
        if seen.insert(name.clone()) {
            suggestions.push(name);
        }
    }

    suggestions
}

/// Fetch the names of the locally-installed models. The error is written for
/// the user: an Ollama that does not answer is not one without models.
#[cfg(feature = "ollama")]
pub async fn fetch_installed_models(host: String) -> Result<Vec<String>, String> {
    match crate::llm::provider::ollama_models::list_models(&host).await {
        Ok(models) => Ok(models.into_iter().map(|m| m.name).collect()),
        Err(e) => {
            tracing::warn!("Could not list the Ollama models of {host}: {e:#}");
            let address = host
                .split_once("://")
                .map_or(host.as_str(), |(_, rest)| rest);
            Err(format!(
                "Ollama does not answer at {}. Start it with `ollama serve`, then refresh.",
                address.trim_end_matches('/')
            ))
        }
    }
}

#[cfg(not(feature = "ollama"))]
pub async fn fetch_installed_models(_host: String) -> Result<Vec<String>, String> {
    Err("This build has no Ollama support. Rebuild with --features ollama.".to_string())
}

/// Build a native Ollama provider for `model`, for the Provider Switch
/// dialog (Ctrl+W). Returns a clear error instead of silently doing
/// nothing when this build wasn't compiled with `--features ollama`.
///
/// `config` is the user's `[providers.ollama]` section. It MUST be applied
/// here: this used to build a bare `OllamaProvider::new(host)`, silently
/// dropping keep_alive/num_ctx/sampling and the whole per-model overrides
/// map - so every model reached via Ctrl+W ran unconfigured (most visibly,
/// a per-model `num_ctx` fell back to the 8192 default and reasoning models
/// exhausted their window mid-turn without ever emitting a tool call).
/// `None` (no `[providers.ollama]` in config) falls back to a bare provider
/// on `host`.
#[cfg(feature = "ollama")]
pub fn build_ollama_provider(
    host: &str,
    model: &str,
    config: Option<&crate::config::OllamaProviderConfig>,
) -> Result<std::sync::Arc<dyn crate::llm::provider::Provider>, String> {
    let provider = match config {
        Some(cfg) => {
            // Same construction path as startup (see
            // `ollama_provider_from_config`), with the picked model overriding
            // the config's default_model. Keep the App's host authoritative in
            // case it was overridden at runtime.
            let mut cfg = cfg.clone();
            cfg.host = host.to_string();
            crate::llm::provider::ollama_provider_from_config(&cfg, Some(model))
        }
        None => crate::llm::provider::OllamaProvider::new(host.to_string())
            .with_default_model(model.to_string()),
    };
    Ok(std::sync::Arc::new(provider))
}

#[cfg(not(feature = "ollama"))]
pub fn build_ollama_provider(
    _host: &str,
    _model: &str,
    _config: Option<&crate::config::OllamaProviderConfig>,
) -> Result<std::sync::Arc<dyn crate::llm::provider::Provider>, String> {
    Err(
        "This build of crustly was compiled without the 'ollama' feature. \
         Rebuild with `--features ollama` (or `all-llm`)."
            .to_string(),
    )
}

/// Start pulling `model` in the background, forwarding progress and the
/// final result through `event_sender`. Returns the `JoinHandle` of the
/// pull task itself so the caller can `.abort()` it (e.g. on Esc).
#[cfg(feature = "ollama")]
pub async fn spawn_pull(
    host: String,
    model: String,
    event_sender: UnboundedSender<TuiEvent>,
) -> JoinHandle<()> {
    use crate::llm::provider::ollama_models;

    let (progress_tx, mut progress_rx) =
        tokio::sync::mpsc::unbounded_channel::<ollama_models::PullProgress>();

    let forward_sender = event_sender.clone();
    tokio::spawn(async move {
        while let Some(p) = progress_rx.recv().await {
            let _ = forward_sender.send(TuiEvent::OllamaPullProgress(ModelPullProgress {
                status: p.status,
                total: p.total,
                completed: p.completed,
            }));
        }
    });

    let model_for_task = model.clone();
    tokio::spawn(async move {
        let result = ollama_models::pull_model(&host, &model_for_task, progress_tx).await;
        let _ = event_sender.send(TuiEvent::OllamaPullFinished {
            model: model_for_task,
            error: result.err().map(|e| e.to_string()),
        });
    })
}

#[cfg(not(feature = "ollama"))]
pub async fn spawn_pull(
    _host: String,
    model: String,
    event_sender: UnboundedSender<TuiEvent>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let _ = event_sender.send(TuiEvent::OllamaPullFinished {
            model,
            error: Some(
                "This build of crustly was compiled without the 'ollama' feature. \
                 Rebuild with `--features ollama` (or `all-llm`)."
                    .to_string(),
            ),
        });
    })
}

/// Start deleting `model` in the background, forwarding the result through
/// `event_sender`. Returns the `JoinHandle` so the caller can `.abort()` it
/// (e.g. on Esc), mirroring `spawn_pull` - though a delete is a single
/// request/response rather than a stream, so there's no progress to forward.
#[cfg(feature = "ollama")]
pub async fn spawn_delete(
    host: String,
    model: String,
    event_sender: UnboundedSender<TuiEvent>,
) -> JoinHandle<()> {
    use crate::llm::provider::ollama_models;

    tokio::spawn(async move {
        let result = ollama_models::delete_model(&host, &model).await;
        let _ = event_sender.send(TuiEvent::OllamaDeleteFinished {
            model,
            error: result.err().map(|e| e.to_string()),
        });
    })
}

#[cfg(not(feature = "ollama"))]
pub async fn spawn_delete(
    _host: String,
    model: String,
    event_sender: UnboundedSender<TuiEvent>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let _ = event_sender.send(TuiEvent::OllamaDeleteFinished {
            model,
            error: Some(
                "This build of crustly was compiled without the 'ollama' feature. \
                 Rebuild with `--features ollama` (or `all-llm`)."
                    .to_string(),
            ),
        });
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Regression: the Ctrl+W switch built a bare `OllamaProvider::new(host)`,
    /// dropping the entire `[providers.ollama]` config. Most damagingly, a
    /// per-model `num_ctx` (e.g. gemma4's 32768) fell back to the 8192 default
    /// after a switch, so the model exhausted its window mid-reasoning and
    /// never emitted a tool call. The switch path must apply the config: the
    /// provider's `context_window` for the switched-to model is the observable.
    #[cfg(feature = "ollama")]
    #[test]
    fn switch_built_provider_applies_per_model_num_ctx_from_config() {
        let mut cfg = crate::config::OllamaProviderConfig::default();
        cfg.models.insert(
            "gemma4:12B".to_string(),
            crate::config::OllamaModelConfig {
                num_ctx: Some(32768),
                ..Default::default()
            },
        );

        let provider =
            build_ollama_provider("http://localhost:11434", "gemma4:12B", Some(&cfg)).unwrap();
        assert_eq!(
            provider.context_window("gemma4:12B"),
            Some(32768),
            "the switched-to model must get its configured per-model num_ctx"
        );

        // Without config the old bare fallback still applies (default window).
        let bare = build_ollama_provider("http://localhost:11434", "gemma4:12B", None).unwrap();
        assert_eq!(bare.context_window("gemma4:12B"), Some(8192));
    }

    #[test]
    fn filter_suggestions_empty_query_returns_all_deduped() {
        let installed = vec!["qwen2.5-coder:7b".to_string(), "llava:13b".to_string()];
        let suggestions = filter_suggestions("", &installed);
        // installed models first, deduplicated against curated overlap
        assert_eq!(suggestions[0], "qwen2.5-coder:7b");
        assert_eq!(suggestions[1], "llava:13b");
        assert!(
            suggestions
                .iter()
                .filter(|s| *s == "qwen2.5-coder:7b")
                .count()
                == 1
        );
    }

    #[test]
    fn filter_suggestions_matches_substring_case_insensitive() {
        let suggestions = filter_suggestions("LLAMA", &[]);
        assert!(suggestions.contains(&"llama3.1:8b".to_string()));
        assert!(suggestions.contains(&"llama3.2:3b".to_string()));
        assert!(!suggestions.contains(&"mistral:latest".to_string()));
    }

    #[test]
    fn filter_suggestions_includes_ornith() {
        let suggestions = filter_suggestions("ornith", &[]);
        assert_eq!(suggestions, vec!["ornith:9b".to_string()]);
    }

    #[test]
    fn pull_progress_fraction() {
        let p = ModelPullProgress {
            status: "pulling abc".to_string(),
            total: Some(200),
            completed: Some(50),
        };
        assert_eq!(p.fraction(), Some(0.25));
    }
}
