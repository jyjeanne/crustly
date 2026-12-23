//! Taking the checkpoint of a task and recording what its calls change
//! (docs/git-checkpoints.md §5.3, §5.4).

use super::{Change, Content, Source};
use crate::git::policy::GitClass;
use crate::git::repo::{Refs, Repo};
use crate::git::snapshot::{self, Cache, Capture, Stamp};
use crate::git::{
    lock as lock_std, lock_worktree, Checkpoint, CheckpointStatus, GitService, PlanStep,
    RecordedChange, WorktreeLock,
};
use crate::llm::agent::authorization::EditScope;
use anyhow::{anyhow, Result};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, OwnedMutexGuard};
use uuid::Uuid;

/// How long a task waits for an undo or a commit to end.
const LOCK_WAIT: Duration = Duration::from_secs(3);
const LABEL_CHARS: usize = 80;
/// How long a command in the background is followed. It may be a server that
/// never ends, and must not keep the user from committing.
const BACKGROUND_LIMIT: Duration = Duration::from_secs(60);

/// What a call may write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Writes {
    /// These files (absolute, resolved).
    Files(Vec<PathBuf>),
    /// Anything: it is a command.
    Anything {
        /// The worst git operation the call was permitted to do.
        git: Option<GitClass>,
        /// Commits it may leave without a branch.
        tips: BTreeSet<String>,
    },
}

/// Records one task: a request with its sub-agents, or a whole plan.
pub struct TaskRecorder {
    git: Arc<GitService>,
    session: Uuid,
    plan_id: Option<Uuid>,
    /// The plan's task being worked on.
    task: std::sync::Mutex<Option<Uuid>>,
    label: String,
    state: Arc<Mutex<State>>,
    held: std::sync::Mutex<Held>,
}

/// The lock that keeps undo and commit away while files may be written.
#[derive(Default)]
struct Held {
    lock: Option<WorktreeLock>,
    /// Background sub-agents that may still write.
    background: usize,
    /// The request itself is over.
    closed: bool,
}

impl Held {
    fn release_if_done(&mut self) {
        if self.closed && self.background == 0 {
            self.lock = None;
        }
    }
}

/// Held by a background sub-agent as long as it runs: the working tree stays
/// locked after the request that started it.
pub struct InBackground(Arc<TaskRecorder>);

impl Drop for InBackground {
    fn drop(&mut self) {
        let mut held = lock_std(&self.0.held);
        held.background -= 1;
        held.release_if_done();
    }
}

#[derive(Default)]
struct State {
    /// The user goes on without a checkpoint, or there can be none.
    off: bool,
    checkpoint: Option<Checkpoint>,
    changes: BTreeMap<String, RecordedChange>,
    /// When each path was last recorded, by `clock`.
    versions: HashMap<String, u64>,
    clock: u64,
    /// What the `before` ref holds.
    before: BTreeMap<String, Content>,
    /// What the user wrote over recorded changes, as last kept in the `edits`
    /// ref.
    edits: BTreeMap<String, Content>,
    cache: Cache,
}

/// The state just before a call. Recording ends with it: when the call is
/// cancelled, by dropping it.
pub struct Recording {
    recorder: Arc<TaskRecorder>,
    start: Option<Start>,
}

struct Start {
    clock: u64,
    at: i64,
    writes: Before,
    scope: Option<Arc<EditScope>>,
}

enum Before {
    Files(Vec<(String, Content)>),
    Anything {
        capture: Capture,
        head: Option<String>,
        refs: Refs,
        scope: String,
        git: Option<GitClass>,
    },
}

impl TaskRecorder {
    pub(crate) fn new(
        git: Arc<GitService>,
        session: Uuid,
        step: PlanStep,
        label: &str,
    ) -> Arc<Self> {
        let line = label.trim().lines().next().unwrap_or_default();
        Arc::new(Self {
            git,
            session,
            plan_id: step.plan_id,
            task: std::sync::Mutex::new(step.task_id),
            label: line.chars().take(LABEL_CHARS).collect(),
            state: Arc::default(),
            held: Default::default(),
        })
    }

    /// A background sub-agent begins to work on this task.
    pub fn in_background(self: &Arc<Self>) -> InBackground {
        lock_std(&self.held).background += 1;
        InBackground(self.clone())
    }

    /// Another task of the plan begins.
    pub fn set_task(&self, task: Uuid) {
        *lock_std(&self.task) = Some(task);
    }

    /// Go on without a checkpoint for the rest of the task: the user said
    /// so.
    pub async fn go_on_without(&self) {
        self.state.lock().await.off = true;
    }

    /// Take the checkpoint without a call to record.
    pub async fn checkpoint_now(&self) -> Result<Checkpoint> {
        let state = self.open(self.state.clone().lock_owned().await).await?;
        state
            .checkpoint
            .clone()
            .ok_or_else(|| anyhow!("there is no git repository to use"))
    }

    pub async fn checkpoint(&self) -> Option<Checkpoint> {
        self.state.lock().await.checkpoint.clone()
    }

    /// What was recorded so far.
    pub async fn changes(&self) -> Vec<RecordedChange> {
        self.state.lock().await.changes.values().cloned().collect()
    }

    /// The task is over, but for what runs in the background. A plan goes on
    /// with its next step.
    pub async fn close(&self) {
        let state = self.state.lock().await;
        {
            let mut held = lock_std(&self.held);
            held.closed = true;
            held.release_if_done();
        }
        if self.plan_id.is_some() {
            return;
        }
        if let Some(checkpoint) = &state.checkpoint {
            let closed = self
                .git
                .store()
                .set_status(checkpoint.id, CheckpointStatus::Closed);
            if let Err(e) = closed.await {
                tracing::warn!("Could not close checkpoint {}: {e:#}", checkpoint.id);
            }
        }
    }

    /// Make sure there is a checkpoint and the working tree is locked, unless
    /// recording is off.
    async fn open(&self, mut state: OwnedMutexGuard<State>) -> Result<OwnedMutexGuard<State>> {
        let locked = lock_std(&self.held).lock.is_some();
        if state.off || (state.checkpoint.is_some() && locked) {
            return Ok(state);
        }
        let root = self.git.root().to_path_buf();
        let opened = tokio::task::spawn_blocking(move || {
            Repo::open(&root).map(|repo| repo.top().to_path_buf())
        })
        .await?;
        let worktree = match opened {
            Ok(top) => top,
            Err(why) => {
                self.git.tell_unavailable(&why);
                state.off = true;
                return Ok(state);
            }
        };
        let store = self.git.store();
        // While it was not locked, there may have been a commit.
        let known = match (state.checkpoint.take(), self.plan_id) {
            // An undo closes a plan's checkpoint.
            (_, Some(plan)) => store.open_for_plan(plan, &worktree).await?,
            (checkpoint, None) => checkpoint,
        };
        state.changes.clear();
        state.before.clear();
        let (session, plan_id, label) = (self.session, self.plan_id, self.label.clone());
        let (root, limits) = (self.git.root().to_path_buf(), self.git.limits());
        let started = std::time::Instant::now();
        let lock = self
            .git
            .with_repo(|repo| lock_worktree(repo, false, LOCK_WAIT))
            .await?
            .ok_or_else(|| anyhow!("an undo or a commit is running in this working tree"))?;
        if let Some(checkpoint) = known {
            for change in store.changes_of(checkpoint.id).await? {
                let path = change.change.path.clone();
                state
                    .before
                    .insert(path.clone(), change.change.before.clone());
                // What is committed is done with: a later change of the file
                // starts from there.
                if change.committed_in.is_none() {
                    state.changes.insert(path, change);
                }
            }
            state.checkpoint = Some(checkpoint);
            lock_std(&self.held).lock = Some(lock);
            return Ok(state);
        }
        let mut state = tokio::task::spawn_blocking(move || -> Result<_> {
            let repo = Repo::open(&root).map_err(|e| anyhow!(e))?;
            let scope = repo.scope(&root);
            let mut checkpoint =
                snapshot::take(&repo, session, &label, &scope, limits, &mut state.cache)?;
            checkpoint.plan_id = plan_id;
            state.checkpoint = Some(checkpoint);
            Ok(state)
        })
        .await??;
        if let Some(checkpoint) = state.checkpoint.clone() {
            if let Err(e) = store.insert(&checkpoint).await {
                state.checkpoint = None;
                let id = checkpoint.id;
                let removed = self
                    .git
                    .with_repo(move |repo| Ok(snapshot::remove(repo, id)?));
                let _ = removed.await;
                return Err(e);
            }
            tracing::info!(
                "Checkpoint {} taken in {:?}, {} path(s) missing",
                checkpoint.id,
                started.elapsed(),
                checkpoint.missing.len()
            );
        }
        lock_std(&self.held).lock = Some(lock);
        Ok(state)
    }

    /// Take the checkpoint if there is none yet, and store what the call may
    /// overwrite. `None` when nothing is recorded; an error when the state
    /// could not be kept, and the call must not run on its own.
    pub async fn begin(
        self: &Arc<Self>,
        writes: Writes,
        scope: Option<Arc<EditScope>>,
    ) -> Result<Option<Recording>> {
        let mut state = self.open(self.state.clone().lock_owned().await).await?;
        let Some(checkpoint) = state.checkpoint.clone().filter(|_| !state.off) else {
            return Ok(None);
        };
        let (root, limits) = (self.git.root().to_path_buf(), self.git.limits());
        let session = self.session;
        let (clock, writes) = tokio::task::spawn_blocking(move || -> Result<_> {
            let repo = Repo::open(&root).map_err(|e| anyhow!(e))?;
            let mut kept = Vec::new();
            let writes = match writes {
                Writes::Files(paths) => {
                    let mut files = Vec::new();
                    for path in paths {
                        // Outside the repository nothing can be kept.
                        let Some(path) = repo.relative(&path) else {
                            continue;
                        };
                        let content =
                            snapshot::before_edit(&repo, &path).map_err(|e| anyhow!(e))?;
                        kept.push((path.clone(), content.clone()));
                        files.push((path, content));
                    }
                    Before::Files(files)
                }
                Writes::Anything { git, tips } => {
                    // A permitted loss may concern the whole repository.
                    let whole = git >= Some(GitClass::Destructive);
                    let scope = if whole {
                        String::new()
                    } else {
                        repo.scope(&root)
                    };
                    snapshot::pin(&repo, checkpoint.id, &tips)?;
                    let capture = snapshot::capture(&repo, &scope, limits, &mut state.cache)
                        .map_err(|e| anyhow!(e))?;
                    let files = capture.files.iter();
                    kept.extend(files.map(|(p, f)| (p.clone(), f.content.clone())));
                    Before::Anything {
                        capture,
                        head: repo.head()?.commit().map(String::from),
                        refs: repo.refs()?,
                        scope,
                        git,
                    }
                }
            };
            keep(&repo, &mut state, checkpoint.id, session, kept)?;
            Ok((state.clock, writes))
        })
        .await??;
        Ok(Some(Recording {
            recorder: self.clone(),
            start: Some(Start {
                clock,
                at: chrono::Utc::now().timestamp(),
                writes,
                scope,
            }),
        }))
    }

    /// Compare with the state before the call, and store what changed.
    async fn finish(&self, start: Start) -> Result<Vec<String>> {
        let mut state = self.state.clone().lock_owned().await;
        let Some(checkpoint) = state.checkpoint.clone() else {
            return Ok(Vec::new());
        };
        let (root, session) = (self.git.root().to_path_buf(), self.session);
        let (task, limits) = (*lock_std(&self.task), self.git.limits());
        let (changed, notes) = tokio::task::spawn_blocking(move || -> Result<_> {
            let repo = Repo::open(&root).map_err(|e| anyhow!(e))?;
            let mut notes = Vec::new();
            let changes = match start.writes {
                Before::Files(files) => written(&repo, files)?,
                Before::Anything {
                    capture,
                    head,
                    refs,
                    scope,
                    git,
                } => {
                    let seen = Seen {
                        capture,
                        head,
                        scope,
                        at: start.at,
                        clock: start.clock,
                    };
                    let changes =
                        observed(&repo, &mut state, seen, limits.max_total, git, &mut notes)?;
                    let kept = changes.iter();
                    let kept = kept.map(|c| (c.path.clone(), c.before.clone())).collect();
                    keep(&repo, &mut state, checkpoint.id, session, kept)?;
                    compare_refs(&repo, checkpoint.id, &refs, git, &mut notes)?;
                    changes
                }
            };
            state.clock += 1;
            let clock = state.clock;
            let mut changed = Vec::new();
            for change in changes {
                let path = change.path.clone();
                let (change, outside) = match state.changes.remove(&path) {
                    Some(earlier) => (earlier.change.then(change), earlier.outside_scope),
                    None => (change, false),
                };
                let unplanned = start
                    .scope
                    .as_ref()
                    .is_some_and(|s| s.operation(&repo.absolute(&path)).is_none());
                let recorded = RecordedChange {
                    checkpoint: checkpoint.id,
                    change,
                    outside_scope: outside || unplanned,
                    plan_task_id: task,
                    committed_in: None,
                };
                changed.push(recorded.clone());
                state.versions.insert(path.clone(), clock);
                state.changes.insert(path, recorded);
            }
            Ok((changed, notes))
        })
        .await??;
        self.git.store().save_changes(&changed).await?;
        Ok(notes)
    }
}

impl Recording {
    /// The call ended: record its changes. Returns what the user and the
    /// model must know at once (GIT-61).
    pub async fn finish(mut self) -> Vec<String> {
        let Some(start) = self.start.take() else {
            return Vec::new();
        };
        match self.recorder.clone().finish(start).await {
            Ok(notes) => notes,
            Err(e) => {
                tracing::error!("Changes were not recorded: {e:#}");
                vec![format!(
                    "The changes of this call were not recorded and cannot be undone: {e:#}"
                )]
            }
        }
    }
}

impl Recording {
    /// The call left a command running: its changes are recorded when it
    /// `ended`, or after [`BACKGROUND_LIMIT`]. Undo and commit wait as long.
    pub fn finish_after(self, ended: impl Future<Output = ()> + Send + 'static) {
        let working = self.recorder.in_background();
        tokio::spawn(async move {
            let _ = tokio::time::timeout(BACKGROUND_LIMIT, ended).await;
            let git = self.recorder.git.clone();
            for note in self.finish().await {
                git.notify(format!("⚠️ {note}"));
            }
            drop(working);
        });
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        // The call was cancelled midway: what it wrote is ours all the same.
        if let (Some(start), Ok(runtime)) =
            (self.start.take(), tokio::runtime::Handle::try_current())
        {
            let recorder = self.recorder.clone();
            runtime.spawn(async move {
                if let Err(e) = recorder.finish(start).await {
                    tracing::error!("Changes were not recorded: {e:#}");
                }
            });
        }
    }
}

/// Put contents in the `before` ref. A path that has a recorded change keeps
/// the first one: it is what undo restores. What the user made of the file
/// since goes to the `edits` ref.
fn keep(
    repo: &Repo,
    state: &mut State,
    id: Uuid,
    session: Uuid,
    contents: Vec<(String, Content)>,
) -> Result<()> {
    let mut any = false;
    let mut edits = BTreeMap::new();
    for (path, content) in contents {
        let has_bytes = matches!(content, Content::File { .. } | Content::Link { .. });
        if let Some(recorded) = state.changes.get(&path) {
            let edited = has_bytes && !recorded.change.after.is(&content);
            if edited && state.edits.get(&path) != Some(&content) {
                edits.insert(path, content);
            }
            continue;
        }
        if state.before.get(&path) == Some(&content) {
            continue;
        }
        any |= has_bytes;
        state.before.insert(path, content);
    }
    if !edits.is_empty() {
        // On top of the ones before, which stay reachable.
        let earlier = snapshot::tip(repo, id, "edits");
        snapshot::write(repo, id, session, "edits", earlier.as_deref(), &edits)?;
        state.edits.extend(edits);
    }
    if any {
        snapshot::write(repo, id, session, "before", None, &state.before)?;
    }
    Ok(())
}

fn written(repo: &Repo, files: Vec<(String, Content)>) -> Result<Vec<Change>> {
    let mut changes = Vec::new();
    for (path, before) in files {
        let after = repo.content(&path, false)?;
        if !after.is(&before) {
            changes.push(Change {
                path,
                before,
                after,
                source: Source::Tool,
                broken: false,
                discarded: None,
            });
        }
    }
    Ok(changes)
}

struct Seen {
    capture: Capture,
    head: Option<String>,
    scope: String,
    at: i64,
    clock: u64,
}

/// What a command changed, from the dirty files before and after it.
fn observed(
    repo: &Repo,
    state: &mut State,
    seen: Seen,
    max_read: u64,
    git: Option<GitClass>,
    notes: &mut Vec<String>,
) -> Result<Vec<Change>> {
    let error = |e: git2::Error| anyhow!(e.message().to_string());
    let (dirty, _) = repo.dirty(&seen.scope).map_err(error)?;
    let head = repo.head()?.commit().map(String::from);
    let mut paths: BTreeSet<&String> = dirty.keys().collect();
    paths.extend(seen.capture.files.keys());

    // The content of each path now, where it may differ.
    let mut now = Vec::new();
    for path in paths {
        let stamp = Stamp::of(repo, path);
        let before = seen.capture.files.get(path);
        let content = match before {
            Some(file)
                if file.stamp == stamp && matches!(file.content, Content::NotKept { .. }) =>
            {
                continue
            }
            _ if stamp.is_some_and(|s| s.is_larger_than(max_read)) => Content::NotKept {
                blob: None,
                why: "too large".to_string(),
            },
            _ => snapshot::read(repo, path, stamp, false, &mut state.cache)
                .map_err(|e| anyhow!(e))?,
        };
        now.push((path.clone(), content, stamp));
    }

    // Files that were clean held what git had checked out.
    let clean: Vec<String> = now
        .iter()
        .filter(|(path, ..)| !seen.capture.files.contains_key(path))
        .map(|(path, ..)| path.clone())
        .collect();
    let mut was_clean = repo
        .checked_out(seen.head.as_deref(), &clean, true)
        .map_err(|e| anyhow!(e))?;
    // A file that is new to git may have been there, ignored.
    let rules_changed = seen.head != head
        || now.iter().any(|(path, content, _)| {
            let is_rule = path.rsplit('/').next() == Some(".gitignore");
            let before = seen.capture.files.get(path).map(|f| &f.content);
            is_rule && before.is_none_or(|b| !b.is(content))
        });

    let mut changes = Vec::new();
    let mut lost = Vec::new();
    for (path, after, stamp) in now {
        let captured = seen.capture.files.get(&path);
        let touched = stamp
            .and_then(|s| s.changed_secs())
            .is_none_or(|changed| changed >= seen.at);
        let mut before = match captured {
            Some(file) => file.content.clone(),
            None => was_clean.remove(&path).unwrap_or(Content::Absent),
        };
        if captured.is_none() && before == Content::Absent && rules_changed {
            if !touched {
                continue;
            }
            before = Content::NotKept {
                blob: None,
                why: "it may have been ignored before".to_string(),
            };
        }
        // Another agent of this task wrote it meanwhile, and recorded that.
        let meanwhile = state.versions.get(&path).is_some_and(|v| *v > seen.clock);
        if meanwhile {
            if let Some(recorded) = state.changes.get(&path) {
                before = recorded.change.after.clone();
            }
        }
        if before.is(&after) {
            continue;
        }
        let users = !meanwhile
            && captured.is_some_and(|file| {
                let recorded = state.changes.get(&path);
                recorded.is_none_or(|r| !r.change.after.is(&file.content))
            });
        if users && (after == Content::Absent || !dirty.contains_key(&path)) {
            lost.push(path.clone());
        }
        changes.push(Change {
            path,
            before,
            after,
            source: Source::Shell,
            broken: false,
            discarded: None,
        });
    }
    if !lost.is_empty() && git < Some(GitClass::Destructive) {
        const SHOWN: usize = 8;
        let more = match lost.len().saturating_sub(SHOWN) {
            0 => String::new(),
            n => format!(" and {n} more"),
        };
        lost.truncate(SHOWN);
        notes.push(format!(
            "This command discarded uncommitted changes the user had in {}{more}. \
             `/git undo` shows them and can bring them back.",
            lost.join(", ")
        ));
    }
    Ok(changes)
}

/// Report references that changed without permission, with the way back
/// (GIT-61).
fn compare_refs(
    repo: &Repo,
    checkpoint: Uuid,
    before: &Refs,
    git: Option<GitClass>,
    notes: &mut Vec<String>,
) -> Result<()> {
    if git >= Some(GitClass::Destructive) {
        return Ok(());
    }
    let ordinary = git == Some(GitClass::Write);
    let now = repo.refs()?;
    let mut tips = Vec::new();
    for (name, old) in before
        .iter()
        .filter(|(name, old)| now.get(*name) != Some(old))
    {
        let new = now.get(name);
        if name == "HEAD" {
            if !ordinary {
                let new = new.map_or("nothing", String::as_str);
                notes.push(format!(
                    "This command moved HEAD from {} to {}, which was not approved.",
                    short(old),
                    short(new)
                ));
            }
            continue;
        }
        let grew = new.is_some_and(|new| repo.contains(new, old));
        // Fetching and stashing replace theirs without losing work.
        let moves_freely = name.starts_with("refs/remotes/") || name == "refs/stash";
        if ordinary && (grew || moves_freely && new.is_some()) {
            continue;
        }
        let shown = short(name);
        let id: String = old.chars().take(10).collect();
        notes.push(match new {
            _ if grew => format!("This command added commits to {shown}, which was not approved."),
            Some(_) => format!(
                "This command moved {shown} away from {id}, which was not approved. \
                 `git branch recovered-{id} {old}` brings those commits back."
            ),
            None => format!(
                "This command deleted {shown}, which was not approved. \
                 `git branch recovered-{id} {old}` brings its commits back."
            ),
        });
        tips.push(old.clone());
    }
    if !ordinary {
        for name in now.keys().filter(|name| !before.contains_key(*name)) {
            notes.push(format!(
                "This command created {}, which was not approved.",
                short(name)
            ));
        }
    }
    snapshot::pin(repo, checkpoint, &tips)?;
    Ok(())
}

/// `refs/heads/main` as `main`.
fn short(name: &str) -> &str {
    ["refs/heads/", "refs/"]
        .iter()
        .find_map(|prefix| name.strip_prefix(prefix))
        .unwrap_or(name)
}
