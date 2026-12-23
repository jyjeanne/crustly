//! Snapshots under `refs/crustly/` (docs/git-checkpoints.md §5.1, §5.2).
//!
//! A snapshot is a commit no branch contains, built with an index in memory:
//! neither the user's index nor `HEAD` is touched.

use super::repo::Repo;
use super::{Checkpoint, CheckpointStatus};
use crate::llm::agent::edit_set::Content;
use git2::{Index, IndexEntry, IndexTime, Oid, Signature, Status};
use std::collections::{BTreeMap, HashMap};
use std::time::UNIX_EPOCH;
use uuid::Uuid;

pub const PREFIX: &str = "refs/crustly/";

/// Untracked files that are not captured (GIT-12).
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_file: u64,
    pub max_total: u64,
}

/// Tells a file that was not written since.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    len: u64,
    modified: u128,
    changed: (i64, i64),
}

impl Stamp {
    pub fn of(repo: &Repo, path: &str) -> Option<Self> {
        let metadata = std::fs::symlink_metadata(repo.absolute(path)).ok()?;
        let modified = metadata.modified().ok()?.duration_since(UNIX_EPOCH);
        #[cfg(unix)]
        let changed = {
            use std::os::unix::fs::MetadataExt;
            (metadata.ctime(), metadata.ctime_nsec())
        };
        #[cfg(not(unix))]
        let changed = (0, 0);
        Some(Self {
            len: metadata.len(),
            modified: modified.map_or(0, |d| d.as_nanos()),
            changed,
        })
    }

    pub fn is_larger_than(&self, size: u64) -> bool {
        self.len > size
    }

    /// When the file was last touched in any way, in seconds, if the system
    /// tells.
    pub fn changed_secs(&self) -> Option<i64> {
        cfg!(unix).then_some(self.changed.0)
    }
}

/// Files larger than this are read again only when their stamp changed.
const CACHED_FROM: u64 = 1_000_000;

/// Contents of large files, by path.
pub type Cache = HashMap<String, (Stamp, Content)>;

#[derive(Debug, Clone)]
pub struct Captured {
    pub content: Content,
    pub stamp: Option<Stamp>,
    /// Untracked, or not.
    pub untracked: bool,
}

/// The dirty files of a working tree, stored.
#[derive(Debug, Default)]
pub struct Capture {
    pub files: BTreeMap<String, Captured>,
    /// What was not captured, and why.
    pub missing: Vec<String>,
}

/// Whether a file's name says that it holds a secret.
pub fn is_secret_name(path: &str) -> bool {
    crate::project::inventory::is_secret_name(path.rsplit('/').next().unwrap_or(path))
}

/// Store the dirty files under `scope`.
pub fn capture(
    repo: &Repo,
    scope: &str,
    limits: Limits,
    cache: &mut Cache,
) -> Result<Capture, String> {
    let (dirty, unusable) = repo.dirty(scope).map_err(|e| e.message().to_string())?;
    let mut capture = Capture {
        missing: unusable,
        ..Default::default()
    };
    let mut total = 0;
    for (path, status) in dirty {
        let untracked = status.contains(Status::WT_NEW) && !status.contains(Status::INDEX_NEW);
        let stamp = Stamp::of(repo, &path);
        let size = stamp.map_or(0, |s| s.len);
        let content = if untracked && size > limits.max_file {
            not_kept(None, "too large")
        } else if untracked && total + size > limits.max_total {
            not_kept(None, "too much in total")
        } else if untracked && is_secret_name(&path) {
            let content = read(repo, &path, stamp, false, cache)?;
            not_kept(content.blob().map(String::from), "named like a secret")
        } else {
            if untracked {
                total += size;
            }
            read(repo, &path, stamp, true, cache)?
        };
        if let Content::NotKept { why, .. } = &content {
            capture.missing.push(format!("{path} ({why})"));
        }
        let captured = Captured {
            content,
            stamp,
            untracked,
        };
        capture.files.insert(path, captured);
    }
    Ok(capture)
}

/// Take the checkpoint of the files under `scope`. It has no row yet.
pub fn take(
    repo: &Repo,
    session: Uuid,
    label: &str,
    scope: &str,
    limits: Limits,
    cache: &mut Cache,
) -> anyhow::Result<Checkpoint> {
    let id = Uuid::new_v4();
    let head = repo.head()?;
    let capture = capture(repo, scope, limits, cache).map_err(|e| anyhow::anyhow!(e))?;
    let files = capture.files.into_iter();
    let entries = files.map(|(path, file)| (path, file.content)).collect();
    write(repo, id, session, "start", head.commit(), &entries)?;
    Ok(Checkpoint {
        id,
        session_id: session,
        plan_id: None,
        worktree: repo.top().to_path_buf(),
        head,
        label: label.to_string(),
        missing: capture.missing,
        status: CheckpointStatus::Open,
        created_at: chrono::Utc::now().timestamp(),
    })
}

fn not_kept(blob: Option<String>, why: &str) -> Content {
    Content::NotKept {
        blob,
        why: why.to_string(),
    }
}

/// The content of a file, stored when `store` is set; a large one is not
/// read again while its stamp stays. One that cannot be read is not kept.
pub fn read(
    repo: &Repo,
    path: &str,
    stamp: Option<Stamp>,
    store: bool,
    cache: &mut Cache,
) -> Result<Content, String> {
    let large = stamp.filter(|s| s.len >= CACHED_FROM);
    if let Some((known, content)) = cache.get(path) {
        if large == Some(*known) {
            return Ok(content.clone());
        }
    }
    let content = match repo.content(path, store) {
        Ok(content) => content,
        // From git: nothing can be stored at all.
        Err(e) if e.kind() == std::io::ErrorKind::Other => return Err(format!("{path}: {e}")),
        Err(e) => return Ok(not_kept(None, &format!("cannot be read: {e}"))),
    };
    if let (Some(stamp), true) = (large, store) {
        cache.insert(path.to_string(), (stamp, content.clone()));
    }
    Ok(content)
}

/// The content of a path an edit tool is about to write: kept whatever its
/// size, unless it is an untracked file named like a secret (GIT-13).
pub fn before_edit(repo: &Repo, path: &str) -> Result<Content, String> {
    let secret = is_secret_name(path) && !repo.is_tracked(path);
    let content = repo
        .content(path, !secret)
        .map_err(|e| format!("{path}: {e}"))?;
    Ok(match (secret, &content) {
        (true, Content::File { blob, .. } | Content::Link { blob }) => {
            not_kept(Some(blob.clone()), "named like a secret")
        }
        _ => content,
    })
}

/// Commit `entries` on top of `base` to `refs/crustly/<id>/<name>`.
pub fn write(
    repo: &Repo,
    id: Uuid,
    session: Uuid,
    name: &str,
    base: Option<&str>,
    entries: &BTreeMap<String, Content>,
) -> Result<(), git2::Error> {
    let mut index = Index::new()?;
    if let Some(tree) = repo.tree(base)? {
        index.read_tree(&tree)?;
    }
    for (path, content) in entries {
        let mode = match content {
            Content::File {
                executable: true, ..
            } => 0o100755,
            Content::File { .. } => 0o100644,
            Content::Link { .. } => 0o120000,
            Content::Absent | Content::NotKept { .. } => {
                index.remove(std::path::Path::new(path), 0).ok();
                continue;
            }
        };
        index.add(&entry(path, mode, content.blob().unwrap_or_default())?)?;
    }
    let git = &repo.inner;
    let tree = git.find_tree(index.write_tree_to(git)?)?;
    let parent = match base {
        Some(commit) => Some(git.find_commit(Oid::from_str(commit)?)?),
        None => None,
    };
    let parents: Vec<_> = parent.iter().collect();
    let author = Signature::now("Crustly", "crustly@localhost")?;
    let message = format!("Crustly checkpoint\n\nid: {id}\nsession: {session}\nformat: 1\n");
    let commit = git.commit(None, &author, &author, &message, &tree, &parents)?;
    git.reference(&format!("{PREFIX}{id}/{name}"), commit, true, "")?;
    Ok(())
}

pub(super) fn entry(path: &str, mode: u32, blob: &str) -> Result<IndexEntry, git2::Error> {
    let zero = IndexTime::new(0, 0);
    Ok(IndexEntry {
        ctime: zero,
        mtime: zero,
        dev: 0,
        ino: 0,
        mode,
        uid: 0,
        gid: 0,
        file_size: 0,
        id: Oid::from_str(blob)?,
        flags: 0,
        flags_extended: 0,
        path: path.as_bytes().to_vec(),
    })
}

/// The commit of `refs/crustly/<id>/<name>`.
pub fn tip(repo: &Repo, id: Uuid, name: &str) -> Option<String> {
    let reference = repo.inner.find_reference(&format!("{PREFIX}{id}/{name}"));
    Some(reference.ok()?.target()?.to_string())
}

/// Keep `tips` reachable (GIT-67). Those of another repository cannot be kept
/// in this one.
pub fn pin<'a>(
    repo: &Repo,
    id: Uuid,
    tips: impl IntoIterator<Item = &'a String>,
) -> Result<(), git2::Error> {
    let prefix = format!("{PREFIX}{id}/tips/");
    let mut known = Vec::new();
    for reference in repo.inner.references_glob(&format!("{prefix}*"))? {
        known.extend(reference?.target().map(|t| t.to_string()));
    }
    let objects = repo.inner.odb()?;
    for tip in tips {
        if known.contains(tip) || !objects.exists(Oid::from_str(tip)?) {
            continue;
        }
        let name = format!("{prefix}{}", known.len());
        repo.inner.reference(&name, Oid::from_str(tip)?, true, "")?;
        known.push(tip.clone());
    }
    Ok(())
}

/// Delete everything kept for a checkpoint. Nothing outside
/// `refs/crustly/` can be named this way (GIT-5).
pub fn remove(repo: &Repo, id: Uuid) -> Result<(), git2::Error> {
    let mut names = Vec::new();
    for reference in repo.inner.references_glob(&format!("{PREFIX}{id}/*"))? {
        names.extend(reference?.name().map(String::from));
    }
    for name in names {
        repo.inner.find_reference(&name)?.delete()?;
    }
    Ok(())
}

/// The checkpoints that have refs, with the time of their commit.
pub fn stored(repo: &Repo) -> Result<BTreeMap<Uuid, i64>, git2::Error> {
    let mut found = BTreeMap::new();
    for reference in repo.inner.references_glob(&format!("{PREFIX}*"))? {
        let reference = reference?;
        let Ok(name) = reference.name() else {
            continue;
        };
        let id = name[PREFIX.len()..].split('/').next().unwrap_or_default();
        let Ok(id) = id.parse::<Uuid>() else {
            continue;
        };
        let time = reference.peel_to_commit().map_or(0, |c| c.time().seconds());
        // A pinned tip is the user's commit: its age says nothing.
        if !name.contains("/tips/") {
            let known = found.entry(id).or_insert(time);
            *known = (*known).max(time);
        }
    }
    Ok(found)
}
