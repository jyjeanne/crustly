//! Undo: bringing back what files held before Crustly wrote them
//! (docs/git-checkpoints.md §6).
//!
//! It works on files only. `HEAD` and the index stay as they are, and a file
//! is touched only while it holds exactly what Crustly left in it.

use super::repo::Repo;
use super::{lock_worktree, snapshot, Checkpoint, CheckpointStatus, GitService};
use super::{OperationKind, RecordedChange, WorktreeLock};
use crate::llm::agent::edit_set::{Change, Content, Source};
use crate::llm::tools::sandbox::resolve_in;
use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UndoStep {
    /// Already as it was.
    Nothing,
    Write(Content),
    Delete,
    Conflict(&'static str),
}

pub fn undo_step(change: &Change, current: &Content) -> UndoStep {
    if current.is(&change.before) {
        UndoStep::Nothing
    } else if change.broken {
        UndoStep::Conflict("you edited this file between two of Crustly's changes")
    } else if !current.is(&change.after) {
        UndoStep::Conflict("this file changed after Crustly's last edit")
    } else {
        match &change.before {
            Content::Absent => UndoStep::Delete,
            Content::NotKept { .. } => UndoStep::Conflict("its earlier content was not kept"),
            before => UndoStep::Write(before.clone()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UndoItem {
    pub path: String,
    pub step: UndoStep,
    /// Seen after a command, so it may be the user's: not selected.
    pub observed: bool,
    /// It brings back what the user had written before a command changed it.
    pub yours: bool,
    /// What the file held at the preview.
    #[serde(skip)]
    current: Content,
}

impl UndoItem {
    pub fn can_be_undone(&self) -> bool {
        step_is_possible(&self.step)
    }
}

fn step_is_possible(step: &UndoStep) -> bool {
    matches!(step, UndoStep::Write(_) | UndoStep::Delete)
}

/// What an undo would do.
#[derive(Debug, Clone, Serialize)]
pub struct UndoPreview {
    pub session: Uuid,
    /// The checkpoints gone back over, oldest first.
    pub checkpoints: Vec<Uuid>,
    pub label: String,
    /// Said when the branch or `HEAD` moved since.
    pub head_moved: Option<String>,
    pub items: Vec<UndoItem>,
    /// In a commit by now: `/git revert` is for these.
    pub committed: Vec<String>,
}

impl UndoPreview {
    pub fn conflicts(&self) -> impl Iterator<Item = (&str, &'static str)> {
        self.items.iter().filter_map(|item| match item.step {
            UndoStep::Conflict(why) => Some((item.path.as_str(), why)),
            _ => None,
        })
    }

    /// The paths to undo unless the user says otherwise.
    pub fn selected(&self, observed: bool) -> BTreeSet<String> {
        self.items
            .iter()
            .filter(|item| item.can_be_undone() && (observed || !item.observed))
            .map(|item| item.path.clone())
            .collect()
    }

    fn is_empty(&self) -> bool {
        self.items.is_empty() && self.committed.is_empty()
    }
}

impl UndoItem {
    pub fn describe(&self) -> String {
        let kind = match &self.step {
            UndoStep::Nothing => "as before",
            UndoStep::Write(_) => "restore",
            UndoStep::Delete => "delete",
            UndoStep::Conflict(_) => "keep",
        };
        let mut line = format!("{kind:<8} {}", shown(std::slice::from_ref(&self.path)));
        if let UndoStep::Conflict(why) = self.step {
            line.push_str(&format!("  ({why})"));
        } else if self.yours {
            line.push_str("  (to your edits, which a command changed)");
        } else if self.observed {
            line.push_str("  (changed while a command ran: it may be yours)");
        }
        line
    }
}

impl std::fmt::Display for UndoPreview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.checkpoints.len() {
            0 | 1 => writeln!(f, "Undo: {}", self.label)?,
            n => writeln!(f, "Undo {n} tasks, back to before: {}", self.label)?,
        }
        if let Some(moved) = &self.head_moved {
            writeln!(f, "HEAD moved since: {moved}. It stays where it is.")?;
        }
        for item in &self.items {
            writeln!(f, "  {}", item.describe())?;
        }
        if !self.committed.is_empty() {
            let names = shown(&self.committed);
            writeln!(
                f,
                "Already committed, so left alone (`/git revert`): {names}"
            )?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct UndoReport {
    pub restored: Vec<String>,
    /// With the reason.
    pub not_restored: Vec<(String, String)>,
    /// The checkpoint that undoes this undo.
    pub checkpoint: Option<Uuid>,
    /// Where the restored files are.
    #[serde(skip)]
    pub files: Vec<PathBuf>,
}

impl std::fmt::Display for UndoReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.restored.is_empty() {
            write!(f, "Nothing was restored.")?;
        } else {
            let (count, names) = (self.restored.len(), shown(&self.restored));
            write!(f, "Restored {count} file(s): {names}.")?;
        }
        for (path, why) in &self.not_restored {
            let path = shown(std::slice::from_ref(path));
            write!(f, "\n  not restored: {path} ({why})")?;
        }
        if self.checkpoint.is_some() && !self.restored.is_empty() {
            write!(f, "\nUndo again to take this back.")?;
        }
        Ok(())
    }
}

/// One file about to be written.
#[derive(Debug, Clone)]
pub(super) struct Job {
    pub path: String,
    pub from: Content,
    pub to: Content,
}

pub(super) struct Applied {
    pub checkpoint: Uuid,
    pub operation: Uuid,
    pub detail: serde_json::Value,
    pub written: Written,
    pub lock: WorktreeLock,
}

impl GitService {
    /// What undoing the last task would do, or everything since the
    /// checkpoint `to`. `None` when there is nothing.
    pub async fn undo_preview(
        &self,
        session: Uuid,
        to: Option<Uuid>,
    ) -> Result<Option<UndoPreview>> {
        let (top, head) = self.place().await?;
        let all = self.store.checkpoints(&top).await?;
        let all: Vec<Checkpoint> = all
            .into_iter()
            .filter(|c| c.session_id == session)
            .collect();
        let changes = self.store.changes(session, &top).await?;
        let from = match to {
            Some(id) => all
                .iter()
                .position(|c| c.id == id)
                .with_context(|| format!("this session has no checkpoint {id} here"))?,
            None => {
                let changed: BTreeSet<Uuid> = changes.iter().map(|c| c.checkpoint).collect();
                let last = all
                    .iter()
                    .rposition(|c| c.status != CheckpointStatus::Undone && changed.contains(&c.id));
                match last {
                    Some(last) => last,
                    None => return Ok(None),
                }
            }
        };
        let range = if to.is_some() {
            &all[from..]
        } else {
            &all[from..=from]
        };
        let first = &range[0];
        let head_moved = (first.head != head).then(|| {
            let name = |head: &super::repo::HeadState| {
                let commit = head.commit().map(|c| &c[..c.len().min(10)]);
                format!(
                    "{} at {}",
                    head.branch().unwrap_or("a detached HEAD"),
                    commit.unwrap_or("no commit")
                )
            };
            format!("{} then, {} now", name(&first.head), name(&head))
        });
        let ids: Vec<Uuid> = range.iter().map(|c| c.id).collect();
        let mut chains: BTreeMap<String, Vec<RecordedChange>> = BTreeMap::new();
        for change in changes.into_iter().filter(|c| ids.contains(&c.checkpoint)) {
            let path = change.change.path.clone();
            chains.entry(path).or_default().push(change);
        }
        let mut preview = UndoPreview {
            session,
            checkpoints: ids,
            label: first.label.clone(),
            head_moved,
            items: Vec::new(),
            committed: Vec::new(),
        };
        let then = first.head.commit().map(String::from);
        let (items, committed) = self
            .with_repo(move |repo| steps(repo, chains, then.as_deref()))
            .await?;
        (preview.items, preview.committed) = (items, committed);
        Ok((!preview.is_empty()).then_some(preview))
    }

    /// Undo the `selected` paths of `preview`. Unless `partial`, nothing is
    /// written when anything stands in the way.
    pub async fn undo(
        &self,
        preview: &UndoPreview,
        selected: &BTreeSet<String>,
        partial: bool,
    ) -> Result<UndoReport> {
        let mut report = UndoReport::default();
        for (path, why) in preview.conflicts() {
            report
                .not_restored
                .push((path.to_string(), why.to_string()));
        }
        let jobs: Vec<Job> = preview
            .items
            .iter()
            .filter(|item| selected.contains(&item.path))
            .filter_map(|item| {
                let to = match &item.step {
                    UndoStep::Write(content) => content.clone(),
                    UndoStep::Delete => Content::Absent,
                    _ => return None,
                };
                Some(Job {
                    path: item.path.clone(),
                    from: item.current.clone(),
                    to,
                })
            })
            .collect();
        let whole = jobs.len() == preview.items.len();

        // Alone in the working tree from here to the end.
        let root = self.root.clone();
        let (lock, jobs, stale) = self
            .with_repo(move |repo| {
                let lock = lock_worktree(repo, true, Duration::from_millis(500))?
                    .context("a task is running in this working tree: wait for it, or stop it")?;
                let mut stale = Vec::new();
                let mut good = Vec::new();
                for job in jobs {
                    match obstacle(repo, &root, &job) {
                        Some(why) => stale.push((job.path, why)),
                        None => good.push(job),
                    }
                }
                Ok((lock, good, stale))
            })
            .await?;
        report.not_restored.extend(stale);
        if jobs.is_empty() || (!partial && !report.not_restored.is_empty()) {
            if report.not_restored.is_empty() {
                return Ok(report);
            }
            let known: BTreeSet<String> =
                report.not_restored.iter().map(|(p, _)| p.clone()).collect();
            for job in jobs.into_iter().filter(|j| !known.contains(&j.path)) {
                let why = "nothing was written because of the conflicts";
                report.not_restored.push((job.path, why.to_string()));
            }
            return Ok(report);
        }

        // An undo can be undone: it has a checkpoint of its own.
        let label = format!("undo of: {}", preview.label);
        let applied = self
            .apply(OperationKind::Undo, preview.session, label, lock, jobs)
            .await?;
        let written = applied.written;
        report.checkpoint = Some(applied.checkpoint);
        let done = written.failed.is_none();
        self.store
            .end_operation(applied.operation, done, &applied.detail)
            .await?;
        if done && whole && report.not_restored.is_empty() {
            for id in &preview.checkpoints {
                self.store.set_status(*id, CheckpointStatus::Undone).await?;
            }
        }
        // Started again, a plan must not go on from changes that are undone.
        if !written.changes.is_empty() {
            for id in &preview.checkpoints {
                self.store.close_if_open(*id).await?;
            }
        }
        report.restored = written.changes.into_iter().map(|c| c.change.path).collect();
        report.files = written.files;
        report.not_restored.extend(written.failed);
        report.not_restored.extend(
            written
                .left
                .into_iter()
                .map(|path| (path, "not reached".to_string())),
        );
        if !report.restored.is_empty() {
            self.tell_model(format!(
                "[The user undid changes of yours. These files were put back as they were \
                 before: {}. Read a file again before you rely on what it holds.]",
                shown(&report.restored)
            ));
        }
        Ok(report)
    }

    /// Write `jobs`, with a checkpoint of their own and as an operation that
    /// the caller ends. The lock is given back when all is written.
    pub(super) async fn apply(
        &self,
        kind: OperationKind,
        session: Uuid,
        label: String,
        lock: WorktreeLock,
        jobs: Vec<Job>,
    ) -> Result<Applied> {
        let (limits, root) = (self.limits(), self.root.clone());
        let (checkpoint, jobs) = self
            .with_repo(move |repo| {
                let scope = repo.scope(&root);
                let mut cache = snapshot::Cache::new();
                let checkpoint = snapshot::take(repo, session, &label, &scope, limits, &mut cache)?;
                let mut before = BTreeMap::new();
                for job in &jobs {
                    let content = snapshot::before_edit(repo, &job.path).map_err(|e| anyhow!(e))?;
                    before.insert(job.path.clone(), content);
                }
                snapshot::write(repo, checkpoint.id, session, "before", None, &before)?;
                let jobs: Vec<(Job, Content)> = jobs
                    .into_iter()
                    .map(|job| {
                        let kept = before.remove(&job.path).unwrap_or(Content::Absent);
                        (job, kept)
                    })
                    .collect();
                Ok((checkpoint, jobs))
            })
            .await?;
        self.store.insert(&checkpoint).await?;
        let detail = json!({
            "paths": jobs
                .iter()
                .map(|(job, _)| json!({ "path": job.path, "from": job.from, "to": job.to }))
                .collect::<Vec<_>>(),
        });
        let operation = self
            .store
            .start_operation(kind, Some(checkpoint.id), &checkpoint.worktree, &detail)
            .await?;
        let (id, root) = (checkpoint.id, self.root.clone());
        let (written, lock) = self
            .with_repo(move |repo| {
                // Held to the end, whatever happens to the caller.
                let written = write_all(repo, &root, id, jobs);
                Ok((written, lock))
            })
            .await?;
        self.store.save_changes(&written.changes).await?;
        self.store.set_status(id, CheckpointStatus::Closed).await?;
        Ok(Applied {
            checkpoint: id,
            operation,
            detail,
            written,
            lock,
        })
    }

    /// Say what an operation left that never ended (GIT-25). Nothing is
    /// resumed.
    pub(super) async fn report_unfinished(&self) -> Result<Vec<String>> {
        let (top, _) = self.place().await?;
        let mut reports = Vec::new();
        for (id, kind, detail) in self.store.unfinished(&top).await? {
            // It may be running in another process.
            let running = self
                .with_repo(|repo| Ok(lock_worktree(repo, true, Duration::ZERO)?.is_none()))
                .await?;
            if running {
                continue;
            }
            let copy = detail.clone();
            let lines = self
                .with_repo(move |repo| {
                    let mut lines = Vec::new();
                    // A commit is there or it is not.
                    if let Some(old) = copy.get("head") {
                        let moved = repo.head()?.commit() != old.as_str();
                        lines.push(if moved {
                            "  HEAD has moved since: look at `git log`".to_string()
                        } else {
                            "  no commit was made; look at `git status`".to_string()
                        });
                    }
                    for entry in copy["paths"].as_array().into_iter().flatten() {
                        let Some(path) = entry["path"].as_str() else {
                            continue;
                        };
                        let content =
                            |key: &str| serde_json::from_value::<Content>(entry[key].clone()).ok();
                        let now = repo.content(path, false)?;
                        let state = match (content("from"), content("to")) {
                            (_, Some(to)) if now.is(&to) => "done",
                            (Some(from), _) if now.is(&from) => "not done",
                            (None, None) => "to check",
                            _ => "changed since",
                        };
                        lines.push(format!("  {path}: {state}"));
                    }
                    Ok(lines)
                })
                .await?;
            reports.push(format!(
                "A git {kind} did not end last time. Nothing was resumed.\n{}",
                lines.join("\n")
            ));
            self.store.end_operation(id, false, &detail).await?;
        }
        Ok(reports)
    }
}

/// `names` in a sentence.
pub(super) fn shown(names: &[String]) -> String {
    let clean = |name: &String| name.replace(|c: char| c.is_control(), "?");
    names.iter().map(clean).collect::<Vec<_>>().join(", ")
}

/// The step for each path, and the paths that are in a commit by now.
/// `then` is the commit the first checkpoint was taken on.
fn steps(
    repo: &Repo,
    chains: BTreeMap<String, Vec<RecordedChange>>,
    then: Option<&str>,
) -> Result<(Vec<UndoItem>, Vec<String>)> {
    let paths: Vec<String> = chains.keys().cloned().collect();
    let was_committed = repo
        .checked_out(then, &paths, false)
        .map_err(|e| anyhow!(e))?;
    let head = repo.head()?;
    let is_committed = repo
        .checked_out(head.commit(), &paths, false)
        .map_err(|e| anyhow!(e))?;
    let mut items = Vec::new();
    let mut committed = Vec::new();
    for (path, mut rows) in chains {
        // Changes after a commit start from what it holds (GIT-35).
        let (in_commit, held) = (is_committed.get(&path), was_committed.get(&path));
        let from_commit = |row: &RecordedChange| {
            in_commit.is_some_and(|now| {
                row.change.before.is(now) && held.is_none_or(|then| !then.is(now))
            })
        };
        let last = (1..rows.len())
            .rev()
            .find(|&i| rows[i - 1].committed_in.is_some() || from_commit(&rows[i]));
        if let Some(at) = last {
            committed.push(path.clone());
            rows.drain(..at);
        }
        let marked = rows.last().is_some_and(|row| row.committed_in.is_some());
        let Some(change) = rows.into_iter().map(|row| row.change).reduce(Change::then) else {
            continue;
        };
        let current = repo.content(&path, false)?;
        // What the last commit holds now and did not hold then.
        let holds =
            |commit: &BTreeMap<String, Content>| commit.get(&path).is_some_and(|c| c.is(&current));
        let in_head = current.is(&change.after) && holds(&is_committed) && !holds(&was_committed);
        if (marked || in_head) && !current.is(&change.before) {
            if last.is_none() {
                committed.push(path);
            }
            continue;
        }
        let mut step = undo_step(&change, &current);
        let mut yours = false;
        if let Some(edits) = change.discarded.as_ref().filter(|edits| {
            !step_is_possible(&step) && current.is(&change.after) && !current.is(edits)
        }) {
            let wanted = Change {
                before: edits.clone(),
                broken: false,
                ..change.clone()
            };
            let back = undo_step(&wanted, &current);
            if step_is_possible(&back) {
                (step, yours) = (back, true);
            }
        }
        if step == UndoStep::Nothing {
            continue;
        }
        items.push(UndoItem {
            path,
            step,
            observed: change.source == Source::Shell,
            yours,
            current,
        });
    }
    Ok((items, committed))
}

/// Why a job cannot be done now.
pub(super) fn obstacle(repo: &Repo, root: &Path, job: &Job) -> Option<String> {
    let file = repo.absolute(&job.path);
    let parent = file.parent().unwrap_or(repo.top());
    let root = resolve_in(".", root);
    if resolve_in(&parent.to_string_lossy(), repo.top()) != parent {
        return Some("a directory above it is now a link".to_string());
    }
    if !file.starts_with(&root) {
        return Some("it is outside the working directory".to_string());
    }
    match repo.content(&job.path, false) {
        Ok(now) if now.is(&job.from) => None,
        Ok(_) => Some("it changed since the preview".to_string()),
        Err(e) => Some(e.to_string()),
    }
}

#[derive(Default)]
pub(super) struct Written {
    pub changes: Vec<RecordedChange>,
    pub files: Vec<PathBuf>,
    pub failed: Option<(String, String)>,
    pub left: Vec<String>,
}

fn write_all(repo: &Repo, root: &Path, checkpoint: Uuid, jobs: Vec<(Job, Content)>) -> Written {
    let mut written = Written::default();
    let mut jobs = jobs.into_iter();
    for (job, before) in jobs.by_ref() {
        let result = match obstacle(repo, root, &job) {
            Some(why) => Err(anyhow!(why)),
            None => put(repo, &job.path, &job.to),
        };
        if let Err(e) = result {
            written.failed = Some((job.path, format!("{e:#}")));
            break;
        }
        written.files.push(repo.absolute(&job.path));
        written.changes.push(RecordedChange {
            checkpoint,
            change: Change {
                path: job.path,
                before,
                after: job.to,
                source: Source::Tool,
                broken: false,
                discarded: None,
            },
            outside_scope: false,
            plan_task_id: None,
            committed_in: None,
        });
    }
    written.left = jobs.map(|(job, _)| job.path).collect();
    written
}

/// Give `path` this content, in one step for whoever reads it.
pub(super) fn put(repo: &Repo, path: &str, content: &Content) -> Result<()> {
    let file = repo.absolute(path);
    match content {
        Content::Absent => {
            std::fs::remove_file(&file)?;
        }
        Content::NotKept { .. } => bail!("its earlier content was not kept"),
        Content::File { blob, executable } => {
            let bytes = repo.blob(blob)?;
            let dir = file.parent().unwrap_or(repo.top());
            std::fs::create_dir_all(dir)?;
            let mut new = tempfile::Builder::new()
                .prefix(".crustly-undo-")
                .tempfile_in(dir)?;
            new.write_all(&bytes)?;
            set_mode(new.path(), &file, *executable)?;
            new.as_file().sync_all()?;
            new.persist(&file)?;
        }
        Content::Link { blob } => {
            let target = repo.blob(blob)?;
            let dir = file.parent().unwrap_or(repo.top());
            std::fs::create_dir_all(dir)?;
            let new = dir.join(format!(".crustly-undo-{:08x}", rand::random::<u32>()));
            link(&target, &new)?;
            std::fs::rename(&new, &file).inspect_err(|_| {
                let _ = std::fs::remove_file(&new);
            })?;
        }
    }
    let now = repo.content(path, false)?;
    if !now.is(content) {
        bail!("it does not hold what was written");
    }
    Ok(())
}

/// The permissions of the file being replaced, or the usual ones, with the
/// executable bits as they were.
#[cfg(unix)]
fn set_mode(new: &Path, old: &Path, executable: bool) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let known = std::fs::symlink_metadata(old).ok().filter(|m| m.is_file());
    let mode = known.map_or(0o644, |m| m.permissions().mode() & 0o777);
    let mode = if executable {
        // Whoever may read may run.
        mode | (mode & 0o444) >> 2
    } else {
        mode & !0o111
    };
    std::fs::set_permissions(new, std::fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn set_mode(_: &Path, _: &Path, _: bool) -> std::io::Result<()> {
    Ok(())
}

#[cfg(unix)]
fn link(target: &[u8], at: &Path) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    std::os::unix::fs::symlink(std::ffi::OsStr::from_bytes(target), at)
}

#[cfg(windows)]
fn link(target: &[u8], at: &Path) -> std::io::Result<()> {
    let target = String::from_utf8_lossy(target).replace('/', "\\");
    std::os::windows::fs::symlink_file(target, at)
}

#[cfg(test)]
mod tests;
