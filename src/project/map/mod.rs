//! The repo map: a ranked outline of the code (spec §8).

pub mod rank;
pub mod render;

use super::index::Index;
use super::inventory::{file_name, InventoryOptions};
use super::{ProjectError, StopSignal};
use rank::{Graph, MapFile, SymbolRef};
use render::Header;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// One `focus` value as [`MapRequest`] wants it: a path that exists, from
/// `here`, becomes relative to `root`; anything else is a name. A path out
/// of the project is an error.
pub fn focus_item(root: &Path, here: &Path, item: &str) -> Result<String, String> {
    let item = item.trim();
    let looks_like_path = item.contains(['/', '\\']) || Path::new(item).is_absolute();
    for base in [here, root] {
        let path = base.join(item);
        if item.is_empty() || !path.exists() {
            continue;
        }
        let real = std::fs::canonicalize(&path).map_err(|e| format!("{item}: {e}"))?;
        let root = std::fs::canonicalize(root).map_err(|e| e.to_string())?;
        return match real.strip_prefix(&root) {
            Ok(relative) => Ok(relative
                .components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/")),
            // `..` or a link; also what tells nothing of an outside file.
            Err(_) => Err(format!("{item} is outside the project")),
        };
    }
    if looks_like_path {
        crate::llm::tools::sandbox::check_path(item, root)
            .map_err(|_| format!("{item} is outside the project"))?;
    }
    Ok(item.to_string())
}

/// Largest budget a caller may ask for.
pub const MAX_BUDGET: u32 = 4096;

/// Tokens for a focus map on a model with `window` tokens (§8.5).
pub fn focus_budget(window: u32) -> u32 {
    match window {
        0..=16_383 => 512,
        16_384..=65_535 => window / 32,
        _ => 2048,
    }
}

/// Tokens for the base map, or `None` when the window is too small for one.
pub fn base_budget(window: u32) -> Option<u32> {
    (window >= 16_384).then(|| focus_budget(window))
}

/// What to rank around.
#[derive(Debug, Clone, Default)]
pub struct MapRequest {
    pub budget: u32,
    /// Paths or symbol names given explicitly.
    pub focus: Vec<String>,
    /// Paths and weights from the session (files edited or read).
    pub session: Vec<(String, f64)>,
    pub include_tests: bool,
    pub explain: bool,
    /// Ignore the index.
    pub refresh: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct MapSymbol {
    pub path: String,
    pub line: u32,
    pub kind: &'static str,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    pub signature: String,
    pub rank: f64,
    /// Files that contribute most, with `explain`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub referrers: Vec<(String, f64)>,
}

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct MapOutput {
    #[serde(skip)]
    pub text: String,
    pub generation: String,
    pub budget: u32,
    pub tokens: u32,
    pub files_shown: usize,
    pub total_files: usize,
    pub total_symbols: usize,
    pub notes: Vec<String>,
    pub symbols: Vec<MapSymbol>,
    pub truncated: Vec<String>,
}

impl MapOutput {
    /// The ranking, one symbol per line with what ranked it.
    pub fn explanation(&self) -> String {
        let mut out = String::new();
        for (i, s) in self.symbols.iter().enumerate() {
            let owner = s.owner.as_ref().map(|o| format!("{o}::"));
            out.push_str(&format!(
                "{:>4}. {:.6}  {}{}  {}:{}\n",
                i + 1,
                s.rank,
                owner.unwrap_or_default(),
                s.name,
                s.path,
                s.line
            ));
            for (path, share) in &s.referrers {
                out.push_str(&format!("        {share:.6}  from {path}\n"));
            }
        }
        out
    }
}

/// The map of one repository: its index and the graph of the current
/// generation. Shared by the tool, `/map`, the CLI and the base map.
pub struct MapService {
    root: PathBuf,
    options: InventoryOptions,
    state: tokio::sync::Mutex<State>,
}

#[derive(Default)]
struct State {
    index: Option<Index>,
    graph: Option<(String, Arc<Graph>)>,
}

impl MapService {
    pub fn new(root: PathBuf, options: InventoryOptions) -> Self {
        Self {
            root,
            options,
            state: Default::default(),
        }
    }

    /// The service for `root`, shared by the whole process.
    pub fn shared(root: &Path, options: &InventoryOptions) -> Arc<Self> {
        static SERVICES: OnceLock<Mutex<HashMap<PathBuf, Arc<MapService>>>> = OnceLock::new();
        let mut services = SERVICES
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        services
            .entry(root.to_path_buf())
            .or_insert_with(|| Arc::new(Self::new(root.to_path_buf(), options.clone())))
            .clone()
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Bring the index up to date with the files on disk, including edits
    /// made outside Crustly, and return the graph and its generation.
    pub async fn graph(
        &self,
        refresh: bool,
        stop: &StopSignal,
    ) -> Result<(String, Arc<Graph>, Vec<String>), ProjectError> {
        let mut state = self.state.lock().await;
        if refresh || state.index.is_none() {
            state.index = Some(Index::open(&self.root, refresh).await);
            state.graph = None;
        }
        let State {
            index,
            graph: cached,
        } = &mut *state;
        let index = index.as_mut().expect("just opened");
        let generation = index.refresh(&self.options, stop).await?;
        let truncated = index.truncated().to_vec();
        if let Some((current, graph)) = &*cached {
            if *current == generation {
                return Ok((generation, graph.clone(), truncated));
            }
        }
        let files: Vec<MapFile> = index.map_files();
        let graph = tokio::task::spawn_blocking(move || Arc::new(Graph::build(files)))
            .await
            .map_err(|e| ProjectError::Discovery(format!("map: {e}")))?;
        *cached = Some((generation.clone(), graph.clone()));
        Ok((generation, graph, truncated))
    }

    /// Paths of files in languages without a grammar.
    async fn plain_paths(&self) -> Vec<String> {
        let state = self.state.lock().await;
        state
            .index
            .as_ref()
            .map(|i| i.plain_paths().to_vec())
            .unwrap_or_default()
    }

    /// A model answer kept from an earlier run with this exact input.
    pub async fn annotation(&self, input_hash: &[u8]) -> Option<String> {
        let state = self.state.lock().await;
        state.index.as_ref()?.annotation(input_hash).await
    }

    pub async fn keep_annotation(&self, input_hash: &[u8], response: &str) {
        if let Some(index) = &self.state.lock().await.index {
            index.keep_annotation(input_hash, response).await;
        }
    }

    pub async fn map(
        &self,
        request: &MapRequest,
        stop: &StopSignal,
    ) -> Result<MapOutput, ProjectError> {
        let started = std::time::Instant::now();
        let (generation, graph, truncated) = self.graph(request.refresh, stop).await?;
        let plain = self.plain_paths().await;
        let request = request.clone();
        let output = tokio::task::spawn_blocking(move || {
            compose(&graph, &generation, &plain, &request, truncated)
        })
        .await
        .map_err(|e| ProjectError::Discovery(format!("map: {e}")))?;
        tracing::debug!(
            elapsed_ms = started.elapsed().as_millis() as u64,
            symbols = output.symbols.len(),
            tokens = output.tokens,
            "repo map"
        );
        Ok(output)
    }
}

/// Rank around the request's focus and render.
fn compose(
    graph: &Graph,
    generation: &str,
    plain: &[String],
    request: &MapRequest,
    truncated: Vec<String>,
) -> MapOutput {
    let focus = resolve_focus(graph, plain, request);
    let ranking = graph.rank(&focus.files);
    let mut ordered = graph.ordered(&ranking, request.include_tests);
    if !focus.symbols.is_empty() {
        // What was named comes first, then what ranks around it.
        let (named, rest): (Vec<_>, Vec<_>) = ordered
            .into_iter()
            .partition(|(at, _)| focus.symbols.contains(at));
        ordered = named;
        ordered.extend(rest);
    }
    // With nothing to outline, the paths are all there is to show.
    let nothing = ordered.is_empty() && focus.plain.is_empty();
    let plain_paths = if nothing { plain } else { &focus.plain };
    let header = Header {
        generation: &generation[..8.min(generation.len())],
        total_files: graph.files.len(),
        total_symbols: graph.symbol_count(request.include_tests),
        notes: &focus.notes,
        plain_paths,
    };
    let rendered = render::render(graph, &ordered, &header, request.budget);
    let symbols = rendered
        .shown
        .iter()
        .map(|&at| {
            let s = graph.symbol(at);
            MapSymbol {
                path: graph.files[at.file].path.clone(),
                line: s.line,
                kind: s.kind.as_str(),
                name: s.name.clone(),
                owner: s.owner.clone(),
                signature: s.signature.clone(),
                rank: ranking.symbols.get(&at).copied().unwrap_or(0.0),
                referrers: if request.explain {
                    graph
                        .referrers(&ranking, at, 3)
                        .into_iter()
                        .map(|(path, share)| (path.to_string(), share))
                        .collect()
                } else {
                    Vec::new()
                },
            }
        })
        .filter(|s| crate::memory::secret_scan::scan(&s.signature).is_none())
        .collect();
    MapOutput {
        tokens: crate::llm::agent::context::token_count(&rendered.text),
        text: rendered.text,
        generation: generation.to_string(),
        budget: request.budget,
        files_shown: rendered.files_shown,
        total_files: header.total_files,
        total_symbols: header.total_symbols,
        notes: focus.notes.clone(),
        symbols,
        truncated,
    }
}

#[derive(Default)]
struct Focus {
    files: BTreeMap<usize, f64>,
    symbols: Vec<SymbolRef>,
    plain: Vec<String>,
    notes: Vec<String>,
}

const EXPLICIT_PATH: f64 = 1.0;
const NAMED_SYMBOL: f64 = 0.8;

/// Turn paths and names into file weights: the highest applicable weight
/// per file.
fn resolve_focus(graph: &Graph, plain: &[String], request: &MapRequest) -> Focus {
    let mut focus = Focus::default();
    let raise = |files: &mut BTreeMap<usize, f64>, file: usize, weight: f64| {
        let current = files.entry(file).or_insert(0.0);
        *current = current.max(weight);
    };
    let mut asked = false;
    for item in &request.focus {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        asked = true;
        let path = item.replace('\\', "/");
        let path = path.trim_start_matches("./").trim_end_matches('/');
        // The root itself: everything.
        if path.is_empty() || path == "." {
            asked = false;
            continue;
        }
        let prefix = format!("{path}/");
        let suffix = format!("/{path}");
        let mut found = false;
        for (i, file) in graph.files.iter().enumerate() {
            // `memory/recall.rs` is enough for `src/memory/recall.rs`.
            let is_end = path.contains('/') && file.path.ends_with(&suffix);
            if file.path == path || file.path.starts_with(&prefix) || is_end {
                raise(&mut focus.files, i, EXPLICIT_PATH);
                found = true;
            }
        }
        for file in plain
            .iter()
            .filter(|f| *f == path || f.starts_with(&prefix))
            .take(50)
        {
            focus.plain.push(file.clone());
            found = true;
        }
        if found {
            continue;
        }
        // `Type::method`, `Type.method`, `Type` or `method`.
        let name = item.replace('.', "::");
        let (owner, name) = match name.rsplit_once("::") {
            Some((owner, name)) => (owner.rsplit("::").next(), name),
            None => (None, name.as_str()),
        };
        let name = name.trim_end_matches("()");
        for (i, file) in graph.files.iter().enumerate() {
            for (j, s) in file.symbols.symbols.iter().enumerate() {
                let owned = owner.is_none() || owner == s.owner.as_deref();
                if s.name == name && owned && (request.include_tests || !s.in_test) {
                    raise(&mut focus.files, i, NAMED_SYMBOL);
                    focus.symbols.push(SymbolRef { file: i, symbol: j });
                    found = true;
                }
            }
        }
        if !found {
            let close = closest(graph, item);
            focus.notes.push(if close.is_empty() {
                format!("Not found: {item}.")
            } else {
                format!("Not found: {item}. Closest: {}.", close.join(", "))
            });
        }
    }
    for (path, weight) in &request.session {
        if let Ok(i) = graph
            .files
            .binary_search_by(|f| f.path.as_str().cmp(path.as_str()))
        {
            raise(&mut focus.files, i, *weight);
        }
    }
    if asked && focus.files.is_empty() && focus.plain.is_empty() {
        focus
            .notes
            .push("Nothing matched the focus: this is the general ranking.".to_string());
    }
    focus
}

/// The names and paths most like `wanted`.
fn closest(graph: &Graph, wanted: &str) -> Vec<String> {
    let wanted_lower = file_name(wanted).to_lowercase();
    let wanted_lower = wanted_lower.rsplit("::").next().unwrap_or_default();
    let mut scored: Vec<(usize, &str)> = Vec::new();
    let consider = |shown: &str| -> Option<usize> {
        let name = file_name(shown).to_lowercase();
        let distance = edit_distance(wanted_lower, &name, wanted_lower.len() / 3 + 1);
        let contains = wanted_lower.len() >= 3 && name.contains(wanted_lower);
        distance.or(contains.then_some(wanted_lower.len()))
    };
    for file in &graph.files {
        if let Some(d) = consider(&file.path) {
            scored.push((d, &file.path));
        }
        for s in file.symbols.symbols.iter().filter(|s| !s.in_test) {
            if let Some(d) = consider(&s.name) {
                scored.push((d, &s.name));
            }
        }
    }
    scored.sort();
    scored.dedup();
    scored
        .into_iter()
        .take(3)
        .map(|(_, n)| n.to_string())
        .collect()
}

/// Levenshtein distance, or `None` above `limit`.
fn edit_distance(a: &str, b: &str, limit: usize) -> Option<usize> {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > limit {
        return None;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut diagonal = row[0];
        row[0] = i;
        for j in 1..=b.len() {
            let substitute = diagonal + usize::from(a[i - 1] != b[j - 1]);
            diagonal = row[j];
            row[j] = substitute.min(row[j] + 1).min(row[j - 1] + 1);
        }
    }
    (row[b.len()] <= limit).then_some(row[b.len()])
}
