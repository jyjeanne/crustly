//! What the Ollama tab of the Models screen (`models.rs`) does with Ollama.
//!
//! Lets the user type/pick an Ollama model name and pull it without leaving
//! Crustly. Ollama has no API to *search* its online library - only to pull
//! a model whose `repo:tag` name is already known (like `ollama pull <name>`
//! on the CLI) - so suggestions here are a curated static list plus whatever
//! is already installed locally, not a text search over a remote catalog.
//!
//! Without `--features ollama`, everything here returns an error that says so.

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

/// How far a pull is. Ollama reports one layer at a time: the layers are
/// summed by digest, or the percentage would start again at each.
#[derive(Debug, Default)]
pub struct PullTotals {
    layers: std::collections::HashMap<String, (u64, u64)>,
    reached: f64,
}

impl PullTotals {
    /// Count a report. Returns the fraction to show: a new layer raises the
    /// total, so it is the highest reached so far. When all the known layers
    /// are there, it means nothing: a small one can come before the others.
    pub fn add(&mut self, digest: Option<&str>, total: Option<u64>, done: Option<u64>) -> f64 {
        if let (Some(digest), Some(total)) = (digest, total) {
            let layer = self.layers.entry(digest.to_string()).or_default();
            *layer = (total, layer.1.max(done.unwrap_or(0)).min(total));
        }
        let (total, done) = self
            .layers
            .values()
            .fold((0, 0), |sum, layer| (sum.0 + layer.0, sum.1 + layer.1));
        if done < total {
            self.reached = self.reached.max(done as f64 / total as f64);
        }
        self.reached
    }

    /// Bytes downloaded and to download, for the layers known so far.
    pub fn bytes(&self) -> (u64, u64) {
        self.layers
            .values()
            .fold((0, 0), |sum, layer| (sum.0 + layer.1, sum.1 + layer.0))
    }
}

/// An installed model, as Ollama lists it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OllamaModel {
    pub name: String,
    pub size_bytes: u64,
    /// As Ollama writes it: it starts with the date.
    pub modified_at: String,
}

/// Fetch the locally-installed models. The error is written for
/// the user: an Ollama that does not answer is not one without models.
#[cfg(feature = "ollama")]
pub async fn fetch_installed_models(host: String) -> Result<Vec<OllamaModel>, String> {
    match crate::llm::provider::ollama_models::list_models(&host).await {
        Ok(models) => {
            let models = models.into_iter().map(|m| OllamaModel {
                name: m.name,
                size_bytes: m.size_bytes,
                modified_at: m.modified_at,
            });
            Ok(models.collect())
        }
        Err(e) => {
            tracing::warn!("Could not list the Ollama models of {host}: {e:#}");
            let address = host
                .split_once("://")
                .map_or(host.as_str(), |(_, rest)| rest);
            Err(format!(
                "Ollama does not answer at {}. Start it with ollama serve, then press r.",
                address.trim_end_matches('/')
            ))
        }
    }
}

#[cfg(not(feature = "ollama"))]
pub async fn fetch_installed_models(_host: String) -> Result<Vec<OllamaModel>, String> {
    Err("This build has no Ollama support. Rebuild with --features ollama.".to_string())
}

/// What a model can do (`tools`, `vision`…), as Ollama says.
#[cfg(feature = "ollama")]
pub async fn capabilities(host: &str, model: &str) -> Result<Vec<String>, String> {
    let details = crate::llm::provider::ollama_models::show_model(host, model).await;
    details
        .map(|details| details.capabilities)
        .map_err(|e| format!("{e:#}"))
}

#[cfg(not(feature = "ollama"))]
pub async fn capabilities(_host: &str, _model: &str) -> Result<Vec<String>, String> {
    Err("This build has no Ollama support.".to_string())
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

/// Pull `model`, telling `progress` the status and the fraction so far.
#[cfg(feature = "ollama")]
pub async fn pull(
    host: &str,
    model: &str,
    progress: impl Fn(String, Option<f64>),
) -> Result<(), String> {
    use crate::llm::provider::ollama_models;

    let (sender, mut reports) = tokio::sync::mpsc::unbounded_channel();
    let pull = ollama_models::pull_model(host, model, sender);
    let follow = async {
        let mut totals = PullTotals::default();
        while let Some(report) = reports.recv().await {
            let fraction = totals.add(report.digest.as_deref(), report.total, report.completed);
            let (done, total) = totals.bytes();
            if total == 0 {
                progress(report.status, None);
            } else {
                let status = super::models::progress_text(done, Some(total));
                progress(status, Some(fraction));
            }
        }
    };
    let (pulled, ()) = tokio::join!(pull, follow);
    pulled.map_err(|e| format!("{e:#}"))
}

#[cfg(not(feature = "ollama"))]
pub async fn pull(
    _host: &str,
    _model: &str,
    _progress: impl Fn(String, Option<f64>),
) -> Result<(), String> {
    Err("This build has no Ollama support. Rebuild with --features ollama.".to_string())
}

/// Delete an installed model.
#[cfg(feature = "ollama")]
pub async fn delete(host: &str, model: &str) -> Result<(), String> {
    let deleted = crate::llm::provider::ollama_models::delete_model(host, model).await;
    deleted.map_err(|e| format!("{e:#}"))
}

#[cfg(not(feature = "ollama"))]
pub async fn delete(_host: &str, _model: &str) -> Result<(), String> {
    Err("This build has no Ollama support. Rebuild with --features ollama.".to_string())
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

    /// AT-44: whatever order Ollama reports the layers in.
    #[test]
    fn at_44_the_percentage_never_decreases() {
        let mut totals = PullTotals::default();
        let mut shown = Vec::new();
        for (digest, total, done) in [
            (None, None, None),
            (Some("a"), Some(100), None),
            (Some("a"), Some(100), Some(100)),
            // A much larger layer appears.
            (Some("b"), Some(900), Some(0)),
            (Some("b"), Some(900), Some(450)),
            // Reported again, from the start.
            (Some("b"), Some(900), Some(10)),
            (Some("a"), Some(100), Some(100)),
            (None, None, None),
            (Some("b"), Some(900), Some(900)),
        ] {
            shown.push(totals.add(digest, total, done));
        }
        assert!(shown.is_sorted(), "{shown:?}");
        assert_eq!(shown[2], 0.0, "the first layer is not the model");
        assert_eq!(shown.last(), Some(&0.55));
        assert_eq!(totals.bytes(), (1000, 1000));
    }
}
