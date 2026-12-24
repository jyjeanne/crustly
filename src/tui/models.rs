//! The Models screen (docs/tui-redesign.md §7.8): one tab for Ollama, one for
//! the local `.gguf` files. Downloads belong to the application, not to the
//! screen: closing it stops nothing, opening it resets nothing.

use super::app::App;
use super::events::{AppMode, Handed, TuiEvent};
use super::keymap;
use super::lists::{edit, holds, moved, Confirm, Confirmed, Filter};
use super::llama_cpp_download::{self as gguf, HardwareSummary, LlamaCppModelSummary, Partial};
use super::ollama_download::{self as ollama, OllamaModel, CURATED_MODELS};
use crate::config::{LlamaCppProviderConfig, OllamaProviderConfig};
use crate::llm::provider::Provider;
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent};
use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::task::JoinHandle;

/// Said when the model or the tools cannot change now.
pub(super) const BUSY: &str = "Finish or stop the answer first";

/// What serves local models, and has a tab.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Engine {
    #[default]
    Ollama,
    LlamaCpp,
}

impl Engine {
    pub const ALL: [Self; 2] = [Self::Ollama, Self::LlamaCpp];

    pub fn title(self) -> &'static str {
        match self {
            Self::Ollama => "Ollama",
            Self::LlamaCpp => "llama.cpp",
        }
    }
}

/// A download, from its start until its model is listed.
#[derive(Debug)]
pub struct Download {
    /// Tells its events from those of one that was stopped.
    id: u64,
    /// A model name, a URL or `hf:org/repo/file.gguf`.
    source: String,
    /// The model, or the file.
    pub name: String,
    pub status: String,
    pub fraction: Option<f64>,
    /// Why it ended without the model.
    pub failed: Option<String>,
    /// Whether the user saw that it failed.
    seen: bool,
    pub stopping: bool,
    task: Option<JoinHandle<()>>,
}

/// What a tab keeps until the screen closes, and its download.
#[derive(Debug, Default)]
pub struct Tab {
    /// While the tab is not the one shown: then `App::filter` is its filter.
    filter: Filter,
    pub selected: usize,
    /// Whether the user chose a row. Until then it is the model in use.
    chosen: bool,
    pub download: Option<Download>,
    /// Since when its models are being read.
    reading: Option<Instant>,
    /// What is being deleted, by [`App::model_key`].
    pub deleting: Option<String>,
}

/// State of the Models screen, of the downloads, and what a switch needs.
#[derive(Default)]
pub struct Models {
    pub active: Engine,
    ollama: Tab,
    llama_cpp: Tab,
    /// What to download, while it is typed.
    pub typing: Option<String>,

    pub installed: Vec<OllamaModel>,
    /// Whether `installed` was ever read.
    listed: bool,
    /// Why Ollama's models could not be read.
    pub error: Option<String>,
    /// What each model looked at can do, or None while it is asked.
    pub capabilities: HashMap<String, Option<Vec<String>>>,
    host: String,
    /// `[providers.ollama]`: a model switched to runs with the same settings.
    ollama_config: Option<OllamaProviderConfig>,

    pub files: Vec<LlamaCppModelSummary>,
    pub partials: Vec<Partial>,
    /// Where this run got each file from: some addresses are never written.
    sources: HashMap<String, String>,
    /// The file being loaded, and since when.
    pub loading: Option<(PathBuf, Instant)>,
    /// A loaded model that waits for the end of an answer.
    loaded: Option<(PathBuf, Arc<dyn Provider>)>,
    pub models_dir: PathBuf,
    extra_paths: Vec<PathBuf>,
    /// Ollama's directory, when `scan_ollama_models` is set.
    ollama_dir: Option<PathBuf>,
    pub(super) llama_cpp_config: Option<LlamaCppProviderConfig>,
    /// The file in use, when llama.cpp is the provider.
    pub active_file: Option<PathBuf>,
    pub hardware: Option<HardwareSummary>,
    pub detecting: bool,
    /// Downloads started so far.
    started: u64,
}

impl Models {
    pub(super) fn new() -> Self {
        Self {
            host: "http://localhost:11434".to_string(),
            models_dir: dirs::cache_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("crustly")
                .join("models"),
            ..Self::default()
        }
    }

    pub fn tab(&self, engine: Engine) -> &Tab {
        match engine {
            Engine::Ollama => &self.ollama,
            Engine::LlamaCpp => &self.llama_cpp,
        }
    }

    fn tab_mut(&mut self, engine: Engine) -> &mut Tab {
        match engine {
            Engine::Ollama => &mut self.ollama,
            Engine::LlamaCpp => &mut self.llama_cpp,
        }
    }

    /// The filter or the list of the shown tab is another one.
    pub(super) fn back_to_the_top(&mut self) {
        let tab = self.tab_mut(self.active);
        (tab.selected, tab.chosen) = (0, true);
    }

    fn running(&self) -> impl Iterator<Item = &Download> {
        let downloads = Engine::ALL.map(|engine| self.tab(engine).download.as_ref());
        downloads
            .into_iter()
            .flatten()
            .filter(|download| download.failed.is_none())
    }

    /// How many downloads quitting would stop.
    pub(super) fn downloading(&self) -> usize {
        self.running().count()
    }

    /// For the header: that a download failed, or how far the one that is the
    /// least advanced is.
    pub fn mark(&self) -> Option<String> {
        let failed = Engine::ALL.iter().any(|engine| {
            let download = self.tab(*engine).download.as_ref();
            download.is_some_and(|download| download.failed.is_some() && !download.seen)
        });
        if failed {
            return Some("↓ !".to_string());
        }
        let least = self.running().min_by(|a, b| {
            a.fraction
                .unwrap_or(0.0)
                .total_cmp(&b.fraction.unwrap_or(0.0))
        })?;
        Some(match least.fraction {
            Some(fraction) => format!("↓ {}", percent(fraction)),
            None => "↓".to_string(),
        })
    }
}

/// A row of a tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// The download of the tab, running or failed.
    Download,
    /// By its place in `installed`.
    Installed(usize),
    /// By its place in [`CURATED_MODELS`].
    Suggested(usize),
    /// By its place in `partials`.
    Partial(usize),
    /// By its place in `files`.
    File(usize),
}

/// What the background work of the screen reports.
#[derive(Debug, Clone)]
pub enum ModelsEvent {
    Installed(Result<Vec<OllamaModel>, String>),
    Capabilities(String, Result<Vec<String>, String>),
    Files(Vec<LlamaCppModelSummary>, Vec<Partial>),
    Hardware(HardwareSummary),
    Progress {
        engine: Engine,
        id: u64,
        status: String,
        fraction: Option<f64>,
    },
    /// It ended by itself. The models were read again before.
    Ended(Engine, u64, Result<(), String>),
    /// It ended because the user stopped it.
    Stopped(Engine, u64, Result<(), String>),
    Deleted(Engine, String, Result<(), String>),
    Loaded(PathBuf, Result<Handed<Arc<dyn Provider>>, String>),
}

/// `41%`: 100 % only once everything is there.
pub fn percent(fraction: f64) -> String {
    format!("{}%", (fraction.clamp(0.0, 1.0) * 100.0).floor())
}

pub fn size_text(bytes: u64) -> String {
    const MB: f64 = 1_048_576.0;
    let mb = bytes as f64 / MB;
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0)
    } else {
        format!("{mb:.1} MB")
    }
}

pub fn progress_text(done: u64, total: Option<u64>) -> String {
    match total {
        Some(total) => format!("{} of {}", size_text(done), size_text(total)),
        None => size_text(done),
    }
}

/// How far a stopped download went.
pub fn stopped_at(partial: &Partial) -> String {
    match partial.total.filter(|total| *total > 0) {
        Some(total) => percent(partial.downloaded as f64 / total as f64),
        None => size_text(partial.downloaded),
    }
}

/// `path` as the user knows it.
pub fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// `model` as the user knows it.
pub fn shown_name(model: &LlamaCppModelSummary) -> String {
    let name = model.display_name.clone();
    name.unwrap_or_else(|| file_name(&model.path))
}

/// `name` as Ollama lists it: a name without a tag means `latest`.
fn tagged(name: &str) -> String {
    let last = name.rsplit('/').next().unwrap_or(name);
    if last.contains(':') {
        name.to_string()
    } else {
        format!("{name}:latest")
    }
}

impl App {
    /// Where the Ollama of the Models screen answers.
    pub fn set_ollama_host(&mut self, host: String) {
        self.models.host = host;
    }

    /// The `[providers.ollama]` section, so that a model switched to runs with
    /// the settings of the one built at startup.
    pub fn set_ollama_config(&mut self, config: OllamaProviderConfig) {
        self.models.ollama_config = Some(config);
    }

    /// Where `.gguf` files are read and downloaded.
    pub fn set_llama_cpp_models_dir(&mut self, dir: PathBuf) {
        self.models.models_dir = dir;
    }

    /// Where `.gguf` files are read too.
    pub fn set_llama_cpp_discovery_sources(
        &mut self,
        extra_paths: Vec<PathBuf>,
        ollama_dir: Option<PathBuf>,
    ) {
        self.models.extra_paths = extra_paths;
        self.models.ollama_dir = ollama_dir;
    }

    /// The `[providers.llama_cpp]` section, for the same reason as
    /// [`Self::set_ollama_config`].
    pub fn set_llama_cpp_config(&mut self, config: LlamaCppProviderConfig) {
        if self.provider_name() == "llama-cpp" {
            self.models.active_file = Some(config.model_path.clone());
        }
        self.models.llama_cpp_config = Some(config);
    }

    /// Open the screen on a tab, or show that tab.
    pub(super) async fn open_models(&mut self, engine: Engine) -> Result<()> {
        self.switch_mode(AppMode::Models).await?;
        for tab in [&mut self.models.ollama, &mut self.models.llama_cpp] {
            tab.filter = Filter::default();
            tab.selected = 0;
            tab.chosen = false;
            if let Some(download) = &mut tab.download {
                download.seen = true;
            }
        }
        self.models.active = engine;
        self.models.typing = None;
        self.models.capabilities.clear();
        for engine in Engine::ALL {
            self.read_models(engine);
        }
        // It starts other programs: once is enough.
        if self.models.hardware.is_none() && !self.models.detecting {
            self.models.detecting = true;
            self.spawn_models(async {
                ModelsEvent::Hardware(gguf::detect_hardware_summary().await)
            });
        }
        Ok(())
    }

    /// `/model`: the tab of the model in use.
    pub(super) async fn open_models_of_provider(&mut self) -> Result<()> {
        self.open_models(match self.provider_name() {
            "llama-cpp" => Engine::LlamaCpp,
            _ => Engine::Ollama,
        })
        .await
    }

    /// `Ctrl+D`: straight to the name to download.
    pub(super) async fn open_model_download(&mut self) -> Result<()> {
        self.open_models(Engine::Ollama).await?;
        if self.models.ollama.download.is_none() {
            self.models.typing = Some(String::new());
        }
        Ok(())
    }

    fn spawn_models(&self, work: impl Future<Output = ModelsEvent> + Send + 'static) {
        let sender = self.event_sender();
        tokio::spawn(async move {
            let _ = sender.send(TuiEvent::Models(work.await));
        });
    }

    /// Reads the models of `engine`, when awaited.
    fn models_of(&self, engine: Engine) -> impl Future<Output = ModelsEvent> + Send + 'static {
        let models = &self.models;
        let host = models.host.clone();
        let dir = models.models_dir.clone();
        let (extra, ollama_dir) = (models.extra_paths.clone(), models.ollama_dir.clone());
        async move {
            match engine {
                Engine::Ollama => {
                    ModelsEvent::Installed(ollama::fetch_installed_models(host).await)
                }
                Engine::LlamaCpp => {
                    let files = gguf::list_local(dir.clone(), extra, ollama_dir).await;
                    let partials = tokio::task::spawn_blocking(move || gguf::partials(&dir)).await;
                    ModelsEvent::Files(files, partials.unwrap_or_default())
                }
            }
        }
    }

    fn read_models(&mut self, engine: Engine) {
        self.models.tab_mut(engine).reading = Some(Instant::now());
        self.spawn_models(self.models_of(engine));
    }

    /// Whether reading the models takes long enough to be said.
    pub fn reading_models(&self, engine: Engine) -> bool {
        const SHORT: Duration = Duration::from_millis(200);
        let since = self.models.tab(engine).reading;
        since.is_some_and(|since| since.elapsed() >= SHORT)
    }

    /// Whether the models of `engine` are being read.
    pub fn models_awaited(&self, engine: Engine) -> bool {
        self.models.tab(engine).reading.is_some()
    }

    /// How long the `.gguf` file has been loading.
    pub fn loading_elapsed(&self) -> Option<Duration> {
        self.models.loading.as_ref().map(|(_, at)| at.elapsed())
    }

    /// Whether the model of `row` is the one in use.
    pub fn model_in_use(&self, row: Row) -> bool {
        match row {
            Row::Installed(at) => {
                self.provider_name() == "ollama"
                    && self.provider_model() == self.models.installed[at].name
            }
            Row::File(at) => {
                self.provider_name() == "llama-cpp"
                    && self.models.active_file.as_ref() == Some(&self.models.files[at].path)
            }
            _ => false,
        }
    }

    fn filter_of(&self, engine: Engine) -> &str {
        if engine == self.models.active {
            &self.filter.query
        } else {
            &self.models.tab(engine).filter.query
        }
    }

    /// The rows of a tab its filter leaves.
    pub fn model_rows(&self, engine: Engine) -> Vec<Row> {
        let models = &self.models;
        let download = models.tab(engine).download.as_ref();
        let downloaded = download.map(|_| self.model_key(engine, Row::Download));
        let mut rows: Vec<Row> = download.map(|_| Row::Download).into_iter().collect();
        match engine {
            Engine::Ollama => {
                rows.extend((0..models.installed.len()).map(Row::Installed));
                // Nothing can be downloaded without Ollama.
                if models.listed && models.error.is_none() {
                    let absent = |name: &&str| models.installed.iter().all(|m| m.name != **name);
                    let suggested = CURATED_MODELS.iter().enumerate();
                    rows.extend(
                        suggested
                            .filter(|(_, name)| absent(name))
                            .map(|(at, _)| Row::Suggested(at)),
                    );
                }
            }
            Engine::LlamaCpp => {
                rows.extend((0..models.partials.len()).map(Row::Partial));
                rows.extend((0..models.files.len()).map(Row::File));
            }
        }
        let query = self.filter_of(engine);
        rows.retain(|row| {
            let twice = *row != Row::Download
                && downloaded.is_some()
                && Some(self.model_key(engine, *row)) == downloaded;
            !twice && self.model_holds(engine, *row, query)
        });
        rows
    }

    fn model_holds(&self, engine: Engine, row: Row, query: &str) -> bool {
        match row {
            // Its shown name, and its file's.
            Row::File(at) => {
                let model = &self.models.files[at];
                holds(query, &[&shown_name(model), &file_name(&model.path)])
            }
            _ => holds(query, &[&self.model_key(engine, row)]),
        }
    }

    /// What tells a model from another, before, during and after its download.
    pub fn model_key(&self, engine: Engine, row: Row) -> String {
        let models = &self.models;
        match row {
            Row::Download => match &models.tab(engine).download {
                Some(download) if engine == Engine::Ollama => tagged(&download.name),
                Some(download) => download.name.clone(),
                None => String::new(),
            },
            Row::Installed(at) => models.installed[at].name.clone(),
            Row::Suggested(at) => CURATED_MODELS[at].to_string(),
            Row::Partial(at) => models.partials[at].name.clone(),
            Row::File(at) => {
                let path = &models.files[at].path;
                if path.parent() == Some(models.models_dir.as_path()) {
                    file_name(path)
                } else {
                    path.to_string_lossy().into_owned()
                }
            }
        }
    }

    /// The chosen row of the shown tab.
    fn chosen_model(&self) -> Option<Row> {
        let engine = self.models.active;
        let rows = self.model_rows(engine);
        rows.get(self.models.tab(engine).selected).copied()
    }

    /// Change what a tab lists. The choice stays on the same model.
    fn change_models(&mut self, engine: Engine, change: impl FnOnce(&mut Models)) {
        let key = |app: &Self, row: &Row| app.model_key(engine, *row);
        let chosen = self.models.tab(engine).selected;
        let chosen = self
            .model_rows(engine)
            .get(chosen)
            .map(|row| key(self, row));
        change(&mut self.models);
        let rows = self.model_rows(engine);
        let place = if self.models.tab(engine).chosen {
            rows.iter().position(|row| Some(key(self, row)) == chosen)
        } else {
            let used = rows.iter().position(|row| self.model_in_use(*row));
            Some(used.unwrap_or(0))
        };
        let tab = self.models.tab_mut(engine);
        let last = rows.len().saturating_sub(1);
        tab.selected = place.unwrap_or(tab.selected.min(last));
        self.look_at_model();
    }

    /// What `Enter` and `x` do on the chosen row, for the status bar.
    pub fn model_actions(&self) -> Option<(&'static str, &'static str)> {
        let download = self.models.tab(self.models.active).download.as_ref();
        Some(match self.chosen_model()? {
            Row::Download if download.is_some_and(|d| d.failed.is_some()) => ("retry", "give up"),
            Row::Download => ("", "stop"),
            Row::Installed(_) => ("use", "delete"),
            Row::File(_) => ("load", "delete"),
            Row::Suggested(_) => ("download", ""),
            Row::Partial(_) => ("resume", "delete"),
        })
    }

    /// Ask Ollama what the chosen model can do.
    fn look_at_model(&mut self) {
        if self.mode != AppMode::Models || self.models.active != Engine::Ollama {
            return;
        }
        let Some(Row::Installed(at)) = self.chosen_model() else {
            return;
        };
        let name = self.models.installed[at].name.clone();
        if self.models.capabilities.contains_key(&name) {
            return;
        }
        self.models.capabilities.insert(name.clone(), None);
        let host = self.models.host.clone();
        self.spawn_models(async move {
            let found = ollama::capabilities(&host, &name).await;
            ModelsEvent::Capabilities(name, found)
        });
    }

    pub(super) async fn models_event(&mut self, event: ModelsEvent) -> Result<()> {
        match event {
            ModelsEvent::Installed(found) => {
                self.change_models(Engine::Ollama, |models| {
                    models.ollama.reading = None;
                    models.listed = true;
                    (models.installed, models.error) = match found {
                        Ok(found) => (found, None),
                        Err(e) => (Vec::new(), Some(e)),
                    };
                });
            }
            ModelsEvent::Capabilities(name, found) => {
                self.models.capabilities.insert(name, found.ok());
            }
            ModelsEvent::Files(files, partials) => {
                self.change_models(Engine::LlamaCpp, |models| {
                    models.llama_cpp.reading = None;
                    (models.files, models.partials) = (files, partials);
                });
            }
            ModelsEvent::Hardware(hardware) => {
                self.models.detecting = false;
                self.models.hardware = Some(hardware);
            }
            ModelsEvent::Progress {
                engine,
                id,
                status,
                fraction,
            } => {
                if let Some(download) = self.download_of(engine, id) {
                    download.status = status;
                    download.fraction = fraction.or(download.fraction);
                }
            }
            ModelsEvent::Ended(engine, id, result) => self.download_ended(engine, id, result),
            ModelsEvent::Stopped(engine, id, result) => {
                if self.download_of(engine, id).is_some() {
                    self.change_models(engine, |models| models.tab_mut(engine).download = None);
                    if let Err(e) = result {
                        self.error_message = Some(e);
                    }
                }
            }
            ModelsEvent::Deleted(engine, key, result) => {
                self.models.tab_mut(engine).deleting = None;
                match result {
                    Ok(()) => self.notify(format!("Deleted {key}")),
                    Err(e) => self.error_message = Some(format!("{key} was not deleted: {e}")),
                }
            }
            ModelsEvent::Loaded(path, result) => {
                self.models.loading = None;
                match result.map(|loaded| loaded.take()) {
                    Ok(Some(provider)) => {
                        self.models.loaded = Some((path, provider));
                        self.use_loaded_model().await;
                    }
                    Ok(None) => {}
                    Err(e) => {
                        let says = format!("{} was not loaded: {e}", file_name(&path));
                        self.error_message = Some(says);
                    }
                }
            }
        }
        Ok(())
    }

    fn download_of(&mut self, engine: Engine, id: u64) -> Option<&mut Download> {
        let download = self.models.tab_mut(engine).download.as_mut();
        download.filter(|download| download.id == id)
    }

    /// Whatever the screen, it stays (AT-46).
    fn download_ended(&mut self, engine: Engine, id: u64, result: Result<(), String>) {
        let shown = self.mode == AppMode::Models;
        let Some(download) = self.download_of(engine, id) else {
            return;
        };
        let name = download.name.clone();
        if download.stopping {
            // `Stopped` comes, and says what remains.
            return;
        }
        match result {
            Ok(()) => {
                self.change_models(engine, |models| models.tab_mut(engine).download = None);
                self.models.sources.remove(&name);
                self.notify(format!("Downloaded {name}"));
            }
            Err(e) => {
                download.failed = Some(e);
                download.seen = shown;
                download.task = None;
                self.notify(format!("{name} was not downloaded"));
            }
        }
        // There is nothing left to stop.
        let asks = self.confirm.as_ref().map(|confirm| &confirm.action);
        if matches!(asks, Some(Confirmed::StopDownload { engine: of, .. }) if *of == engine) {
            self.confirm = None;
        }
    }

    pub(super) async fn handle_models_key(&mut self, event: KeyEvent) -> Result<()> {
        if let Some(typed) = &mut self.models.typing {
            match event.code {
                KeyCode::Enter => {
                    let source = typed.trim().to_string();
                    if !source.is_empty() {
                        self.download(self.models.active, source);
                    }
                }
                KeyCode::Esc => self.models.typing = None,
                _ => edit(typed, &event),
            }
            return Ok(());
        }
        if self.filter_key(&event) {
            self.look_at_model();
            return Ok(());
        }
        let engine = self.models.active;
        let len = self.model_rows(engine).len();
        if let Some(to) = moved(&event, self.models.tab(engine).selected, len) {
            let tab = self.models.tab_mut(engine);
            (tab.selected, tab.chosen) = (to, true);
            self.look_at_model();
        } else if keymap::ENGINE.pressed(&event) {
            let to = match engine {
                Engine::Ollama => Engine::LlamaCpp,
                Engine::LlamaCpp => Engine::Ollama,
            };
            self.models.tab_mut(engine).filter = std::mem::take(&mut self.filter);
            self.filter = std::mem::take(&mut self.models.tab_mut(to).filter);
            self.models.active = to;
            self.look_at_model();
        } else if keymap::BACK.pressed(&event) {
            if self.models.downloading() > 0 {
                self.notify("Download continues in the background");
            }
            self.switch_mode(AppMode::Chat).await?;
        } else if keymap::DOWNLOAD.pressed(&event) {
            self.models.typing = Some(String::new());
        } else if keymap::REFRESH.pressed(&event) {
            self.models.capabilities.clear();
            self.read_models(engine);
        } else if let Some(row) = self.chosen_model() {
            if keymap::OPEN.pressed(&event) {
                self.use_model(engine, row).await?;
            } else if keymap::REMOVE_MODEL.pressed(&event) {
                self.ask_to_remove(engine, row);
            }
        }
        Ok(())
    }

    /// `Enter` on a row.
    async fn use_model(&mut self, engine: Engine, row: Row) -> Result<()> {
        if self.is_being_deleted(engine, &self.model_key(engine, row)) {
            return Ok(());
        }
        match row {
            Row::Download => {
                let download = self.models.tab_mut(engine).download.take();
                match download {
                    Some(download) if download.failed.is_some() => {
                        self.download(engine, download.source);
                    }
                    // It goes on.
                    download => self.models.tab_mut(engine).download = download,
                }
            }
            Row::Suggested(at) => self.download(engine, CURATED_MODELS[at].to_string()),
            Row::Partial(at) => {
                let partial = &self.models.partials[at];
                let known = self.models.sources.get(&partial.name);
                match partial.source.as_ref().or(known).cloned() {
                    Some(source) => self.download(engine, source),
                    None => self.notify("Its address was not saved: n downloads it again"),
                }
            }
            Row::Installed(at) => {
                let name = self.models.installed[at].name.clone();
                self.use_ollama_model(name).await?;
            }
            Row::File(at) => {
                let model = &self.models.files[at];
                let path = model.path.clone();
                if gguf::wont_fit(model, self.models.hardware.as_ref()) {
                    let needs = size_text(model.estimated_memory_bytes.unwrap_or_default());
                    let question = format!("Load {}?", shown_name(model));
                    if !self.can_switch() {
                        return Ok(());
                    }
                    self.confirm = Some(Confirm {
                        no: "cancel",
                        ..Confirm::new(
                            question,
                            format!("It needs about {needs}, more than this machine has free."),
                            "load",
                            Confirmed::LoadGguf(path),
                        )
                    });
                } else {
                    self.load_gguf(path);
                }
            }
        }
        Ok(())
    }

    /// Whether `key` is on its way out. Says so if it is.
    fn is_being_deleted(&mut self, engine: Engine, key: &str) -> bool {
        let deleting = self.models.tab(engine).deleting.as_deref() == Some(key);
        if deleting {
            self.notify(format!("{key} is being deleted"));
        }
        deleting
    }

    /// Whether nothing uses the model or the tools now. Says so if not.
    pub(super) fn can_switch(&mut self) -> bool {
        if let Some((path, _)) = &self.models.loading {
            let says = format!("Wait until {} is loaded", file_name(path));
            self.notify(says);
            return false;
        }
        if !self.is_idle() {
            self.notify(BUSY);
            return false;
        }
        true
    }

    /// Whether no answer is in progress, in any session.
    pub(super) fn is_idle(&self) -> bool {
        !self.is_processing && self.runs.is_empty() && self.approvals.is_empty()
    }

    async fn use_ollama_model(&mut self, name: String) -> Result<()> {
        if !self.can_switch() {
            return Ok(());
        }
        let models = &self.models;
        let config = models.ollama_config.as_ref();
        match ollama::build_ollama_provider(&models.host, &name, config) {
            Ok(provider) => {
                if self.use_provider(provider, &name, "ollama").await {
                    self.switch_mode(AppMode::Chat).await?;
                } else {
                    self.notify(BUSY);
                }
            }
            Err(e) => self.error_message = Some(e),
        }
        Ok(())
    }

    /// Load `path` in the background. The model in use stays until it is
    /// loaded, and if it cannot be.
    pub(super) fn load_gguf(&mut self, path: PathBuf) {
        if !self.can_switch() {
            return;
        }
        self.models.loading = Some((path.clone(), Instant::now()));
        let config = self.models.llama_cpp_config.clone();
        self.spawn_models(async move {
            let file = path.clone();
            // Reading the whole file blocks.
            let load = tokio::task::spawn_blocking(move || {
                gguf::build_llama_cpp_provider(file, config.as_ref())
            });
            let loaded = load.await.unwrap_or_else(|e| Err(e.to_string()));
            ModelsEvent::Loaded(path, loaded.map(Handed::new))
        });
    }

    /// Switch to the model that was loaded, once no answer uses the other.
    pub(super) async fn use_loaded_model(&mut self) {
        if !self.is_idle() {
            return;
        }
        let Some((path, provider)) = self.models.loaded.take() else {
            return;
        };
        let name = file_name(&path);
        if !self
            .use_provider(provider.clone(), &name, "llama-cpp")
            .await
        {
            self.models.loaded = Some((path, provider));
            return;
        }
        if let Some(config) = &mut self.models.llama_cpp_config {
            config.model_path.clone_from(&path);
        }
        self.models.active_file = Some(path);
        self.refresh_model_details();
    }

    /// Answer with `provider` from now on, everything else unchanged. False
    /// when the agent is in use.
    async fn use_provider(
        &mut self,
        provider: Arc<dyn Provider>,
        model: &str,
        engine: &str,
    ) -> bool {
        let Some(service) = Arc::get_mut(&mut self.agent_service) else {
            return false;
        };
        service.set_provider(provider);
        self.refresh_context_usage();
        self.announce_earlier_images();
        // The header and the messages name the session's model.
        if let Some(session) = &mut self.current_session {
            session.model = Some(model.to_string());
            session.provider = Some(engine.to_string());
            if let Err(e) = self.session_service.update_session(session).await {
                tracing::warn!("Failed to update the session after a model switch: {e}");
            }
        }
        self.say(format!("✓ Switched to {model}."));
        self.notify(format!("Switched to {model}"));
        true
    }

    /// Download `source`, unless something is in the way.
    fn download(&mut self, engine: Engine, source: String) {
        let running = self.models.tab(engine).download.as_ref();
        if let Some(running) = running.filter(|download| download.failed.is_none()) {
            let says = format!("One at a time: {} is downloading", running.name);
            self.notify(says);
            return;
        }
        let name = match engine {
            Engine::Ollama => source.clone(),
            Engine::LlamaCpp => match gguf::file_name(&source) {
                Ok(name) => name,
                Err(e) => return self.notify(e),
            },
        };
        if self.is_being_deleted(engine, &name) {
            return;
        }
        if engine == Engine::LlamaCpp {
            let dir = &self.models.models_dir;
            if self.models.files.iter().any(|m| m.path == dir.join(&name)) {
                return self.notify(format!("{name} is already here"));
            }
            if let Some(partial) = gguf::partial(dir, &name) {
                let known = self.models.sources.get(&name);
                let same =
                    gguf::comes_from(dir, &name, &source).or(known.map(|known| *known == source));
                if same != Some(true) {
                    let from = match same {
                        Some(_) => "comes from another address",
                        None => "comes from an address that was not saved",
                    };
                    let there = stopped_at(&partial);
                    self.confirm = Some(Confirm::new(
                        format!("Start {name} again?"),
                        format!("What is there ({there}) {from}. It will be deleted."),
                        "replace",
                        Confirmed::ReplacePartial(name, source),
                    ));
                    return;
                }
            }
        }
        self.start_download(engine, name, source);
    }

    /// `y`: download from `source` what was begun from elsewhere.
    pub(super) fn replace_partial(&mut self, name: String, source: String) {
        match gguf::delete_partial(&self.models.models_dir, &name) {
            Ok(()) => self.start_download(Engine::LlamaCpp, name, source),
            Err(e) => self.error_message = Some(e),
        }
    }

    fn start_download(&mut self, engine: Engine, name: String, source: String) {
        self.models.started += 1;
        let id = self.models.started;
        if engine == Engine::LlamaCpp {
            let sources = &mut self.models.sources;
            sources.insert(name.clone(), source.clone());
        }

        let events = self.event_sender();
        let send = move |event| {
            let _ = events.send(TuiEvent::Models(event));
        };
        let progress = send.clone();
        let progress = move |status, fraction| {
            progress(ModelsEvent::Progress {
                engine,
                id,
                status,
                fraction,
            });
        };
        let (host, dir) = (self.models.host.clone(), self.models.models_dir.clone());
        let (from, read) = (source.clone(), self.models_of(engine));
        let task = tokio::spawn(async move {
            let result = match engine {
                Engine::Ollama => ollama::pull(&host, &from, progress).await,
                Engine::LlamaCpp => {
                    let told = |done, total: Option<u64>| {
                        let total = total.filter(|total| *total > 0);
                        let fraction = total.map(|total| done as f64 / total as f64);
                        progress(progress_text(done, total), fraction);
                    };
                    gguf::download(&from, &dir, told).await
                }
            };
            // The model is listed before its download goes.
            send(read.await);
            send(ModelsEvent::Ended(engine, id, result));
        });

        // It is chosen, whatever the filter was.
        if engine == self.models.active {
            self.filter = Filter::default();
        }
        self.models.typing = None;
        let tab = self.models.tab_mut(engine);
        tab.filter = Filter::default();
        (tab.selected, tab.chosen) = (0, true);
        tab.download = Some(Download {
            id,
            source,
            name,
            status: "starting".to_string(),
            fraction: None,
            failed: None,
            seen: true,
            stopping: false,
            task: Some(task),
        });
    }

    /// `x` on a row: never without a question.
    fn ask_to_remove(&mut self, engine: Engine, row: Row) {
        let key = self.model_key(engine, row);
        if self.models.tab(engine).deleting.is_some() {
            return;
        }
        if let Row::File(at) = row {
            let path = &self.models.files[at].path;
            let loading = self.models.loading.as_ref().map(|(path, _)| path);
            let loaded = self.models.loaded.as_ref().map(|(path, _)| path);
            if loading.or(loaded) == Some(path) {
                self.notify(format!("{key} is about to be used"));
                return;
            }
        }
        let used = if self.model_in_use(row) {
            "It is the model in use. "
        } else {
            ""
        };
        let again = format!("{used}It can be downloaded again.");
        self.confirm = match row {
            Row::Suggested(_) => None,
            Row::Download => {
                let Some(download) = &self.models.tab(engine).download else {
                    return;
                };
                if download.stopping {
                    return;
                }
                if download.failed.is_some() {
                    return self.give_up_download(engine, key);
                }
                let id = download.id;
                let stop = |delete| Confirmed::StopDownload { engine, id, delete };
                let question = format!("Stop downloading {}?", download.name);
                Some(match engine {
                    Engine::Ollama => Confirm {
                        no: "continue",
                        ..Confirm::new(
                            question,
                            "Ollama decides what it keeps of it.",
                            "stop",
                            stop(false),
                        )
                    },
                    Engine::LlamaCpp => Confirm {
                        no: "continue",
                        keep: Some(("stop and keep", stop(false))),
                        ..Confirm::new(
                            question,
                            "What is kept can be resumed later.",
                            "stop and delete",
                            stop(true),
                        )
                    },
                })
            }
            Row::Installed(_) => Some(Confirm::new(
                format!("Delete the model {key}?"),
                again,
                "delete",
                Confirmed::DeleteOllamaModel(key),
            )),
            Row::Partial(at) => {
                let there = stopped_at(&self.models.partials[at]);
                Some(Confirm::new(
                    format!("Delete what is there of {key}?"),
                    format!("It was stopped at {there}, and would start again from nothing."),
                    "delete",
                    Confirmed::DeletePartial(key),
                ))
            }
            Row::File(at) => {
                let model = &self.models.files[at];
                Some(Confirm::new(
                    format!("Delete the file {}?", file_name(&model.path)),
                    again,
                    "delete",
                    Confirmed::DeleteGguf(model.path.clone()),
                ))
            }
        };
    }

    /// `x` on a download that failed: it goes, and what it left is asked for.
    fn give_up_download(&mut self, engine: Engine, name: String) {
        self.change_models(engine, |models| models.tab_mut(engine).download = None);
        let left = self.models.partials.iter().position(|p| p.name == name);
        if let Some(at) = left.filter(|_| engine == Engine::LlamaCpp) {
            self.ask_to_remove(engine, Row::Partial(at));
        }
    }

    /// Stop a download, and `delete` what is there of it.
    pub(super) fn stop_download(&mut self, engine: Engine, id: u64, delete: bool) {
        let read = self.models_of(engine);
        let dir = self.models.models_dir.clone();
        let Some(download) = self.download_of(engine, id).filter(|d| !d.stopping) else {
            return;
        };
        let Some(task) = download.task.take() else {
            return;
        };
        download.stopping = true;
        let name = download.name.clone();
        let events = self.event_sender();
        tokio::spawn(async move {
            task.abort();
            // Nothing writes to the file any more.
            let _ = task.await;
            let result = if delete {
                delete_stopped(dir, name).await
            } else {
                Ok(())
            };
            let _ = events.send(TuiEvent::Models(read.await));
            let _ = events.send(TuiEvent::Models(ModelsEvent::Stopped(engine, id, result)));
        });
    }

    pub(super) fn delete_ollama_model(&mut self, name: String) {
        let host = self.models.host.clone();
        let model = name.clone();
        self.delete_model(Engine::Ollama, name, async move {
            ollama::delete(&host, &model).await
        });
    }

    pub(super) fn delete_gguf(&mut self, path: PathBuf) {
        let models = &self.models;
        let at = models.files.iter().position(|model| model.path == path);
        let Some(at) = at else {
            return;
        };
        let key = self.model_key(Engine::LlamaCpp, Row::File(at));
        self.delete_model(Engine::LlamaCpp, key, blocking(move || gguf::delete(&path)));
    }

    pub(super) fn delete_partial(&mut self, name: String) {
        let dir = self.models.models_dir.clone();
        let file = name.clone();
        let delete = blocking(move || gguf::delete_partial(&dir, &file));
        self.delete_model(Engine::LlamaCpp, name, delete);
    }

    fn delete_model(
        &mut self,
        engine: Engine,
        key: String,
        delete: impl Future<Output = Result<(), String>> + Send + 'static,
    ) {
        self.models.tab_mut(engine).deleting = Some(key.clone());
        let read = self.models_of(engine);
        let events = self.event_sender();
        tokio::spawn(async move {
            let result = delete.await;
            let _ = events.send(TuiEvent::Models(read.await));
            let _ = events.send(TuiEvent::Models(ModelsEvent::Deleted(engine, key, result)));
        });
    }
}

async fn blocking(
    work: impl FnOnce() -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    let done = tokio::task::spawn_blocking(work).await;
    done.unwrap_or_else(|e| Err(e.to_string()))
}

/// Delete what a stopped download left. The last write of it can still be
/// ending, and Windows deletes no file that is open.
async fn delete_stopped(dir: PathBuf, name: String) -> Result<(), String> {
    let mut result = Ok(());
    for _ in 0..10 {
        let (dir, name) = (dir.clone(), name.clone());
        result = blocking(move || gguf::delete_partial(&dir, &name)).await;
        if result.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    result
}

#[cfg(test)]
mod tests;
