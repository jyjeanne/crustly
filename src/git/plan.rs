//! What a commit would hold, and making it (docs/git-checkpoints.md §7).

use super::message::{self, FileDiff, Message, MessageInput, Style};
use super::repo::{HeadState, Repo};
use super::report::{net, NetChange};
use super::snapshot::is_secret_name;
use super::{exec, lock_worktree, GitService, OperationKind, RecordedChange, WorktreeLock};
use crate::llm::agent::edit_set::{Change, Content, Source};
use crate::memory::secret_scan::{scan_lines, Certainty};
use anyhow::{anyhow, Context, Result};
use git2::Status;
use serde::Serialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::path::PathBuf;
use std::time::Duration;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CommitClass {
    Eligible,
    /// Observed after a shell command, not written by a tool.
    Observed,
    Excluded(&'static str),
}

pub struct FileFacts {
    /// Before content had no difference from `HEAD`.
    pub was_clean: bool,
    /// The index entry differs from `HEAD`.
    pub staged: bool,
    pub current: Content,
}

pub fn commit_class(change: &Change, facts: &FileFacts) -> CommitClass {
    if change.broken || !facts.was_clean {
        CommitClass::Excluded("also contains your changes")
    } else if !facts.current.is(&change.after) {
        CommitClass::Excluded("changed after Crustly's last edit")
    } else if facts.staged {
        CommitClass::Excluded("has staged changes")
    } else if change.source == Source::Shell {
        CommitClass::Observed
    } else {
        CommitClass::Eligible
    }
}

/// What the project's checks said about the files as they are
/// (`AgentService::verdict`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    #[default]
    NotRun,
    /// The checks that passed.
    Verified(String),
    /// They settled it in part or not at all, and why.
    Open(String),
    Failed,
}

impl std::fmt::Display for Verdict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotRun => write!(f, "not run"),
            Self::Verified(checks) => write!(f, "passed ({checks})"),
            Self::Open(why) => write!(f, "not conclusive ({why})"),
            Self::Failed => write!(f, "failed"),
        }
    }
}

/// An added line that looks like a secret; its text is not kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SecretLine {
    pub line: usize,
    pub rule: &'static str,
    #[serde(skip)]
    pub certain: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlannedFile {
    pub path: String,
    pub class: CommitClass,
    pub selected: bool,
    pub added: usize,
    pub removed: usize,
    pub is_new: bool,
    pub is_deleted: bool,
    /// Outside the list of the approved proposal.
    pub outside_scope: bool,
    /// Its name says that it holds a secret (`.env`): only the user selects
    /// it.
    pub secret_name: bool,
    pub secrets: Vec<SecretLine>,
    /// Against `HEAD`; empty for a binary file.
    #[serde(skip)]
    pub diff: String,
    #[serde(skip)]
    current: Content,
}

/// What a commit would hold.
#[derive(Debug, Clone, Serialize)]
pub struct CommitPlan {
    pub session: Uuid,
    pub head: HeadState,
    pub files: Vec<PlannedFile>,
    /// The hooks git may run, with a hash of each.
    pub hooks: BTreeMap<String, String>,
    pub verdict: Verdict,
    /// What the user asked for, in their words.
    pub request: String,
    /// The operation that keeps git from committing.
    in_progress: Option<&'static str>,
    /// Another tracked file has changes.
    #[serde(skip)]
    others_changed: bool,
    #[serde(skip)]
    hook_changed: bool,
}

impl CommitPlan {
    pub fn selected(&self) -> impl Iterator<Item = &PlannedFile> {
        self.files.iter().filter(|file| file.selected)
    }

    pub fn selection(&self) -> BTreeSet<String> {
        self.selected().map(|file| file.path.clone()).collect()
    }

    /// Why these files cannot be committed.
    pub fn refusal(&self) -> Option<String> {
        if let Some(what) = self.in_progress {
            return Some(format!("{what} is in progress: end it with git first"));
        }
        let found: Vec<String> = self
            .selected()
            .flat_map(|file| {
                let certain = file.secrets.iter().filter(|s| s.certain);
                certain.map(|s| format!("{}:{}: {}", file.path, s.line, s.rule))
            })
            .collect();
        (!found.is_empty()).then(|| {
            format!(
                "it would hold what looks like a secret:\n  {}",
                found.join("\n  ")
            )
        })
    }

    /// What the user should know before saying yes.
    pub fn warnings(&self, message: Option<&Message>) -> Vec<String> {
        let mut warnings = Vec::new();
        match &self.head {
            HeadState::Detached { .. } => {
                warnings.push("HEAD is detached: no branch will hold this commit".to_string())
            }
            HeadState::Unborn { name } => {
                warnings.push(format!("this is the first commit of {name}"));
            }
            HeadState::Branch { .. } => {}
        }
        match &self.verdict {
            Verdict::NotRun => warnings.push("no check was run on these files".to_string()),
            Verdict::Open(why) => warnings.push(format!("the checks are not conclusive: {why}")),
            Verdict::Failed => warnings.push("the checks failed".to_string()),
            Verdict::Verified(_) => {
                if self.others_changed || self.files.iter().any(|f| !f.selected) {
                    warnings.push("verified together with uncommitted changes".to_string());
                }
            }
        }
        for file in self.selected() {
            for secret in file.secrets.iter().filter(|s| !s.certain) {
                let (path, line, rule) = (&file.path, secret.line, secret.rule);
                warnings.push(format!("{path}:{line} may hold a secret ({rule})"));
            }
            if file.secret_name {
                warnings.push(format!("{} is named like a file with secrets", file.path));
            }
            if matches!(file.class, CommitClass::Excluded(_)) {
                warnings.push(format!("{} includes your changes", file.path));
            }
        }
        if message.is_some_and(Message::is_breaking) {
            warnings.push("the message announces a BREAKING CHANGE".to_string());
        }
        warnings
    }

    /// What an approval is bound to (GIT-50).
    pub fn hash(&self, message: &Message) -> String {
        let files: Vec<_> = self
            .selected()
            .map(|file| (&file.path, &file.current))
            .collect();
        let text = json!([self.head, files, message.text(), self.hooks]).to_string();
        hex(&Sha256::digest(text.as_bytes()))
    }

    /// Why a commit without a review is out of the question (GIT-59).
    /// `started_on` is `HEAD` as the task began.
    pub fn auto_refusal(&self, message: &Message, started_on: &HeadState) -> Option<String> {
        if let Some(why) = self.refusal() {
            return Some(why);
        }
        if !matches!(self.verdict, Verdict::Verified(_)) {
            return Some(format!("checks: {}", self.verdict));
        }
        for file in &self.files {
            let path = &file.path;
            match file.class {
                CommitClass::Eligible => {}
                CommitClass::Observed => return Some(format!("{path} was changed by a command")),
                CommitClass::Excluded(why) => return Some(format!("{path} {why}")),
            }
            if file.outside_scope {
                return Some(format!("{path} is outside the approved proposal"));
            }
            if file.secret_name || !file.secrets.is_empty() {
                return Some(format!("{path} may hold a secret"));
            }
        }
        if self.others_changed {
            return Some("other files have uncommitted changes".to_string());
        }
        if message.is_breaking() {
            return Some("the message announces a breaking change".to_string());
        }
        if self.hook_changed {
            return Some("a git hook was changed".to_string());
        }
        if !matches!(self.head, HeadState::Branch { .. }) {
            return Some("HEAD is not on a branch with commits".to_string());
        }
        if self.head != *started_on {
            return Some("HEAD moved since the task began".to_string());
        }
        None
    }

    /// What the message is written from: nothing of a file left out.
    fn message_input(&self) -> MessageInput {
        let files = self.selected().map(|file| FileDiff {
            path: file.path.clone(),
            added: file.added,
            removed: file.removed,
            diff: file.diff.clone(),
        });
        MessageInput {
            files: files.collect(),
            request: self.request.clone(),
            verdict: self.verdict.to_string(),
        }
    }

    /// Ask `write` for a message, twice at most, then do without (GIT-49).
    /// The second value says why the message is not a model's.
    pub async fn propose_message<F, Fut>(
        &self,
        style: &Style,
        window: u32,
        write: F,
    ) -> (Message, Option<String>)
    where
        F: Fn(String, String) -> Fut,
        Fut: Future<Output = Result<String>>,
    {
        let (system, text) = message::prompt(&self.message_input(), style, window);
        let mut asked = text.clone();
        let mut reason = String::new();
        for _ in 0..2 {
            match write(system.clone(), asked).await {
                Ok(answer) => match message::parse(&answer, style) {
                    Ok(message) => return (message, None),
                    Err(why) => reason = why,
                },
                Err(e) => {
                    reason = format!("the model could not be used: {e:#}");
                    break;
                }
            }
            asked = format!("{text}\n\nYour last answer was refused: {reason}. Answer again.");
        }
        let paths: Vec<String> = self.selection().into_iter().collect();
        (message::fallback(&paths), Some(reason))
    }
}

impl std::fmt::Display for CommitPlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let place = match &self.head {
            HeadState::Detached { commit } => format!("detached at {}", short(commit)),
            head => head.branch().unwrap_or_default().to_string(),
        };
        writeln!(f, "Commit on {place}    Checks: {}", self.verdict)?;
        for file in &self.files {
            writeln!(f, "  {}", file.line())?;
        }
        if !self.hooks.is_empty() {
            let names: Vec<&str> = self.hooks.keys().map(String::as_str).collect();
            writeln!(f, "Hooks that may run: {}", names.join(", "))?;
        }
        Ok(())
    }
}

impl PlannedFile {
    pub fn line(&self) -> String {
        let mark = if self.selected { 'x' } else { ' ' };
        let path: String = self
            .path
            .chars()
            .map(|c| if c.is_control() { '?' } else { c })
            .collect();
        let mut line = format!("[{mark}] {path}  +{} -{}", self.added, self.removed);
        if self.is_new {
            line.push_str("  new");
        }
        if self.is_deleted {
            line.push_str("  deleted");
        }
        match self.class {
            CommitClass::Eligible => {}
            CommitClass::Observed => line.push_str("  changed by a command"),
            CommitClass::Excluded(why) => line.push_str(&format!("  {why}")),
        }
        if self.secret_name {
            line.push_str("  named like a file with secrets");
        }
        if self.outside_scope {
            line.push_str("  outside the approved proposal");
        }
        line
    }
}

/// What became of a commit.
#[derive(Debug)]
pub enum CommitResult {
    Done(CommitReport),
    /// Something is not as it was approved: the plan as it is now.
    Changed(Box<CommitPlan>),
    Refused(String),
    /// What git or a hook said. Nothing was committed.
    Failed(String),
}

#[derive(Debug, Clone, Serialize)]
pub struct CommitReport {
    pub commit: String,
    pub subject: String,
    pub files: Vec<String>,
    /// Committed otherwise than planned: a hook changed them.
    pub changed_by_hook: Vec<String>,
    /// A hook added a commit of its own on top.
    pub followed_by: Option<String>,
    pub warning: Option<String>,
}

impl std::fmt::Display for CommitReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (commit, count) = (short(&self.commit), self.files.len());
        write!(f, "Committed {commit}: {} ({count} file(s))", self.subject)?;
        if !self.changed_by_hook.is_empty() {
            let names = super::undo::shown(&self.changed_by_hook);
            write!(f, "\nA hook changed what was committed: {names}")?;
        }
        if let Some(next) = &self.followed_by {
            write!(f, "\nA hook added a commit after it: {}", short(next))?;
        }
        if let Some(warning) = &self.warning {
            write!(f, "\n{warning}")?;
        }
        Ok(())
    }
}

pub(super) fn short(commit: &str) -> &str {
    commit.get(..10).unwrap_or(commit)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A commit about to be made, under the lock.
pub(super) struct CommitJob {
    pub kind: OperationKind,
    pub session: Uuid,
    pub head: HeadState,
    /// With what each file holds.
    pub files: BTreeMap<String, Content>,
    pub message: Message,
    /// The operation this commit ends, when one is running.
    pub operation: Option<Uuid>,
}

impl GitService {
    /// What a commit of this session's work would hold; `None` when there is
    /// nothing. With `selection`, exactly these paths are selected.
    pub async fn commit_plan(
        &self,
        session: Uuid,
        selection: Option<BTreeSet<String>>,
        verdict: Verdict,
    ) -> Result<Option<CommitPlan>> {
        let (top, _) = self.place().await?;
        let chains = self.chains(session, &top).await?;
        let labels: BTreeMap<Uuid, String> = self
            .store
            .checkpoints(&top)
            .await?
            .into_iter()
            .map(|c| (c.id, c.label))
            .collect();
        self.with_repo(move |repo| plan(repo, session, chains, &labels, selection, verdict))
            .await
    }

    /// Commit what `plan` selects, if it still is what `approved` was given
    /// for (GIT-50).
    pub async fn commit(
        &self,
        plan: &CommitPlan,
        message: &Message,
        approved: &str,
    ) -> Result<CommitResult> {
        let lock = match self.lock_alone().await? {
            Some(lock) => lock,
            None => return Ok(CommitResult::Refused(BUSY.to_string())),
        };
        let now = self
            .commit_plan(plan.session, Some(plan.selection()), plan.verdict.clone())
            .await?;
        let Some(now) = now else {
            return Ok(CommitResult::Refused(
                "nothing is left to commit".to_string(),
            ));
        };
        if now.hash(message) != approved {
            return Ok(CommitResult::Changed(Box::new(now)));
        }
        if let Some(why) = now.refusal() {
            return Ok(CommitResult::Refused(why));
        }
        if scan_lines(&message.text())
            .iter()
            .any(|f| f.certainty == Certainty::Certain)
        {
            let why = "the message holds what looks like a secret";
            return Ok(CommitResult::Refused(why.to_string()));
        }
        let files: BTreeMap<String, Content> = now
            .selected()
            .map(|file| (file.path.clone(), file.current.clone()))
            .collect();
        if files.is_empty() {
            return Ok(CommitResult::Refused("no file is selected".to_string()));
        }
        let job = CommitJob {
            kind: OperationKind::Commit,
            session: now.session,
            head: now.head.clone(),
            files,
            message: message.clone(),
            operation: None,
        };
        self.make_commit(lock, job).await
    }

    pub(crate) async fn lock_alone(&self) -> Result<Option<WorktreeLock>> {
        self.with_repo(|repo| lock_worktree(repo, true, Duration::from_millis(500)))
            .await
    }

    pub(super) async fn make_commit(
        &self,
        _lock: WorktreeLock,
        job: CommitJob,
    ) -> Result<CommitResult> {
        let paths: Vec<String> = job.files.keys().cloned().collect();
        let files = job.files.clone();
        let (top, new, expected, left_lock) = self
            .with_repo(move |repo| {
                let index = repo.inner.index()?;
                let known = |path: &String| index.get_path(path.as_ref(), 0).is_some();
                let new: Vec<String> = files
                    .iter()
                    .filter(|(path, content)| !known(path) && !matches!(content, Content::Absent))
                    .map(|(path, _)| path.clone())
                    .collect();
                let mut expected = BTreeMap::new();
                for path in files.keys() {
                    if let Some(id) = as_git_stores(repo, path)? {
                        expected.insert(path.clone(), id);
                    }
                }
                let lock = repo.git_dir().join("index.lock");
                Ok((repo.top().to_path_buf(), new, expected, lock))
            })
            .await?;
        let old = job.head.commit().map(String::from);
        let mut detail = json!({ "head": old, "files": paths });
        let operation = match job.operation {
            Some(operation) => operation,
            None => {
                self.store
                    .start_operation(job.kind, None, &top, &detail)
                    .await?
            }
        };
        let timeout = self.config.commit.hook_timeout();
        let outcome = exec::commit(&top, &paths, &new, &job.message.text(), timeout).await;
        let (success, output) = match outcome {
            Ok(outcome) => (outcome.success, outcome.output),
            Err(e) => (false, format!("{e:#}")),
        };
        let (from, committed) = (old.clone(), paths.clone());
        let found = self
            .with_repo(move |repo| {
                let head = repo.head()?;
                let made = commit_after(repo, head.commit(), from.as_deref())?;
                let Some(made) = made else {
                    // Another git may hold it: only the user can tell.
                    if left_lock.exists() {
                        return Ok(Err(Some(left_lock)));
                    }
                    forget_intent(repo, &new)?;
                    return Ok(Err(None));
                };
                let changed = changed_by_hook(repo, from.as_deref(), &made, &expected)?;
                let synced = sync_index(repo, head.commit(), &committed);
                let next = head.commit().filter(|c| *c != made).map(String::from);
                Ok(Ok((made, changed, next, synced.err())))
            })
            .await;
        let found = match found {
            Ok(found) => found,
            Err(e) => {
                self.store.end_operation(operation, false, &detail).await?;
                return Err(e.context(output));
            }
        };
        let (commit, changed_by_hook, followed_by, not_synced) = match found {
            Ok(made) => made,
            Err(lock) => {
                self.store.end_operation(operation, false, &detail).await?;
                let mut output = if output.is_empty() {
                    "git made no commit and gave no reason".to_string()
                } else {
                    output
                };
                if let Some(lock) = lock {
                    output.push_str(&format!(
                        "\nThe index is locked by {}. If no git command is running any more, \
                         delete that file.",
                        lock.display()
                    ));
                }
                return Ok(CommitResult::Failed(output));
            }
        };
        detail["commit"] = json!(commit);
        self.store.end_operation(operation, true, &detail).await?;
        self.store
            .mark_committed(job.session, &top, &paths, &commit)
            .await?;
        let mut warnings = Vec::new();
        if !success {
            warnings.push(format!("The commit was made, but then: {output}"));
        }
        if let Some(e) = not_synced {
            warnings.push(format!("The index could not be updated: {e:#}"));
        }
        Ok(CommitResult::Done(CommitReport {
            commit,
            subject: job.message.subject,
            files: paths,
            changed_by_hook,
            followed_by,
            warning: (!warnings.is_empty()).then(|| warnings.join("\n")),
        }))
    }
}

pub(super) const BUSY: &str = "a task is running in this working tree: wait for it, or stop it";

fn plan(
    repo: &Repo,
    session: Uuid,
    chains: BTreeMap<String, Vec<RecordedChange>>,
    labels: &BTreeMap<Uuid, String>,
    selection: Option<BTreeSet<String>>,
    verdict: Verdict,
) -> Result<Option<CommitPlan>> {
    let sources: BTreeMap<String, Vec<Uuid>> = chains
        .iter()
        .map(|(path, rows)| {
            let open = rows.iter().filter(|row| row.committed_in.is_none());
            (path.clone(), open.map(|row| row.checkpoint).collect())
        })
        .collect();
    let changes = net(repo, chains)?;
    if changes.is_empty() {
        return Ok(None);
    }
    let (dirty, _) = repo.dirty("")?;
    let mut diffs = diffs(repo, &changes)?;
    let (hooks, hooks_dir) = hooks(repo)?;
    let mut files = Vec::new();
    let mut requests: Vec<Uuid> = Vec::new();
    for change in changes {
        let NetChange {
            change,
            was_clean,
            outside_scope,
            current,
        } = change;
        let status = dirty.get(&change.path).copied().unwrap_or(Status::CURRENT);
        let staged = status.intersects(
            Status::INDEX_NEW
                | Status::INDEX_MODIFIED
                | Status::INDEX_DELETED
                | Status::INDEX_RENAMED
                | Status::INDEX_TYPECHANGE,
        );
        let facts = FileFacts {
            was_clean,
            staged,
            current,
        };
        let class = commit_class(&change, &facts);
        let secret_name = is_secret_name(&change.path);
        let selected = match &selection {
            Some(selection) => selection.contains(&change.path),
            None => !secret_name && !matches!(class, CommitClass::Excluded(_)),
        };
        if selected {
            requests.extend(sources.get(&change.path).into_iter().flatten());
        }
        let (diff, secrets) = diffs.remove(&change.path).unwrap_or_default();
        files.push(PlannedFile {
            class,
            selected,
            added: diff.added,
            removed: diff.removed,
            is_new: !repo.is_tracked(&change.path),
            is_deleted: matches!(facts.current, Content::Absent),
            outside_scope,
            secret_name,
            secrets,
            diff: diff.diff,
            current: facts.current,
            path: change.path,
        });
    }
    let others_changed = dirty.iter().any(|(path, status)| {
        *status != Status::WT_NEW && !files.iter().any(|f| f.selected && f.path == *path)
    });
    let hook_changed = files.iter().any(|file| {
        let known = [".githooks/", ".husky/"];
        repo.absolute(&file.path).starts_with(&hooks_dir)
            || known.iter().any(|dir| file.path.starts_with(dir))
    });
    let mut seen = BTreeSet::new();
    let request: Vec<&str> = requests
        .iter()
        .filter(|id| seen.insert(**id))
        .filter_map(|id| labels.get(id).map(String::as_str))
        .collect();
    Ok(Some(CommitPlan {
        session,
        head: repo.head()?,
        files,
        hooks,
        verdict,
        request: request.join("\n"),
        in_progress: repo.in_progress(),
        others_changed,
        hook_changed,
    }))
}

/// Each path against `HEAD`, with the added lines that look like secrets.
fn diffs(
    repo: &Repo,
    changes: &[NetChange],
) -> Result<BTreeMap<String, (FileDiff, Vec<SecretLine>)>> {
    let mut options = git2::DiffOptions::new();
    options
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .show_untracked_content(true)
        .update_index(false)
        .disable_pathspec_match(true)
        .ignore_submodules(true);
    for change in changes {
        options.pathspec(&change.change.path)?;
    }
    let head = repo.head()?;
    let tree = repo.tree(head.commit())?;
    let diff = repo
        .inner
        .diff_tree_to_workdir(tree.as_ref(), Some(&mut options))?;
    let mut found = BTreeMap::new();
    for index in 0..diff.deltas().len() {
        let Some(delta) = diff.get_delta(index) else {
            continue;
        };
        let file = delta.new_file().path().or(delta.old_file().path());
        let Some(path) = file.and_then(|p| p.to_str()).map(|p| p.replace('\\', "/")) else {
            continue;
        };
        let mut entry = FileDiff {
            path: path.clone(),
            ..Default::default()
        };
        let mut secrets = Vec::new();
        if let Some(mut patch) = git2::Patch::from_diff(&diff, index)? {
            if !patch.delta().flags().is_binary() {
                let (_, added, removed) = patch.line_stats()?;
                (entry.added, entry.removed) = (added, removed);
                entry.diff = String::from_utf8_lossy(&patch.to_buf()?).into_owned();
                for hunk in 0..patch.num_hunks() {
                    for line in 0..patch.num_lines_in_hunk(hunk)? {
                        let line = patch.line_in_hunk(hunk, line)?;
                        if line.origin() != '+' {
                            continue;
                        }
                        let text = String::from_utf8_lossy(line.content()).into_owned();
                        for finding in scan_lines(&text) {
                            secrets.push(SecretLine {
                                line: line.new_lineno().unwrap_or(0) as usize,
                                rule: finding.rule,
                                certain: finding.certainty == Certainty::Certain,
                            });
                        }
                    }
                }
            }
        }
        found.insert(path, (entry, secrets));
    }
    Ok(found)
}

/// The hooks git may run here with a hash of each, and where they are.
fn hooks(repo: &Repo) -> Result<(BTreeMap<String, String>, PathBuf)> {
    let configured = repo.inner.config()?.get_path("core.hooksPath").ok();
    let dir = match configured {
        Some(dir) => repo.top().join(dir),
        None => repo.common_dir().join("hooks"),
    };
    let mut found = BTreeMap::new();
    for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let runs = std::fs::metadata(entry.path())
            .is_ok_and(|m| m.is_file() && (cfg!(windows) || super::repo::is_executable(&m)));
        if runs && !name.contains('.') {
            let bytes = std::fs::read(entry.path())
                .with_context(|| format!("the hook {name} cannot be read"))?;
            found.insert(name, hex(&Sha256::digest(&bytes)));
        }
    }
    Ok((found, dir))
}

/// The id git gives the file when it commits it, `None` if only a filter
/// program can tell. A zero id stands for no file.
fn as_git_stores(repo: &Repo, path: &str) -> Result<Option<git2::Oid>> {
    if repo.external_filter(path).is_some() {
        return Ok(None);
    }
    let file = repo.absolute(path);
    match std::fs::symlink_metadata(&file) {
        // A link is stored as its target.
        Ok(m) if m.is_symlink() => {
            let content = repo.content(path, false)?;
            let id = content.blob().map(git2::Oid::from_str).transpose()?;
            Ok(id)
        }
        Ok(_) => Ok(Some(repo.inner.blob_path(&file)?)),
        Err(e) if super::repo::is_absent(&e) => Ok(Some(git2::Oid::ZERO_SHA1)),
        Err(e) => Err(e.into()),
    }
}

/// The commit made on `old`, going back from `head`: a hook may have added
/// others on top (GIT-57).
fn commit_after(repo: &Repo, head: Option<&str>, old: Option<&str>) -> Result<Option<String>> {
    if head == old {
        return Ok(None);
    }
    let Some(head) = head else {
        return Ok(None);
    };
    let mut commit = repo.inner.find_commit(git2::Oid::from_str(head)?)?;
    for _ in 0..100 {
        let parent = commit.parents().next();
        match (parent, old) {
            (None, None) => return Ok(Some(commit.id().to_string())),
            (Some(parent), Some(old)) if parent.id().to_string() == old => {
                return Ok(Some(commit.id().to_string()))
            }
            (Some(parent), _) => commit = parent,
            (None, Some(_)) => return Ok(None),
        }
    }
    Ok(None)
}

/// The paths that are in `commit` otherwise than expected.
fn changed_by_hook(
    repo: &Repo,
    old: Option<&str>,
    commit: &str,
    expected: &BTreeMap<String, git2::Oid>,
) -> Result<Vec<String>> {
    let tree = repo.tree(Some(commit))?.context("no tree")?;
    let mut changed: BTreeSet<String> = expected
        .iter()
        .filter(|(path, id)| {
            let entry = tree.get_path(path.as_str().as_ref());
            entry.map_or(git2::Oid::ZERO_SHA1, |e| e.id()) != **id
        })
        .map(|(path, _)| path.clone())
        .collect();
    let old = repo.tree(old)?;
    let diff = repo
        .inner
        .diff_tree_to_tree(old.as_ref(), Some(&tree), None)?;
    for delta in diff.deltas() {
        let path = delta.new_file().path().and_then(|p| p.to_str());
        if let Some(path) = path.map(|p| p.replace('\\', "/")) {
            let filtered = repo.external_filter(&path).is_some();
            if !expected.contains_key(&path) && !filtered {
                changed.insert(path);
            }
        }
    }
    Ok(changed.into_iter().collect())
}

/// Set the index entries of `paths` to what `head` holds (GIT-58).
fn sync_index(repo: &Repo, head: Option<&str>, paths: &[String]) -> Result<()> {
    let tree = repo.tree(head)?.context("no commit")?;
    edit_index(repo, |index| {
        let mut touched = false;
        for path in paths {
            let entry = tree.get_path(path.as_ref()).ok();
            let known = index.get_path(path.as_ref(), 0);
            match entry {
                None if known.is_some() => index.remove(path.as_ref(), 0)?,
                Some(entry)
                    if known.as_ref().is_none_or(|k| {
                        k.id != entry.id() || k.mode != entry.filemode() as u32
                    }) =>
                {
                    index.add(&git2::IndexEntry {
                        ctime: git2::IndexTime::new(0, 0),
                        mtime: git2::IndexTime::new(0, 0),
                        dev: 0,
                        ino: 0,
                        mode: entry.filemode() as u32,
                        uid: 0,
                        gid: 0,
                        file_size: 0,
                        id: entry.id(),
                        flags: 0,
                        flags_extended: 0,
                        path: path.as_bytes().to_vec(),
                    })?;
                }
                _ => continue,
            }
            touched = true;
        }
        Ok(touched)
    })
}

/// Take back `git add --intent-to-add` (GIT-56).
fn forget_intent(repo: &Repo, new: &[String]) -> Result<()> {
    edit_index(repo, |index| {
        let mut touched = false;
        for path in new {
            let intended = index.get_path(path.as_ref(), 0).is_some_and(|entry| {
                git2::IndexEntryExtendedFlag::from_bits_truncate(entry.flags_extended)
                    .is_intent_to_add()
            });
            if intended {
                index.remove(path.as_ref(), 0)?;
                touched = true;
            }
        }
        Ok(touched)
    })
}

/// Change the index, unless `edit` finds nothing to change. Another git may
/// hold it for a moment (GIT-26).
fn edit_index(repo: &Repo, edit: impl Fn(&mut git2::Index) -> Result<bool>) -> Result<()> {
    let mut tries = 0;
    loop {
        let mut index = repo.inner.index()?;
        index.read(true)?;
        if !edit(&mut index)? {
            return Ok(());
        }
        match index.write() {
            Err(e) if e.code() == git2::ErrorCode::Locked && tries < exec::LOCK_RETRIES => {
                tries += 1;
                std::thread::sleep(exec::LOCK_PAUSE);
            }
            result => return result.map_err(|e| anyhow!("{}", e.message())),
        }
    }
}

#[cfg(test)]
mod tests;
