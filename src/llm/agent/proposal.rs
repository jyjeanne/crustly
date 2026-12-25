//! Architect / Editor proposals: what the architect submits, its
//! validation, and the approval bound to its content
//! (docs/architect-editor.md §5 and §6.3).
//!
//! A [`ProposalDraft`] is untrusted model output. [`Validation::check`] turns
//! it into a [`ValidatedProposal`], and only a user's action, which names the
//! hash of what was on screen, turns that into the [`ApprovedProposal`] the
//! editor needs.

use crate::llm::tools::sandbox::{check_path, resolve_in};
use crate::plan::{
    ArchitectMeta, FileOperation, PlanDocument, PlanStatus, PlanTask, PlannedFile, RoleUsage,
    TaskType,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use uuid::Uuid;

// The limits the model is told, in the schema of `submit_proposal`.
pub(crate) const MAX_TITLE_CHARS: usize = 200;
pub(crate) const MAX_SUMMARY_CHARS: usize = 5_000;
pub(crate) const MAX_INSTRUCTIONS_CHARS: usize = 8_000;
pub(crate) const MAX_STEPS: usize = 20;
const MAX_FILES: usize = 50;

/// What the architect submits. It has no status, approval or id, and unknown
/// fields are refused.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProposalDraft {
    pub title: String,
    pub summary: String,
    pub steps: Vec<StepDraft>,
    #[serde(default)]
    pub out_of_scope: Vec<String>,
    #[serde(default)]
    pub assumptions: Vec<String>,
    #[serde(default)]
    pub open_questions: Vec<String>,
    #[serde(default)]
    pub risks: Vec<String>,
    /// Shown to the user. Never executed.
    #[serde(default)]
    pub suggested_checks: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepDraft {
    pub title: String,
    pub instructions: String,
    pub files: Vec<FileDraft>,
    /// Step numbers, from 1. Earlier steps only.
    #[serde(default)]
    pub depends_on: Vec<usize>,
    #[serde(default)]
    pub acceptance_criteria: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileDraft {
    pub path: String,
    pub operation: FileOperation,
}

impl ProposalDraft {
    /// The draft with everything a terminal would not show, or would show as
    /// something else, removed from its texts.
    fn cleaned(mut self) -> Self {
        let line = |s: &mut String| *s = clean_line(s);
        let list = |items: &mut Vec<String>| {
            items.iter_mut().for_each(line);
            items.retain(|s| !s.is_empty());
        };
        line(&mut self.title);
        self.summary = clean_text(&self.summary);
        for step in &mut self.steps {
            line(&mut step.title);
            step.instructions = clean_text(&step.instructions);
            list(&mut step.acceptance_criteria);
        }
        list(&mut self.out_of_scope);
        list(&mut self.assumptions);
        list(&mut self.open_questions);
        list(&mut self.risks);
        list(&mut self.suggested_checks);
        self
    }

    /// The draft that would give `plan`, for an architect revising it.
    pub fn of_plan(plan: &PlanDocument) -> Self {
        let meta = plan.architect.clone();
        let (out_of_scope, assumptions, open_questions, suggested_checks) = match meta {
            Some(m) => (
                m.out_of_scope,
                m.assumptions,
                m.open_questions,
                m.suggested_checks,
            ),
            None => Default::default(),
        };
        Self {
            title: plan.title.clone(),
            summary: plan.description.clone(),
            steps: plan
                .tasks
                .iter()
                .map(|task| StepDraft {
                    title: task.title.clone(),
                    instructions: task.description.clone(),
                    files: task
                        .files
                        .iter()
                        .map(|f| FileDraft {
                            path: f.path.clone(),
                            operation: f.operation,
                        })
                        .collect(),
                    depends_on: dependency_orders(plan, task),
                    acceptance_criteria: task.acceptance_criteria.clone(),
                })
                .collect(),
            out_of_scope,
            assumptions,
            open_questions,
            risks: plan.risks.clone(),
            suggested_checks,
        }
    }
}

/// Characters that are invisible or reorder the text around them.
fn is_deceptive(c: char) -> bool {
    matches!(c,
        '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}' | '\u{200e}' | '\u{200f}'
        | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'
        | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
}

/// `text` without terminal escape sequences, control characters (line breaks
/// and tabs stay) and characters that hide or reorder text.
pub fn clean_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => match chars.next() {
                // CSI: up to its final byte.
                Some('[') => {
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                // OSC, DCS, SOS, PM, APC: up to BEL or ST. A sequence that
                // never ends stops at the line, so it cannot hide the rest.
                Some(']' | 'P' | 'X' | '^' | '_') => {
                    while let Some(c) = chars.peek().copied() {
                        if c == '\n' {
                            break;
                        }
                        chars.next();
                        if c == '\u{7}' || c == '\u{9c}' {
                            break;
                        }
                        if c == '\u{1b}' {
                            chars.next_if_eq(&'\\');
                            break;
                        }
                    }
                }
                Some('\n') => out.push('\n'),
                _ => {}
            },
            '\n' | '\t' => out.push(c),
            c if c.is_control() || is_deceptive(c) => {}
            '\u{2028}' | '\u{2029}' => out.push('\n'),
            c => out.push(c),
        }
    }
    out.trim().to_string()
}

/// [`clean_text`] on one line.
pub fn clean_line(text: &str) -> String {
    clean_text(text)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Files that can run code later or change permissions. Shown under their
/// own heading at review.
pub fn is_sensitive(path: &str) -> bool {
    const FILES: &[&str] = &[
        "build.rs",
        ".gitlab-ci.yml",
        "makefile",
        "gnumakefile",
        "package.json",
        "crustly.toml",
    ];
    const DIRS: &[&str] = &[".cargo", ".github", ".githooks", ".husky"];
    let path = path.to_lowercase();
    let mut parts: Vec<&str> = path.split('/').collect();
    let name = parts.pop().unwrap_or_default();
    FILES.contains(&name) || name.ends_with(".sh") || parts.iter().any(|p| DIRS.contains(p))
}

/// SHA-256 of a file's content, in hexadecimal. `None` when it cannot be
/// read, as for a file that does not exist.
pub fn hash_file(path: &Path) -> Option<String> {
    std::fs::read(path).ok().map(|bytes| hex(&bytes))
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    Sha256::digest(bytes)
        .iter()
        .fold(String::with_capacity(64), |mut out, b| {
            let _ = write!(out, "{b:02x}");
            out
        })
}

/// What a proposal, or the files of a plan task, are checked against.
pub struct Validation<'a> {
    /// The project's directory.
    pub root: &'a Path,
    /// Why the `[security]` policy refuses an edit of this path, if it does.
    pub denied: &'a dyn Fn(&str) -> Option<String>,
    /// Files the architect read (absolute, resolved).
    pub read: &'a HashSet<PathBuf>,
    /// Files with uncommitted changes (absolute, resolved).
    pub uncommitted: &'a HashSet<PathBuf>,
}

/// What a file operation leaves behind, for the steps after it.
#[derive(Default)]
struct Files {
    /// Whether each file exists after the operations so far.
    exists: HashMap<PathBuf, bool>,
}

impl Validation<'_> {
    /// Check a draft. The errors are all returned at once, so that the model
    /// can correct them in one go.
    pub fn check(&self, draft: ProposalDraft) -> Result<CheckedDraft, Vec<String>> {
        let draft = draft.cleaned();
        let mut errors = Vec::new();
        let mut warnings = Vec::new();

        length("title", &draft.title, MAX_TITLE_CHARS, &mut errors);
        length("summary", &draft.summary, MAX_SUMMARY_CHARS, &mut errors);
        if draft.steps.is_empty() || draft.steps.len() > MAX_STEPS {
            errors.push(format!(
                "steps: 1 to {MAX_STEPS} are allowed, got {}",
                draft.steps.len()
            ));
        }
        let mut files = Files::default();
        let mut planned = Vec::new();
        for (index, step) in draft.steps.iter().enumerate() {
            let number = index + 1;
            let at = format!("step {number}");
            length(
                &format!("{at}: title"),
                &step.title,
                MAX_TITLE_CHARS,
                &mut errors,
            );
            length(
                &format!("{at}: instructions"),
                &step.instructions,
                MAX_INSTRUCTIONS_CHARS,
                &mut errors,
            );
            if step.files.is_empty() {
                errors.push(format!("{at}: name at least one file"));
            }
            for dependency in &step.depends_on {
                if *dependency == 0 || *dependency >= number {
                    errors.push(format!(
                        "{at}: depends_on {dependency} is not an earlier step (they count from 1)"
                    ));
                }
            }
            if step.acceptance_criteria.is_empty() {
                warnings.push(format!("Step {number} has no acceptance criteria."));
            }
            planned.push(self.check_files(
                &at,
                &step.files,
                &mut files,
                &mut errors,
                &mut warnings,
            ));
        }
        if files.exists.len() > MAX_FILES {
            errors.push(format!(
                "at most {MAX_FILES} different files are allowed, got {}",
                files.exists.len()
            ));
        }
        if errors.is_empty() {
            let mut seen = BTreeSet::new();
            warnings.retain(|w| seen.insert(w.clone()));
            Ok(CheckedDraft {
                draft,
                files: planned,
                warnings,
            })
        } else {
            Err(errors)
        }
    }

    /// Check the files of one task of the `plan` tool. `earlier` holds the
    /// files of the tasks before it.
    pub fn check_task_files(
        &self,
        drafts: &[FileDraft],
        earlier: &[PlannedFile],
    ) -> Result<Vec<PlannedFile>, Vec<String>> {
        let mut files = Files::default();
        for file in earlier {
            files.exists.insert(
                resolve_in(&file.path, self.root),
                file.operation != FileOperation::Delete,
            );
        }
        let mut errors = Vec::new();
        let planned = self.check_files("files", drafts, &mut files, &mut errors, &mut Vec::new());
        if errors.is_empty() {
            Ok(planned)
        } else {
            Err(errors)
        }
    }

    fn check_files(
        &self,
        at: &str,
        drafts: &[FileDraft],
        files: &mut Files,
        errors: &mut Vec<String>,
        warnings: &mut Vec<String>,
    ) -> Vec<PlannedFile> {
        let mut planned: Vec<PlannedFile> = Vec::new();
        let mut in_step = HashSet::new();
        for file in drafts {
            let path = match self.usable_path(&file.path) {
                Ok(path) => path,
                Err(reason) => {
                    errors.push(format!("{at}: {reason}"));
                    continue;
                }
            };
            let resolved = resolve_in(&path, self.root);
            if !in_step.insert(resolved.clone()) {
                errors.push(format!("{at}: '{path}' is listed twice"));
                continue;
            }
            let first = !files.exists.contains_key(&resolved);
            let exists = files
                .exists
                .get(&resolved)
                .copied()
                .unwrap_or_else(|| resolved.is_file());
            files
                .exists
                .insert(resolved.clone(), file.operation != FileOperation::Delete);
            match file.operation {
                FileOperation::Create if exists || (first && resolved.exists()) => {
                    errors.push(format!(
                        "{at}: '{path}' already exists; use \"modify\", or delete it in an \
                         earlier step"
                    ));
                }
                FileOperation::Modify | FileOperation::Delete if !exists => {
                    errors.push(format!(
                        "{at}: cannot {} '{path}': there is no such file",
                        file.operation
                    ));
                }
                FileOperation::Modify if first && !self.read.contains(&resolved) => {
                    warnings.push(format!("The architect did not read {path}."));
                }
                _ => {}
            }
            if first && self.uncommitted.contains(&resolved) {
                warnings.push(format!("{path} has uncommitted changes."));
            }
            planned.push(PlannedFile {
                operation: file.operation,
                base_sha256: match file.operation {
                    FileOperation::Create => None,
                    _ => hash_file(&resolved),
                },
                path,
            });
        }
        planned
    }

    /// `raw` as a clean relative path, or why it cannot be planned.
    fn usable_path(&self, raw: &str) -> Result<String, String> {
        let shown = clean_line(raw);
        if raw.trim() != shown || shown.is_empty() {
            return Err(format!("'{shown}' is not a usable path"));
        }
        #[cfg(windows)]
        let shown = shown.replace('\\', "/");
        let mut parts = Vec::new();
        for component in Path::new(&shown).components() {
            match component {
                Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err(format!(
                        "'{shown}' must be a path relative to the project, without '..'"
                    ));
                }
            }
        }
        if parts.is_empty() || shown.ends_with('/') {
            return Err(format!("'{shown}' is not a file"));
        }
        let path = parts.join("/");
        check_path(&path, self.root).map_err(|reason| format!("'{path}': {reason}"))?;
        // Also where a symlink leads.
        let root = resolve_in(".", self.root);
        let resolved = resolve_in(&path, self.root);
        let inside = resolved.strip_prefix(&root).unwrap_or(&resolved);
        let reserved = |part: &str| {
            let part = part.to_lowercase();
            part == ".git" || part == ".crustly" || part.starts_with(".crustly_plan_")
        };
        if parts.iter().any(|p| reserved(p))
            || inside
                .components()
                .any(|c| reserved(&c.as_os_str().to_string_lossy()))
        {
            return Err(format!(
                "'{path}': files of Git and Crustly cannot be planned"
            ));
        }
        if resolved.is_dir() {
            return Err(format!("'{path}' is a directory; name the files"));
        }
        if let Some(reason) = (self.denied)(&path) {
            return Err(format!(
                "'{path}' is refused by the [security] policy: {reason}"
            ));
        }
        Ok(path)
    }
}

fn length(field: &str, text: &str, max: usize, errors: &mut Vec<String>) {
    let count = text.chars().count();
    if count == 0 {
        errors.push(format!("{field}: must not be empty"));
    } else if count > max {
        errors.push(format!("{field}: at most {max} characters, got {count}"));
    }
}

/// Where a proposal comes from.
#[derive(Debug, Clone)]
pub struct Origin {
    /// The user's session.
    pub session: Uuid,
    pub request: String,
    pub architect_session: Uuid,
    pub revision: u32,
    pub supersedes: Option<Uuid>,
}

/// A draft that passed validation, and what the review should mention.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckedDraft {
    draft: ProposalDraft,
    files: Vec<Vec<PlannedFile>>,
    warnings: Vec<String>,
}

impl CheckedDraft {
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// The proposal, ready for the user's review.
    pub fn into_proposal(self, origin: Origin, usage: RoleUsage) -> ValidatedProposal {
        let Self {
            draft,
            files,
            warnings,
        } = self;
        let mut plan = PlanDocument::new(origin.session, draft.title, draft.summary);
        plan.risks = draft.risks;
        let mut ids = Vec::new();
        for (index, (step, files)) in draft.steps.into_iter().zip(files).enumerate() {
            let kind = match files.iter().map(|f| f.operation).max_by_key(|op| match op {
                FileOperation::Modify => 2,
                FileOperation::Create => 1,
                FileOperation::Delete => 0,
            }) {
                Some(FileOperation::Create) => TaskType::Create,
                Some(FileOperation::Delete) => TaskType::Delete,
                _ => TaskType::Edit,
            };
            let mut task = PlanTask::new(index + 1, step.title, step.instructions, kind);
            task.dependencies = step
                .depends_on
                .iter()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .filter_map(|n| ids.get(n - 1).copied())
                .collect();
            task.acceptance_criteria = step.acceptance_criteria;
            task.files = files;
            ids.push(task.id);
            plan.add_task(task);
        }
        plan.architect = Some(ArchitectMeta {
            request: clean_text(&origin.request),
            architect_session: origin.architect_session,
            revision: origin.revision,
            supersedes: origin.supersedes,
            out_of_scope: draft.out_of_scope,
            assumptions: draft.assumptions,
            open_questions: draft.open_questions,
            suggested_checks: draft.suggested_checks,
            warnings,
            usage,
            content_sha256: String::new(),
        });
        plan.status = PlanStatus::PendingApproval;
        ValidatedProposal::seal(plan)
    }
}

/// The step numbers a task depends on, in ascending order.
fn dependency_orders(plan: &PlanDocument, task: &PlanTask) -> Vec<usize> {
    let mut orders: Vec<usize> = plan
        .tasks
        .iter()
        .filter(|t| task.dependencies.contains(&t.id))
        .map(|t| t.order)
        .collect();
    orders.sort_unstable();
    orders
}

/// SHA-256 over everything the editor receives: request, title, summary,
/// steps with their files and base hashes, assumptions and out-of-scope
/// items. Status, notes and times are left out. Plans of the `plan` tool use
/// it too, over their title, description and tasks.
pub fn content_hash(plan: &PlanDocument) -> String {
    #[derive(Serialize)]
    struct Content<'a> {
        request: Option<&'a str>,
        title: &'a str,
        summary: &'a str,
        assumptions: &'a [String],
        out_of_scope: &'a [String],
        steps: Vec<Step<'a>>,
    }
    #[derive(Serialize)]
    struct Step<'a> {
        order: usize,
        title: &'a str,
        instructions: &'a str,
        files: &'a [PlannedFile],
        depends_on: Vec<usize>,
        acceptance_criteria: &'a [String],
    }
    let meta = plan.architect.as_ref();
    let content = Content {
        request: meta.map(|m| m.request.as_str()),
        title: &plan.title,
        summary: &plan.description,
        assumptions: meta.map_or(&[], |m| &m.assumptions),
        out_of_scope: meta.map_or(&[], |m| &m.out_of_scope),
        steps: plan
            .tasks
            .iter()
            .map(|task| Step {
                order: task.order,
                title: &task.title,
                instructions: &task.description,
                files: &task.files,
                depends_on: dependency_orders(plan, task),
                acceptance_criteria: &task.acceptance_criteria,
            })
            .collect(),
    };
    // Structs serialize in declaration order, so one content has one text.
    hex(&serde_json::to_vec(&content).unwrap_or_default())
}

/// The planned files that are no longer as they were when proposed. A file
/// named by several steps counts once, by the first.
pub fn stale_files(plan: &PlanDocument, root: &Path) -> Vec<String> {
    let mut first: BTreeMap<PathBuf, &PlannedFile> = BTreeMap::new();
    for file in plan.tasks.iter().flat_map(|t| &t.files) {
        first.entry(resolve_in(&file.path, root)).or_insert(file);
    }
    first
        .into_iter()
        .filter(|(path, file)| hash_file(path) != file.base_sha256)
        .map(|(_, file)| file.path.clone())
        .collect()
}

/// A proposal the user can be asked to approve.
#[derive(Debug, Clone)]
pub struct ValidatedProposal {
    plan: PlanDocument,
    hash: String,
}

/// A proposal the user approved: the only thing the editor accepts.
#[derive(Debug, Clone)]
pub struct ApprovedProposal {
    plan: PlanDocument,
    hash: String,
}

/// The proposal is not the one the user was shown.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("the proposal changed since it was shown; review it again")]
pub struct HashMismatch;

impl ValidatedProposal {
    /// Record the hash of `plan`'s content in it.
    fn seal(mut plan: PlanDocument) -> Self {
        let hash = content_hash(&plan);
        if let Some(meta) = &mut plan.architect {
            meta.content_sha256.clone_from(&hash);
        }
        Self { plan, hash }
    }

    /// A stored proposal that still waits for approval. Fails when its
    /// content is not what its recorded hash says.
    pub fn from_stored(plan: PlanDocument) -> Result<Self, HashMismatch> {
        let hash = content_hash(&plan);
        let recorded = plan.architect.as_ref().map(|m| m.content_sha256.as_str());
        if recorded != Some(hash.as_str()) || plan.status != PlanStatus::PendingApproval {
            return Err(HashMismatch);
        }
        Ok(Self { plan, hash })
    }

    pub fn plan(&self) -> &PlanDocument {
        &self.plan
    }

    pub fn hash(&self) -> &str {
        &self.hash
    }

    /// The same proposal on top of the files as they are now, for a user who
    /// approves although they changed. Its hash is a new one.
    pub fn rebased(mut self, root: &Path) -> Self {
        for file in self.plan.tasks.iter_mut().flat_map(|t| &mut t.files) {
            file.base_sha256 = match file.operation {
                FileOperation::Create => None,
                _ => hash_file(&resolve_in(&file.path, root)),
            };
        }
        Self::seal(self.plan)
    }

    /// Called only from a user action, with the hash on screen.
    pub fn approve(self, shown_hash: &str) -> Result<ApprovedProposal, HashMismatch> {
        if shown_hash != self.hash {
            return Err(HashMismatch);
        }
        let mut plan = self.plan;
        plan.approve();
        Ok(ApprovedProposal {
            plan,
            hash: self.hash,
        })
    }
}

impl ApprovedProposal {
    /// An approved proposal read back from the database, to be continued.
    /// `approved_sha256` is what the user approved, as recorded then.
    pub(crate) fn resume(
        plan: PlanDocument,
        approved_sha256: Option<&str>,
    ) -> Result<Self, HashMismatch> {
        let hash = content_hash(&plan);
        let recorded = plan.architect.as_ref().map(|m| m.content_sha256.as_str());
        if approved_sha256 != Some(hash.as_str()) || recorded != Some(hash.as_str()) {
            return Err(HashMismatch);
        }
        Ok(Self { plan, hash })
    }

    pub fn plan(&self) -> &PlanDocument {
        &self.plan
    }

    pub fn hash(&self) -> &str {
        &self.hash
    }
}

#[cfg(test)]
mod tests;
