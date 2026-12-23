//! Taking a commit back with a new one (docs/git-checkpoints.md §6.4).

use super::message::{Message, MAX_SUBJECT};
use super::plan::{short, CommitJob, CommitResult, BUSY};
use super::repo::HeadState;
use super::undo::{obstacle, shown, Job};
use super::{GitService, OperationKind};
use crate::llm::agent::edit_set::Content;
use anyhow::{anyhow, bail, Context, Result};
use std::path::PathBuf;
use uuid::Uuid;

/// What reverting a commit would do.
#[derive(Debug, Clone)]
pub struct RevertPreview {
    pub commit: String,
    pub head: HeadState,
    pub message: Message,
    jobs: Vec<Job>,
}

impl RevertPreview {
    pub fn files(&self) -> Vec<String> {
        self.jobs.iter().map(|job| job.path.clone()).collect()
    }
}

impl std::fmt::Display for RevertPreview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(
            f,
            "Revert {}: {}",
            short(&self.commit),
            self.message.subject
        )?;
        for job in &self.jobs {
            let kind = match (&job.from, &job.to) {
                (_, Content::Absent) => "delete",
                (Content::Absent, _) => "restore",
                _ => "change",
            };
            writeln!(f, "  {kind:<8} {}", job.path)?;
        }
        Ok(())
    }
}

impl GitService {
    /// Compute the reverse of `commit`, in memory. The error says why it
    /// cannot be reverted.
    pub async fn revert_preview(&self, commit: &str) -> Result<RevertPreview> {
        let (top, _) = self.place().await?;
        let name = commit.to_string();
        let commit = self
            .with_repo(move |repo| {
                // An id, not an expression such as `HEAD~3` or an option.
                let is_id = name.len() >= 4 && name.chars().all(|c| c.is_ascii_hexdigit());
                if !is_id {
                    bail!("`{name}` is not a commit id");
                }
                let found = repo.inner.find_commit_by_prefix(&name);
                let found = found.map_err(|_| anyhow!("there is no single commit {name}"))?;
                Ok(found.id().to_string())
            })
            .await?;
        if !self.store.made(&commit, &top).await? {
            bail!("{} was not made through Crustly", short(&commit));
        }
        self.with_repo(move |repo| {
            if let Some(what) = repo.in_progress() {
                bail!("{what} is in progress: end it with git first");
            }
            let head = repo.head()?;
            let current = head.commit().context("there is no commit yet")?;
            if !repo.contains(current, &commit) {
                bail!("{} is not in the history of HEAD", short(&commit));
            }
            let find = |id: &str| repo.inner.find_commit(git2::Oid::from_str(id)?);
            let (reverted, ours) = (find(&commit)?, find(current)?);
            let mut index = repo.inner.revert_commit(&reverted, &ours, 0, None)?;
            if index.has_conflicts() {
                bail!("later commits changed the same lines: revert it with git");
            }
            let tree = repo.inner.find_tree(index.write_tree_to(&repo.inner)?)?;
            let now = ours.tree()?;
            let diff = repo
                .inner
                .diff_tree_to_tree(Some(&now), Some(&tree), None)?;
            let mut paths = Vec::new();
            for delta in diff.deltas() {
                let path = delta.new_file().path().and_then(|p| p.to_str());
                let path = path.context("a file name is not UTF-8")?;
                paths.push(path.replace('\\', "/"));
            }
            if paths.is_empty() {
                bail!("it is already reverted");
            }
            let (dirty, _) = repo.dirty("")?;
            let changed: Vec<String> = paths
                .iter()
                .filter(|path| dirty.contains_key(*path))
                .cloned()
                .collect();
            if !changed.is_empty() {
                bail!("these files have uncommitted changes: {}", shown(&changed));
            }
            let targets = repo.checked_out_tree(&tree, &paths, true);
            let mut jobs = Vec::new();
            for (path, to) in targets.map_err(|e| anyhow!(e))? {
                if let Content::NotKept { why, .. } = &to {
                    bail!("{path} cannot be written: {why}");
                }
                let from = repo.content(&path, false)?;
                jobs.push(Job { path, from, to });
            }
            let subject = reverted.summary().ok().flatten().unwrap_or_default();
            let subject = format!("revert: {subject}");
            Ok(RevertPreview {
                message: Message {
                    subject: subject.chars().take(MAX_SUBJECT).collect(),
                    body: format!("This reverts commit {commit}."),
                },
                commit,
                head,
                jobs,
            })
        })
        .await
    }

    /// Write the files as `preview` says and commit them. The second value
    /// names the files that were written.
    pub async fn revert(
        &self,
        session: Uuid,
        preview: RevertPreview,
    ) -> Result<(CommitResult, Vec<PathBuf>)> {
        let refused = |why: String| Ok((CommitResult::Refused(why), Vec::new()));
        let Some(lock) = self.lock_alone().await? else {
            return refused(BUSY.to_string());
        };
        let root = self.root.clone();
        let RevertPreview {
            commit,
            head,
            message,
            jobs,
        } = preview;
        let approved = head.clone();
        let (jobs, why) = self
            .with_repo(move |repo| {
                let why = if repo.head()? != approved {
                    Some("HEAD moved since the preview".to_string())
                } else {
                    jobs.iter().find_map(|job| {
                        Some(format!("{}: {}", job.path, obstacle(repo, &root, job)?))
                    })
                };
                Ok((jobs, why))
            })
            .await?;
        if let Some(why) = why {
            return refused(why);
        }
        let files = jobs.iter().map(|j| (j.path.clone(), j.to.clone()));
        let files = files.collect();
        let label = format!("revert of {}", short(&commit));
        let applied = self
            .apply(OperationKind::Revert, session, label, lock, jobs)
            .await?;
        let written = applied.written;
        let names: Vec<String> = written
            .changes
            .iter()
            .map(|c| c.change.path.clone())
            .collect();
        if !names.is_empty() {
            self.tell_model(format!(
                "[The user reverted commit {}. These files changed: {}. Read a file again before \
                 you rely on what it holds.]",
                short(&commit),
                shown(&names)
            ));
        }
        if let Some((path, why)) = written.failed {
            self.store
                .end_operation(applied.operation, false, &applied.detail)
                .await?;
            let text = format!("{path}: {why}. `/git undo` takes back what was written.");
            return Ok((CommitResult::Failed(text), written.files));
        }
        let job = CommitJob {
            kind: OperationKind::Revert,
            session,
            head,
            files,
            message,
            operation: Some(applied.operation),
        };
        let result = match self.make_commit(applied.lock, job).await? {
            CommitResult::Failed(output) => CommitResult::Failed(format!(
                "{output}\nThe files are reverted but not committed. `/git undo` takes that back."
            )),
            result => result,
        };
        Ok((result, written.files))
    }
}
