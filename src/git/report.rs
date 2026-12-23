//! What `/git` and `/git diff` show: Crustly's uncommitted changes next to
//! the user's (docs/git-checkpoints.md §11).

use super::repo::{HeadState, Repo};
use super::{CheckpointInfo, GitService, RecordedChange};
use crate::llm::agent::edit_set::{Change, Content, Source};
use anyhow::{anyhow, Result};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;
use uuid::Uuid;

/// What Crustly changed at a path since the last commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NetChange {
    #[serde(flatten)]
    pub change: Change,
    /// Crustly started from what the last commit holds.
    pub was_clean: bool,
    pub outside_scope: bool,
    #[serde(skip)]
    pub current: Content,
}

impl NetChange {
    /// Why the file is not only Crustly's work.
    pub fn mixed(&self) -> Option<&'static str> {
        if self.change.broken || !self.was_clean {
            Some("also contains your changes")
        } else if !self.current.is(&self.change.after) {
            Some("changed after Crustly's last edit")
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct StatusReport {
    pub head: HeadState,
    /// A merge or the like that is not finished.
    pub in_progress: Option<&'static str>,
    pub crustly: Vec<NetChange>,
    /// Changed files Crustly did not touch.
    pub user: Vec<String>,
    pub last_checkpoint: Option<CheckpointInfo>,
}

/// Join the recorded changes of each path since the last commit.
pub(super) fn net(
    repo: &Repo,
    chains: BTreeMap<String, Vec<RecordedChange>>,
) -> Result<Vec<NetChange>> {
    let (dirty, _) = repo.dirty("")?;
    let chains: BTreeMap<_, _> = chains
        .into_iter()
        .filter(|(path, _)| dirty.contains_key(path))
        .collect();
    let paths: Vec<String> = chains.keys().cloned().collect();
    let head = repo.head()?;
    let committed = repo
        .checked_out(head.commit(), &paths, false)
        .map_err(|e| anyhow!(e))?;
    let mut found = Vec::new();
    for (path, rows) in chains {
        let base = committed.get(&path).unwrap_or(&Content::Absent);
        let is_base = |content: &Content| -> Result<bool> {
            Ok(content.is(base) || repo.is_stored(head.commit(), &path, content)?)
        };
        let mut joined: Option<Change> = None;
        let mut outside_scope = false;
        for row in rows.into_iter().filter(|row| row.committed_in.is_none()) {
            outside_scope |= row.outside_scope;
            joined = Some(match joined {
                // Whatever came before is in the last commit, or undone.
                Some(earlier) if !is_base(&row.change.before)? => earlier.then(row.change),
                _ => row.change,
            });
        }
        let Some(change) = joined.filter(|c| !c.before.is(&c.after)) else {
            continue;
        };
        found.push(NetChange {
            was_clean: is_base(&change.before)?,
            current: repo.content(&path, false)?,
            change,
            outside_scope,
        });
    }
    Ok(found)
}

impl GitService {
    /// Crustly's uncommitted changes in a session.
    pub async fn net_changes(&self, session: Uuid) -> Result<Vec<NetChange>> {
        let (top, _) = self.place().await?;
        let chains = self.chains(session, &top).await?;
        self.with_repo(move |repo| net(repo, chains)).await
    }

    pub async fn status(&self, session: Option<Uuid>) -> Result<StatusReport> {
        let crustly = match session {
            Some(session) => self.net_changes(session).await?,
            None => Vec::new(),
        };
        let root = self.root.clone();
        let (head, in_progress, dirty) = self
            .with_repo(move |repo| {
                let (dirty, _) = repo.dirty(&repo.scope(&root))?;
                Ok((repo.head()?, repo.in_progress(), dirty))
            })
            .await?;
        let mut user: Vec<String> = dirty.into_keys().collect();
        user.retain(|path| !crustly.iter().any(|c| c.change.path == *path));
        Ok(StatusReport {
            head,
            in_progress,
            crustly,
            user,
            last_checkpoint: self.checkpoints().await?.into_iter().next(),
        })
    }

    /// The diff of Crustly's changes only.
    pub async fn diff(&self, session: Uuid) -> Result<String> {
        let changes = self.net_changes(session).await?;
        self.with_repo(move |repo| {
            let mut text = String::new();
            for net in &changes {
                if let Some(why) = net.mixed() {
                    text.push_str(&format!("# {}: {why}\n", net.change.path));
                }
                text.push_str(&diff(repo, &net.change.path, &net.change.before)?);
            }
            Ok(text)
        })
        .await
    }
}

/// From `before` to what the file holds now.
pub(super) fn diff(repo: &Repo, path: &str, before: &Content) -> Result<String> {
    let old = match before {
        Content::Absent => Vec::new(),
        Content::NotKept { why, .. } => {
            return Ok(format!(
                "# {path}: its earlier content was not kept ({why})\n"
            ))
        }
        Content::File { blob, .. } | Content::Link { blob } => repo.blob(blob)?,
    };
    let new = match std::fs::symlink_metadata(repo.absolute(path)) {
        Ok(m) if m.is_file() => std::fs::read(repo.absolute(path))?,
        Ok(m) if m.is_symlink() => std::fs::read_link(repo.absolute(path))?
            .to_string_lossy()
            .into_owned()
            .into_bytes(),
        _ => Vec::new(),
    };
    let file = Path::new(path);
    let mut patch = git2::Patch::from_buffers(&old, Some(file), &new, Some(file), None)?;
    if patch.delta().flags().is_binary() {
        return Ok(format!("# {path}: a binary file\n"));
    }
    Ok(String::from_utf8_lossy(&patch.to_buf()?).into_owned())
}

/// How a commit would name a commit id.
pub fn short_id(id: &Uuid) -> String {
    id.simple().to_string()[..8].to_string()
}

fn age(seconds: i64) -> String {
    match seconds.max(0) {
        s if s < 60 => format!("{s} s"),
        s if s < 3_600 => format!("{} min", s / 60),
        s if s < 86_400 => format!("{} h", s / 3_600),
        s => format!("{} d", s / 86_400),
    }
}

fn describe(net: &NetChange) -> String {
    let kind = match (&net.change.before, &net.change.after) {
        (Content::Absent, _) => "new",
        (_, Content::Absent) => "deleted",
        _ => "modified",
    };
    let mut line = format!("  {:<8} {}", kind, net.change.path);
    if net.change.source == Source::Shell {
        line.push_str("  (by a command)");
    }
    if let Some(why) = net.mixed() {
        line.push_str(&format!("  ({why})"));
    }
    if net.outside_scope {
        line.push_str("  (outside the approved proposal)");
    }
    line
}

impl std::fmt::Display for StatusReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.head {
            HeadState::Branch { name, .. } => writeln!(f, "On branch {name}")?,
            HeadState::Detached { commit } => {
                writeln!(f, "Detached at {}", &commit[..commit.len().min(10)])?
            }
            HeadState::Unborn { name } => writeln!(f, "On branch {name}, without a commit yet")?,
        }
        if let Some(what) = self.in_progress {
            writeln!(f, "{what} is in progress")?;
        }
        if self.crustly.is_empty() {
            writeln!(f, "Crustly has no uncommitted changes.")?;
        } else {
            writeln!(f, "Changed by Crustly, not committed:")?;
            for net in &self.crustly {
                writeln!(f, "{}", describe(net))?;
            }
        }
        if !self.user.is_empty() {
            writeln!(f, "Changed by you:")?;
            for path in &self.user {
                writeln!(f, "  {path}")?;
            }
        }
        match &self.last_checkpoint {
            Some(last) => write!(f, "Last checkpoint: {}", last.line()),
            None => write!(f, "No checkpoint yet."),
        }
    }
}

impl CheckpointInfo {
    pub fn line(&self) -> String {
        let checkpoint = &self.checkpoint;
        let now = chrono::Utc::now().timestamp();
        let mut line = format!(
            "{}  {:>6} ago  {} file(s)  {}",
            short_id(&checkpoint.id),
            age(now - checkpoint.created_at),
            self.files,
            checkpoint.label
        );
        if checkpoint.status == super::CheckpointStatus::Undone {
            line.push_str("  [undone]");
        }
        if !checkpoint.missing.is_empty() {
            line.push_str(&format!(
                "  [partial: {} missing]",
                checkpoint.missing.len()
            ));
        }
        line
    }
}

/// The checkpoint a user means by the start of its id.
pub fn find_checkpoint(all: &[CheckpointInfo], prefix: &str) -> Result<Uuid> {
    let prefix = prefix.replace('-', "").to_ascii_lowercase();
    let mut matching = all
        .iter()
        .map(|c| c.checkpoint.id)
        .filter(|id| !prefix.is_empty() && id.simple().to_string().starts_with(&prefix));
    match (matching.next(), matching.next()) {
        (Some(id), None) => Ok(id),
        (None, _) => Err(anyhow!("there is no checkpoint {prefix} here")),
        _ => Err(anyhow!("several checkpoints start with {prefix}")),
    }
}
