//! `/init` (spec §7): what is there, what was found, what the user decides,
//! and the files that follow. Reviewing is up to the caller (CLI or TUI);
//! this module holds the rules they share.

use super::block::{self, Block};
use super::discovery::{self, Alternative, Discovered};
use super::inventory::{join, InventoryOptions};
use super::manifest::tasks;
use super::map::rank::Graph;
use super::map::MapService;
use super::profile::{Derived, Evidence, Finding, Profile, Role, SourceRef, Stated};
use super::text_filter::{command_line, plain_sentence};
use super::write::{self, Change};
use super::{sha256_hex, ProjectError, StopSignal};
use crate::llm::agent::context::token_count;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub const PROFILE_PATH: &str = ".crustly/project.json";
const IGNORE_PATH: &str = ".crustly/.gitignore";
const AGENTS: &str = "AGENTS.md";
const CLAUDE: &str = "CLAUDE.md";

/// Categories discovery produces. Findings of others, from a newer Crustly,
/// are kept as they are.
const CATEGORIES: &[&str] = &[
    "project",
    "language",
    "toolchain",
    "build_system",
    "package_manager",
    "framework",
    "source_root",
    "test_root",
    "doc_root",
    "entry_point",
    "command",
    "component",
    "convention",
];

pub fn is_known_category(category: &str) -> bool {
    CATEGORIES.contains(&category)
}

/// What a run may do and write.
#[derive(Debug, Clone)]
pub struct InitConfig {
    pub agents_md: bool,
    pub project_json: bool,
    pub block_max_tokens: u32,
    pub inventory: InventoryOptions,
    /// Options of the repo map, or `None` when it is turned off.
    pub map: Option<InventoryOptions>,
    /// Ask for all descriptions again and ignore the index.
    pub refresh: bool,
}

impl Default for InitConfig {
    fn default() -> Self {
        Self {
            agents_md: true,
            project_json: true,
            block_max_tokens: 800,
            inventory: InventoryOptions::default(),
            map: Some(InventoryOptions::default()),
            refresh: false,
        }
    }
}

/// An instruction file that has or may get a block.
#[derive(Debug, Clone)]
pub struct NotesFile {
    pub path: String,
    pub bytes: Option<Vec<u8>>,
    pub block: Option<Block>,
}

impl NotesFile {
    fn text(&self) -> &str {
        // Checked in `read`.
        self.bytes
            .as_deref()
            .and_then(|b| std::str::from_utf8(b).ok())
            .unwrap_or_default()
    }
}

/// Stage 2: the artifacts as they are.
#[derive(Debug, Clone)]
pub struct Existing {
    pub profile: Option<Profile>,
    profile_bytes: Option<Vec<u8>>,
    ignore_bytes: Option<Vec<u8>>,
    /// By sub-project; `.` is always there.
    pub notes: BTreeMap<String, NotesFile>,
    /// `CLAUDE.md` exists and `AGENTS.md` does not.
    pub claude_only: bool,
}

fn read_notes(root: &Path, path: &str) -> Result<NotesFile, ProjectError> {
    let bytes = write::read_target(root, path)?;
    let block = match &bytes {
        Some(bytes) => {
            let text = std::str::from_utf8(bytes).map_err(|_| ProjectError::Markers {
                file: path.to_string(),
                reason: "the file is not UTF-8".to_string(),
            })?;
            block::find(path, text)?
        }
        None => None,
    };
    Ok(NotesFile {
        path: path.to_string(),
        bytes,
        block,
    })
}

/// [`read_notes`] for a file that is not a target yet: `None` when it cannot
/// be used (a link out of the project, not UTF-8). Damaged markers are still
/// an error: they say that Crustly wrote there.
fn read_optional_notes(root: &Path, path: &str) -> Result<Option<NotesFile>, ProjectError> {
    let readable = match write::read_target(root, path) {
        Ok(bytes) => bytes.is_none_or(|b| std::str::from_utf8(&b).is_ok()),
        Err(err) => {
            tracing::debug!("{path} is left out: {err}");
            false
        }
    };
    readable.then(|| read_notes(root, path)).transpose()
}

impl Existing {
    pub fn read(root: &Path) -> Result<Self, ProjectError> {
        let profile_bytes = write::read_target(root, PROFILE_PATH)?;
        let profile = match &profile_bytes {
            Some(bytes) => Some(Profile::parse(&String::from_utf8_lossy(bytes))?),
            None => None,
        };
        let mut main = read_notes(root, AGENTS)?;
        let mut claude_only = false;
        if main.block.is_none() && root.join(CLAUDE).is_file() {
            // Where an earlier run was told to write.
            match read_optional_notes(root, CLAUDE)? {
                Some(claude) if claude.block.is_some() => main = claude,
                Some(_) => claude_only = main.bytes.is_none(),
                None => {}
            }
        }
        Ok(Self {
            profile,
            profile_bytes,
            ignore_bytes: write::read_target(root, IGNORE_PATH)?,
            notes: BTreeMap::from([(".".to_string(), main)]),
            claude_only,
        })
    }

    /// Read the nested files of `profile`'s sub-projects.
    pub fn read_nested(&mut self, root: &Path, profile: &Profile) -> Result<(), ProjectError> {
        for project in profile.projects.iter().filter(|p| p.path != ".") {
            if root.join(&project.path).is_dir() {
                let path = join(&project.path, AGENTS);
                if let Some(notes) = read_optional_notes(root, &path)? {
                    self.notes.insert(project.path.clone(), notes);
                }
            }
        }
        Ok(())
    }

    /// Put the root block in `CLAUDE.md` instead of a new `AGENTS.md`.
    pub fn use_claude_md(&mut self, root: &Path) -> Result<(), ProjectError> {
        let claude = read_notes(root, CLAUDE)?;
        self.notes.insert(".".to_string(), claude);
        self.claude_only = false;
        Ok(())
    }
}

/// Hash of all the files a finding comes from.
pub fn sources_hash(root: &Path, finding: &Finding) -> String {
    let mut text = String::new();
    let files: BTreeSet<&str> = finding
        .sources
        .iter()
        .filter_map(|s| match s {
            SourceRef::File { file, .. } => Some(file.as_str()),
            SourceRef::User => None,
        })
        .collect();
    for file in files {
        let bytes = std::fs::read(root.join(file)).unwrap_or_default();
        text.push_str(&format!("{file}\0{}\n", sha256_hex(&bytes)));
    }
    sha256_hex(text.as_bytes())[..16].to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Added,
    Modified,
    Removed,
    /// A new description written by a model.
    Description,
}

/// One line of the review.
#[derive(Debug, Clone)]
pub struct Item {
    pub kind: ItemKind,
    pub id: String,
    pub subject: String,
    pub key: String,
    pub old: Option<String>,
    pub new: Option<String>,
    pub evidence: Evidence,
    pub source: String,
    /// Weaker or conflicting statements.
    pub alternatives: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    Accept,
    Decline,
    /// Accept with another value, typed by the user.
    Edit(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FileAction {
    Created,
    Updated,
    Unchanged,
    /// The block was edited by hand and replacing it was not approved.
    Kept,
    /// A nested file that was not approved.
    Proposed,
}

/// What happens to one file.
#[derive(Debug, Clone)]
pub struct FilePlan {
    pub path: String,
    pub action: FileAction,
    pub before: Option<Vec<u8>>,
    pub after: Vec<u8>,
    /// Line at which a new block is inserted.
    pub inserted_at: Option<usize>,
    pub block_tokens: Option<u32>,
}

/// A block edited by hand: Crustly's previous text, the user's, and the new
/// one.
#[derive(Debug, Clone)]
pub struct ManualEdit {
    pub path: String,
    pub base: Option<String>,
    pub current: String,
    pub new: String,
}

/// A run between discovery and writing.
pub struct Plan {
    pub root: PathBuf,
    pub config: InitConfig,
    pub existing: Existing,
    pub found: Discovered,
    /// The result so far: found findings merged with what is kept.
    pub profile: Profile,
    pub alternatives: Vec<Alternative>,
    /// Best signatures of each component, for the annotator.
    pub outlines: BTreeMap<String, Vec<String>>,
    pub map_counts: Option<(usize, usize)>,
    /// Hand-edited blocks and nested files the user agreed to write.
    pub approved: BTreeSet<String>,
    /// Components described during this run.
    described: BTreeSet<String>,
    pub warnings: Vec<String>,
}

/// Stages 2 to 5. Fails before discovery when a target is unusable.
/// `writing` is false for runs that write nothing.
pub async fn prepare(
    root: &Path,
    config: InitConfig,
    writing: bool,
    stop: &StopSignal,
) -> Result<Plan, ProjectError> {
    let mut existing = Existing::read(root)?;
    if writing {
        let mut targets = Vec::new();
        if config.agents_md {
            targets.push(existing.notes["."].path.clone());
        }
        if config.project_json {
            targets.extend([PROFILE_PATH.to_string(), IGNORE_PATH.to_string()]);
        }
        write::check_writable(root, &targets)?;
    }
    let found = {
        let (root, options, stop) = (root.to_path_buf(), config.inventory.clone(), stop.clone());
        tokio::task::spawn_blocking(move || discovery::discover(&root, &options, &stop))
            .await
            .map_err(|e| ProjectError::Discovery(e.to_string()))??
    };
    if stop.cancelled() {
        return Err(ProjectError::Interrupted);
    }
    existing.read_nested(root, &found.profile)?;
    let (profile, alternatives) = merge(root, existing.profile.as_ref(), &found);
    let mut plan = Plan {
        root: root.to_path_buf(),
        config,
        existing,
        found,
        profile,
        alternatives,
        outlines: BTreeMap::new(),
        map_counts: None,
        approved: BTreeSet::new(),
        described: BTreeSet::new(),
        warnings: Vec::new(),
    };
    if plan.found.secret_files > 0 {
        plan.warnings.push(format!(
            "{} files with secret-like names were not opened",
            plan.found.secret_files
        ));
    }
    if let Some(options) = plan.config.map.clone() {
        let service = MapService::shared(root, &options);
        match service.graph(plan.config.refresh, stop).await {
            Ok((_, graph, _)) => plan.use_map(&graph),
            Err(ProjectError::Interrupted) => return Err(ProjectError::Interrupted),
            Err(err) => plan.warnings.push(format!("no repo map: {err}")),
        }
    }
    Ok(plan)
}

/// Combine discovery with the earlier profile: the user's findings,
/// descriptions and successful runs are kept.
pub(super) fn merge(
    root: &Path,
    old: Option<&Profile>,
    found: &Discovered,
) -> (Profile, Vec<Alternative>) {
    let mut profile = found.profile.clone();
    let mut alternatives = found.alternatives.clone();
    let Some(old) = old else {
        return (profile, alternatives);
    };
    profile.dismissed.clone_from(&old.dismissed);
    profile.findings.retain(|f| !old.dismissed.contains(&f.id));
    for finding in &mut profile.findings {
        let Some(earlier) = old.get(&finding.id) else {
            continue;
        };
        finding.derived.clone_from(&earlier.derived);
        if earlier.is_from_user() {
            if earlier.value_hash != finding.value_hash {
                alternatives.push(Alternative {
                    id: finding.id.clone(),
                    summary: finding.summary(),
                    evidence: finding.evidence(),
                    source: finding
                        .sources
                        .first()
                        .map(ToString::to_string)
                        .unwrap_or_default(),
                });
            }
            let derived = finding.derived.take();
            *finding = earlier.clone();
            finding.derived = derived;
        } else if earlier.verified().is_some() {
            finding.keep_execution(earlier, &sources_hash(root, finding));
        }
    }
    for earlier in &old.findings {
        let kept = earlier.is_from_user() || !is_known_category(&earlier.category);
        if kept && profile.get(&earlier.id).is_none() {
            profile.findings.push(earlier.clone());
        }
    }
    // Without a name in the manifest, the name is the clone's directory.
    let clone_name = root.file_name().map(|n| n.to_string_lossy().into_owned());
    for project in &mut profile.projects {
        if project.path == "." && Some(&project.name) == clone_name.as_ref() {
            if let Some(earlier) = old.projects.iter().find(|p| p.path == ".") {
                project.name.clone_from(&earlier.name);
            }
        }
    }
    let answered: BTreeSet<String> = profile.findings.iter().map(|f| f.id.clone()).collect();
    profile
        .unresolved
        .retain(|u| !answered.contains(&u.id) && !old.dismissed.contains(&u.id));
    (profile, alternatives)
}

impl Plan {
    /// Order components by what the code around them uses, and note their
    /// main types.
    fn use_map(&mut self, graph: &Graph) {
        if graph.files.is_empty() {
            return;
        }
        self.map_counts = Some((graph.files.len(), graph.symbol_count(false)));
        let ranking = graph.rank(&BTreeMap::new());
        let ordered = graph.ordered(&ranking, false);
        let mut central: Vec<(String, f64, String, usize)> = Vec::new();
        for (index, finding) in self.profile.findings.iter_mut().enumerate() {
            if finding.category != "component" {
                continue;
            }
            let Some(path) = finding.text("path") else {
                continue;
            };
            let prefix = format!("{}/", join(&finding.subject, path));
            let mut sum = 0.0;
            let mut types: Vec<String> = Vec::new();
            let mut outline = Vec::new();
            for (at, rank) in &ordered {
                if !graph.files[at.file].path.starts_with(&prefix) {
                    continue;
                }
                sum += rank;
                let symbol = graph.symbol(*at);
                if symbol.kind.is_type()
                    && symbol.is_public
                    && types.len() < 3
                    && !types.contains(&symbol.name)
                {
                    types.push(symbol.name.clone());
                }
                if symbol.is_public && outline.len() < 5 {
                    outline.push(symbol.signature.clone());
                }
            }
            outline.retain(|s| crate::memory::secret_scan::scan(s).is_none());
            self.outlines.insert(finding.id.clone(), outline);
            central.push((finding.subject.clone(), sum, prefix, index));
            finding.derived.get_or_insert_with(Derived::default).types = types;
        }
        let rounded = |x: f64| (x * 1e12).round() as i64;
        central.sort_by(|a, b| {
            (&a.0, std::cmp::Reverse(rounded(a.1)), &a.2).cmp(&(
                &b.0,
                std::cmp::Reverse(rounded(b.1)),
                &b.2,
            ))
        });
        let mut order = 0;
        let mut subject = String::new();
        for (of, _, _, index) in central {
            order = if of == subject { order + 1 } else { 1 };
            subject = of;
            if let Some(derived) = &mut self.profile.findings[index].derived {
                derived.order = order;
            }
        }
    }

    /// What an annotator would be asked: components without a description,
    /// or with `refresh` all those not described in this run. The old
    /// description stays until a new one replaces it.
    pub fn undescribed(&self) -> Vec<&Finding> {
        self.profile
            .findings
            .iter()
            .filter(|f| f.category == "component")
            .filter(|f| {
                let missing = f.derived.as_ref().is_none_or(|d| d.role.is_none());
                missing || (self.config.refresh && !self.described.contains(&f.id))
            })
            .collect()
    }

    /// Set a description written by a model. It is dropped when it fails the
    /// filter; `true` when it was taken.
    pub fn describe(&mut self, id: &str, text: &str, model: &str, prompt_version: u32) -> bool {
        let Some(text) = plain_sentence(text) else {
            return false;
        };
        let component = self
            .profile
            .findings
            .iter_mut()
            .find(|f| f.id == id && f.category == "component");
        let Some(component) = component else {
            return false;
        };
        component.derived.get_or_insert_with(Derived::default).role = Some(Role {
            text,
            model: model.to_string(),
            prompt_version,
        });
        self.described.insert(id.to_string());
        true
    }

    fn old(&self, id: &str) -> Option<&Finding> {
        self.existing.profile.as_ref().and_then(|p| p.get(id))
    }

    /// What the review shows: additions, changes, removals, descriptions.
    pub fn items(&self) -> Vec<Item> {
        let mut items = Vec::new();
        let item = |kind, old: Option<&Finding>, new: Option<&Finding>| {
            let shown = new.or(old).expect("one of them");
            Item {
                kind,
                id: shown.id.clone(),
                subject: shown.subject.clone(),
                key: shown.key.clone(),
                old: old.map(Finding::summary),
                new: new.map(Finding::summary),
                evidence: shown.evidence(),
                source: shown
                    .sources
                    .first()
                    .map(ToString::to_string)
                    .unwrap_or_default(),
                alternatives: self
                    .alternatives
                    .iter()
                    .filter(|a| a.id == shown.id)
                    .map(|a| format!("{} {} ({})", a.evidence.mark(), a.summary, a.source))
                    .collect(),
            }
        };
        for new in &self.profile.findings {
            match self.old(&new.id) {
                None => items.push(item(ItemKind::Added, None, Some(new))),
                Some(old)
                    if old.value_hash != new.value_hash || old.evidence() != new.evidence() =>
                {
                    items.push(item(ItemKind::Modified, Some(old), Some(new)));
                }
                Some(_) => {}
            }
        }
        if let Some(old) = &self.existing.profile {
            for finding in &old.findings {
                if self.profile.get(&finding.id).is_none() {
                    items.push(item(ItemKind::Removed, Some(finding), None));
                }
            }
        }
        for new in &self.profile.findings {
            let role = |f: &Finding| f.derived.as_ref().and_then(|d| d.role.clone());
            let earlier = self.old(&new.id).and_then(role);
            if let Some(role) = role(new).filter(|r| Some(r) != earlier.as_ref()) {
                items.push(Item {
                    old: earlier.map(|r| r.text),
                    new: Some(role.text),
                    evidence: Evidence::Inferred,
                    source: role.model,
                    ..item(ItemKind::Description, None, Some(new))
                });
            }
        }
        let position = |key: &str| {
            let category = key.split('.').next().unwrap_or_default();
            // Commands matter most.
            (
                category != "command",
                CATEGORIES.iter().position(|c| *c == category),
            )
        };
        items.sort_by(|a, b| {
            (a.kind as u8, &a.subject, position(&a.key), &a.key).cmp(&(
                b.kind as u8,
                &b.subject,
                position(&b.key),
                &b.key,
            ))
        });
        items
    }

    /// Apply a review decision. An edit that cannot be recorded is an error
    /// for the user to correct.
    pub fn decide(&mut self, item: &Item, decision: Decision) -> Result<(), String> {
        let old = self.old(&item.id).cloned();
        let index = self.profile.findings.iter().position(|f| f.id == item.id);
        match (decision, item.kind, index) {
            (Decision::Accept, _, _) => {}
            (Decision::Decline, ItemKind::Added, Some(index)) => {
                self.profile.findings.remove(index);
                self.profile.dismissed.push(item.id.clone());
            }
            (Decision::Decline, ItemKind::Modified, Some(index)) => {
                if let Some(old) = old {
                    let derived = self.profile.findings[index].derived.take();
                    let mut kept = old.as_user(old.value.clone());
                    kept.derived = derived;
                    self.profile.findings[index] = kept;
                }
            }
            (Decision::Decline, ItemKind::Removed, _) => {
                if let Some(old) = old {
                    self.keep_project(&old.subject);
                    self.profile.findings.push(old.as_user(old.value.clone()));
                }
            }
            (Decision::Decline, ItemKind::Description, Some(index)) => {
                if let Some(derived) = &mut self.profile.findings[index].derived {
                    derived.role = old.and_then(|o| o.derived).and_then(|d| d.role);
                }
            }
            (Decision::Edit(text), ItemKind::Description, Some(index)) => {
                let text = plain_sentence(&text)
                    .ok_or("a description is one plain sentence of at most 15 words")?;
                if let Some(role) = self.profile.findings[index]
                    .derived
                    .as_mut()
                    .and_then(|d| d.role.as_mut())
                {
                    role.text = text;
                }
            }
            (Decision::Edit(text), _, Some(index)) => {
                let finding = &self.profile.findings[index];
                let value = edited_value(&finding.value, &text)
                    .ok_or("this value cannot be recorded: one line, no backtick, no secret")?;
                self.profile.findings[index] = finding.as_user(value);
            }
            (Decision::Edit(_), _, None) => return Err("a removal cannot be edited".to_string()),
            (Decision::Decline, _, None) => {}
        }
        Ok(())
    }

    /// A finding that stays needs its sub-project, which discovery may not
    /// have reached.
    fn keep_project(&mut self, path: &str) {
        let Some(old) = &self.existing.profile else {
            return;
        };
        if self.profile.projects.iter().any(|p| p.path == path) {
            return;
        }
        if let Some(project) = old.projects.iter().find(|p| p.path == path) {
            self.profile.projects.push(project.clone());
            self.profile.projects.sort_by(|a, b| a.path.cmp(&b.path));
            self.profile.kind = old.kind;
        }
    }

    /// Drop descriptions that were not there before (`--yes`).
    pub fn drop_new_descriptions(&mut self) {
        for item in self.items() {
            if item.kind == ItemKind::Description {
                let _ = self.decide(&item, Decision::Decline);
            }
        }
    }

    /// Answer the unresolved question `id` with a command.
    pub fn answer(&mut self, id: &str, text: &str) -> Result<(), String> {
        let Some(index) = self.profile.unresolved.iter().position(|u| u.id == id) else {
            return Err("unknown question".to_string());
        };
        let question = &self.profile.unresolved[index];
        let run = command_line(text)
            .ok_or("a command is one line of at most 200 characters, without backticks")?;
        self.profile.findings.push(Finding::stated(
            "command",
            &question.subject,
            question.key.clone(),
            json!({ "run": run, "cwd": question.subject }),
            Stated::Documented,
            vec![SourceRef::User],
        ));
        self.profile.unresolved.remove(index);
        Ok(())
    }

    /// The blocks edited by hand that this run would change.
    pub fn manual_edits(&self) -> Vec<ManualEdit> {
        if !self.config.agents_md {
            return Vec::new();
        }
        self.existing
            .notes
            .iter()
            .filter_map(|(subject, file)| {
                let block = file.block.as_ref().filter(|b| b.edited)?;
                let new = self.render(subject);
                (new != block.content).then(|| ManualEdit {
                    path: file.path.clone(),
                    base: self
                        .existing
                        .profile
                        .as_ref()
                        .map(|p| block::render(p, subject, self.config.block_max_tokens)),
                    current: block.content.clone(),
                    new,
                })
            })
            .collect()
    }

    fn render(&self, subject: &str) -> String {
        block::render(&self.profile, subject, self.config.block_max_tokens)
    }

    /// Nested `AGENTS.md` files that could be created, one per sub-project.
    pub fn nested_proposals(&self) -> Vec<String> {
        if !self.config.agents_md {
            return Vec::new();
        }
        self.existing
            .notes
            .iter()
            .filter(|(subject, file)| *subject != "." && file.block.is_none())
            .map(|(_, file)| file.path.clone())
            .collect()
    }

    /// Every artifact with its new content.
    pub fn files(&self) -> Vec<FilePlan> {
        let mut files = Vec::new();
        if self.config.agents_md {
            for (subject, file) in &self.existing.notes {
                let content = self.render(subject);
                let text = file.text();
                let block = file.block.as_ref();
                let same = block
                    .is_some_and(|b| b.content == content && b.version == block::BLOCK_VERSION);
                let approved = self.approved.contains(&file.path);
                let action = if same {
                    FileAction::Unchanged
                } else if block.is_some_and(|b| b.edited) && !approved {
                    FileAction::Kept
                } else if subject != "." && block.is_none() && !approved {
                    FileAction::Proposed
                } else if file.bytes.is_none() {
                    FileAction::Created
                } else {
                    FileAction::Updated
                };
                let changes = matches!(action, FileAction::Created | FileAction::Updated);
                files.push(FilePlan {
                    path: file.path.clone(),
                    action,
                    before: file.bytes.clone(),
                    after: if changes || action == FileAction::Proposed {
                        block::apply(text, block, &content).into_bytes()
                    } else {
                        file.bytes.clone().unwrap_or_default()
                    },
                    inserted_at: (block.is_none() && file.bytes.is_some())
                        .then(|| block::insertion_line(text)),
                    block_tokens: Some(token_count(&content)),
                });
            }
        }
        if self.config.project_json {
            let ignore = self
                .existing
                .ignore_bytes
                .as_deref()
                .map(String::from_utf8_lossy);
            if let Some(after) = write::gitignore_with_profile(ignore.as_deref()) {
                files.push(plain_file(
                    IGNORE_PATH,
                    self.existing.ignore_bytes.clone(),
                    after,
                ));
            }
            files.push(plain_file(
                PROFILE_PATH,
                self.existing.profile_bytes.clone(),
                self.profile.to_json(),
            ));
        }
        files
    }

    /// Stage 8. Returns the paths written; empty when nothing changed.
    pub fn commit(&self, lock: &write::Lock) -> Result<Vec<String>, ProjectError> {
        let changes: Vec<Change> = self
            .files()
            .into_iter()
            .filter(|f| matches!(f.action, FileAction::Created | FileAction::Updated))
            .map(|f| Change {
                path: f.path,
                before: f.before,
                after: f.after,
            })
            .collect();
        write::commit(&self.root, &changes, lock)
    }

    /// Commands the user's own text gives differently from the findings.
    pub fn contradictions(&self) -> Vec<String> {
        let mut found = Vec::new();
        for (subject, file) in &self.existing.notes {
            let text = file.text();
            let block = file.block.as_ref().map(|b| b.span.clone());
            let mut offset = 0;
            for (index, line) in text.lines().enumerate() {
                let start = offset;
                offset += line.len() + 1;
                if block.as_ref().is_some_and(|b| b.contains(&start)) {
                    continue;
                }
                let spans = line.split('`').skip(1).step_by(2);
                for command in spans.chain((!line.contains('`')).then_some(line)) {
                    let command = command.trim().trim_start_matches("$ ");
                    let Some((action, _)) = tasks::classify(command) else {
                        continue;
                    };
                    let key = format!("command.{action}");
                    let Some(finding) = self.profile.find("command", subject, &key) else {
                        continue;
                    };
                    let run = finding.text("run").unwrap_or_default();
                    let tool = |c: &str| c.split_whitespace().next().map(String::from);
                    // Other options of the same tool are not a
                    // contradiction, another package manager is.
                    if tool(command) != tool(run) {
                        found.push(format!(
                            "{}:{} says `{command}` to {action}; found `{run}`",
                            file.path,
                            index + 1
                        ));
                    }
                }
            }
        }
        found.truncate(10);
        found
    }
}

fn plain_file(path: &str, before: Option<Vec<u8>>, after: String) -> FilePlan {
    let after = after.into_bytes();
    FilePlan {
        path: path.to_string(),
        action: match &before {
            None => FileAction::Created,
            Some(b) if *b == after => FileAction::Unchanged,
            Some(_) => FileAction::Updated,
        },
        before,
        after,
        inserted_at: None,
        block_tokens: None,
    }
}

/// The value of a finding with its main field replaced by `text`.
fn edited_value(value: &Value, text: &str) -> Option<Value> {
    let map = value.as_object()?;
    let field = ["run", "text", "path", "name", "tool", "version"]
        .into_iter()
        .find(|f| map.contains_key(*f))
        .or_else(|| map.keys().next().map(String::as_str))?;
    let text = match field {
        "run" => command_line(text)?,
        "text" => plain_sentence(text)?,
        _ => {
            let text = text.trim();
            super::text_filter::safe_path(text).then(|| text.to_string())?
        }
    };
    let mut map = map.clone();
    map.insert(field.to_string(), Value::String(text));
    Some(Value::Object(map))
}

/// A unified diff between two texts.
pub fn unified_diff(name: &str, old: &[u8], new: &[u8]) -> String {
    let path = Path::new(name);
    git2::Patch::from_buffers(old, Some(path), new, Some(path), None)
        .and_then(|mut patch| patch.to_buf())
        .map(|buffer| {
            let text = String::from_utf8_lossy(&buffer).into_owned();
            // Without git's own header lines.
            match text.find("--- ") {
                Some(start) => text[start..].to_string(),
                None => String::new(),
            }
        })
        .unwrap_or_default()
}
