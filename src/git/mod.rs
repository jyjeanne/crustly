//! Checkpoints, undo and commits (docs/git-checkpoints.md, ADR 0012).
//!
//! [`GitService`] is the entry point. Everything read or stored goes through
//! libgit2; the `git` program is started in one place only, `exec`, for the
//! final `git commit`. Nothing here calls a model.

pub mod exec;
pub mod loss;
pub mod message;
pub mod plan;
pub mod policy;
pub mod repo;
pub mod report;
pub mod revert;
pub mod snapshot;
#[cfg(test)]
pub(crate) mod test_support;
pub mod undo;
pub mod wrapper;

use crate::config::GitConfig;
use crate::db::repository::GitRepository;
use crate::llm::agent::edit_set::{recorder::TaskRecorder, Change};
use anyhow::{anyhow, Context, Result};
use repo::{HeadState, Repo};
use serde::Serialize;
use snapshot::Limits;
use std::collections::{BTreeMap, HashMap};
use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use uuid::Uuid;

/// An open checkpoint older than this belongs to a process that ended.
const STALE_AFTER_SECS: i64 = 24 * 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckpointStatus {
    /// Its task, or its plan, is not over.
    Open,
    Closed,
    Undone,
}

/// What is needed to go back to the state before a task.
#[derive(Debug, Clone, Serialize)]
pub struct Checkpoint {
    pub id: Uuid,
    pub session_id: Uuid,
    pub plan_id: Option<Uuid>,
    /// Refs are shared between linked worktrees; undo is not.
    pub worktree: PathBuf,
    pub head: HeadState,
    pub label: String,
    /// Paths that were not captured. Empty means complete.
    pub missing: Vec<String>,
    pub status: CheckpointStatus,
    pub created_at: i64,
}

/// A change as it is stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecordedChange {
    pub checkpoint: Uuid,
    #[serde(flatten)]
    pub change: Change,
    /// Written by the editor outside the list of the approved proposal.
    pub outside_scope: bool,
    pub plan_task_id: Option<Uuid>,
    pub committed_in: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationKind {
    Undo,
    Commit,
    Revert,
}

impl OperationKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Undo => "undo",
            Self::Commit => "commit",
            Self::Revert => "revert",
        }
    }
}

/// The plan or proposal a request belongs to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlanStep {
    pub plan_id: Option<Uuid>,
    pub task_id: Option<Uuid>,
}

/// A line of `/git checkpoints`.
#[derive(Debug, Clone, Serialize)]
pub struct CheckpointInfo {
    #[serde(flatten)]
    pub checkpoint: Checkpoint,
    pub files: usize,
}

/// Held while something works on the files of a working tree; freed by the
/// system if the process dies.
pub struct WorktreeLock {
    file: File,
}

pub struct GitService {
    store: GitRepository,
    config: GitConfig,
    /// The session's working directory.
    root: PathBuf,
    /// The `crustly` program to put in front of git, when it is known.
    program: Option<PathBuf>,
    /// The user was told why there are no checkpoints.
    told: AtomicBool,
    /// Said to the user with the next answer.
    notices: Mutex<Vec<String>>,
    /// Said to the model with the next request (GIT-37).
    for_model: Mutex<Vec<String>>,
}

impl GitService {
    pub fn new(pool: crate::db::Pool, config: GitConfig, root: PathBuf) -> Self {
        Self {
            store: GitRepository::new(pool),
            config,
            root,
            program: None,
            told: AtomicBool::new(false),
            notices: Mutex::default(),
            for_model: Mutex::default(),
        }
    }

    /// The program that stands in for `git` in the agent's processes (§8.1).
    pub fn with_wrapper(mut self, program: Option<PathBuf>) -> Self {
        self.program = program;
        self
    }

    pub fn config(&self) -> &GitConfig {
        &self.config
    }

    pub fn checkpoints_on(&self) -> bool {
        self.config.checkpoints_enabled()
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn store(&self) -> &GitRepository {
        &self.store
    }

    pub(crate) fn limits(&self) -> Limits {
        Limits {
            max_file: self.config.checkpoint.max_untracked_file,
            max_total: self.config.checkpoint.max_total,
        }
    }

    /// What records the changes of one task.
    pub fn recorder(
        self: &Arc<Self>,
        session: Uuid,
        step: PlanStep,
        label: &str,
    ) -> Arc<TaskRecorder> {
        TaskRecorder::new(self.clone(), session, step, label)
    }

    /// The variables of a process started for the agent: `git` is first our
    /// own program there.
    pub fn process_env(&self) -> HashMap<String, String> {
        self.program
            .as_deref()
            .and_then(|program| wrapper::environment(program, &self.root))
            .unwrap_or_default()
    }

    /// Say once that there are no checkpoints here.
    pub(crate) fn tell_unavailable(&self, why: &str) {
        tracing::info!("No checkpoints: {why}");
        if !self.told.swap(true, Ordering::Relaxed) {
            self.notify(format!(
                "No checkpoints here: {why}. Changes cannot be undone."
            ));
        }
    }

    pub fn notify(&self, notice: String) {
        lock(&self.notices).push(notice);
    }

    pub fn take_notices(&self) -> Vec<String> {
        std::mem::take(&mut *lock(&self.notices))
    }

    pub(crate) fn tell_model(&self, text: String) {
        lock(&self.for_model).push(text);
    }

    /// What the model must know about files that changed under it.
    pub fn take_for_model(&self) -> Vec<String> {
        std::mem::take(&mut *lock(&self.for_model))
    }

    /// Run `work` on the repository, away from the async threads.
    pub(crate) async fn with_repo<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Repo) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let root = self.root.clone();
        tokio::task::spawn_blocking(move || {
            let repo = Repo::open(&root).map_err(|e| anyhow!(e))?;
            work(&repo)
        })
        .await
        .context("a git task ended abnormally")?
    }

    /// The working tree and `HEAD`.
    pub(crate) async fn place(&self) -> Result<(PathBuf, HeadState)> {
        self.with_repo(|repo| Ok((repo.top().to_path_buf(), repo.head()?)))
            .await
    }

    /// The session `/git` is about when none is given: the one that made the
    /// last checkpoint here.
    pub async fn last_session(&self) -> Result<Option<Uuid>> {
        let (top, _) = self.place().await?;
        let all = self.store.checkpoints(&top).await?;
        Ok(all.last().map(|c| c.session_id))
    }

    /// The checkpoints of this working tree, newest first.
    pub async fn checkpoints(&self) -> Result<Vec<CheckpointInfo>> {
        let (top, _) = self.place().await?;
        let mut found = Vec::new();
        for checkpoint in self.store.checkpoints(&top).await?.into_iter().rev() {
            let files = self.store.changes_of(checkpoint.id).await?.len();
            found.push(CheckpointInfo { checkpoint, files });
        }
        Ok(found)
    }

    /// A checkpoint the user asked for.
    pub async fn checkpoint(self: &Arc<Self>, session: Uuid, label: &str) -> Result<Checkpoint> {
        let label = if label.trim().is_empty() {
            "manual"
        } else {
            label.trim()
        };
        let recorder = self.recorder(session, PlanStep::default(), label);
        let checkpoint = recorder.checkpoint_now().await?;
        recorder.close().await;
        Ok(checkpoint)
    }

    /// Clean up, and report what a killed process left (GIT-25, GIT-27).
    pub async fn startup(&self) -> Result<Vec<String>> {
        if Repo::open(&self.root).is_err() {
            return Ok(Vec::new());
        }
        let unfinished = self.report_unfinished().await?;
        self.retire().await?;
        Ok(unfinished)
    }

    /// Remove old checkpoints (§5.7).
    pub(crate) async fn retire(&self) -> Result<()> {
        let (top, _) = self.place().await?;
        let now = chrono::Utc::now().timestamp();
        let max_age = i64::try_from(self.config.checkpoint.max_age_days)
            .unwrap_or(i64::MAX / 86_400)
            .saturating_mul(86_400);
        let max_count = usize::try_from(self.config.checkpoint.max_count).unwrap_or(usize::MAX);
        let mut all = self.store.checkpoints(&top).await?;
        let mut kept = vec![false; all.len()];
        let mut latest = HashMap::new();
        for (i, checkpoint) in all.iter_mut().enumerate() {
            latest.insert(checkpoint.session_id, i);
            let planned = match checkpoint.plan_id {
                Some(plan) => self.store.plan_is_unfinished(plan).await?,
                None => false,
            };
            let running = checkpoint.status == CheckpointStatus::Open
                && now - checkpoint.created_at < STALE_AFTER_SECS;
            if checkpoint.status == CheckpointStatus::Open && !planned && !running {
                checkpoint.status = CheckpointStatus::Closed;
                self.store
                    .set_status(checkpoint.id, CheckpointStatus::Closed)
                    .await?;
            }
            kept[i] = planned || running;
        }
        for i in latest.into_values() {
            kept[i] = true;
        }
        let mut count = kept.iter().filter(|k| **k).count();
        for (i, checkpoint) in all.iter().enumerate().rev() {
            if !kept[i] && count < max_count && now - checkpoint.created_at <= max_age {
                kept[i] = true;
                count += 1;
            }
        }
        let mut expired: Vec<Uuid> = Vec::new();
        for (checkpoint, _) in all.iter().zip(&kept).filter(|(_, kept)| !**kept) {
            self.store.delete(checkpoint.id).await?;
            expired.push(checkpoint.id);
        }
        // Refs whose row is gone, for example with its session.
        let stored = self.with_repo(|repo| Ok(snapshot::stored(repo)?)).await?;
        for (id, time) in stored {
            if now - time > max_age && !self.store.exists(id).await? {
                expired.push(id);
            }
        }
        if expired.is_empty() {
            return Ok(());
        }
        tracing::info!("Removing {} old checkpoint(s)", expired.len());
        self.with_repo(move |repo| {
            for id in expired {
                snapshot::remove(repo, id)?;
            }
            Ok(())
        })
        .await
    }

    /// The paths of a session with their recorded changes, oldest first.
    pub(crate) async fn chains(
        &self,
        session: Uuid,
        worktree: &Path,
    ) -> Result<BTreeMap<String, Vec<RecordedChange>>> {
        let mut chains: BTreeMap<String, Vec<RecordedChange>> = BTreeMap::new();
        for change in self.store.changes(session, worktree).await? {
            chains
                .entry(change.change.path.clone())
                .or_default()
                .push(change);
        }
        Ok(chains)
    }
}

impl Drop for WorktreeLock {
    /// Closing the file is not enough: a process that another thread is
    /// starting has a copy, and the lock lasts as long as any copy is open.
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// Lock the files of a working tree: shared by the tasks that write there,
/// held alone by undo and commit (GIT-23). `Ok(None)` when it is taken.
pub(crate) fn lock_worktree(
    repo: &Repo,
    alone: bool,
    wait: Duration,
) -> Result<Option<WorktreeLock>> {
    let path = repo.git_dir().join("crustly.lock");
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&path)
        .with_context(|| path.display().to_string())?;
    let until = std::time::Instant::now() + wait;
    loop {
        let result = if alone {
            file.try_lock()
        } else {
            file.try_lock_shared()
        };
        match result {
            Ok(()) => return Ok(Some(WorktreeLock { file })),
            Err(TryLockError::WouldBlock) if std::time::Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(TryLockError::WouldBlock) => return Ok(None),
            // The file system has no locks: go on without.
            Err(TryLockError::Error(e)) if e.kind() == std::io::ErrorKind::Unsupported => {
                tracing::warn!("{}: {e}", path.display());
                return Ok(Some(WorktreeLock { file }));
            }
            Err(TryLockError::Error(e)) => {
                return Err(e).with_context(|| path.display().to_string())
            }
        }
    }
}

#[cfg(test)]
mod tests;
