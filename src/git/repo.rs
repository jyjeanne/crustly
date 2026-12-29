//! Reading the user's repository through libgit2, which runs no hook, no
//! filter program and no `core.fsmonitor` (docs/git-checkpoints.md, D4).

use crate::llm::agent::edit_set::Content;
use crate::llm::tools::sandbox::resolve_in;
use git2::{ErrorCode, ObjectType, Oid, Repository, RepositoryState, Status, StatusOptions};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HeadState {
    Branch {
        name: String,
        commit: String,
    },
    Detached {
        commit: String,
    },
    /// No commit yet.
    Unborn {
        name: String,
    },
}

impl HeadState {
    pub fn commit(&self) -> Option<&str> {
        match self {
            Self::Branch { commit, .. } | Self::Detached { commit } => Some(commit),
            Self::Unborn { .. } => None,
        }
    }

    pub fn branch(&self) -> Option<&str> {
        match self {
            Self::Branch { name, .. } | Self::Unborn { name } => Some(name),
            Self::Detached { .. } => None,
        }
    }
}

/// `HEAD` and every reference of the user, by name.
pub type Refs = BTreeMap<String, String>;

pub struct Repo {
    pub(super) inner: Repository,
    /// The working tree, symlinks resolved.
    top: PathBuf,
}

/// The status flags of a path that differs from `HEAD`.
pub type Dirty = BTreeMap<String, Status>;

impl Repo {
    /// The repository `dir` is in. The error says why there is none to use.
    pub fn open(dir: &Path) -> Result<Self, String> {
        let inner = Repository::discover(dir).map_err(|e| match e.code() {
            ErrorCode::NotFound => "not a git repository".to_string(),
            _ => format!("the git repository cannot be read: {}", e.message()),
        })?;
        let top = inner
            .workdir()
            .ok_or("the git repository has no working tree")?;
        let top = resolve_in(".", top);
        Ok(Self { inner, top })
    }

    pub fn top(&self) -> &Path {
        &self.top
    }

    /// The git directory of this working tree.
    pub fn git_dir(&self) -> &Path {
        self.inner.path()
    }

    /// Shared by linked working trees.
    pub fn common_dir(&self) -> PathBuf {
        resolve_in(".", self.inner.commondir())
    }

    /// `path`, absolute and resolved, relative to the working tree.
    pub fn relative(&self, path: &Path) -> Option<String> {
        let inside = path.strip_prefix(&self.top).ok()?.to_str()?;
        let inside = if cfg!(windows) {
            inside.replace('\\', "/")
        } else {
            inside.to_string()
        };
        (inside != ".git" && !inside.starts_with(".git/")).then_some(inside)
    }

    /// The part of the repository a session in `root` works in.
    pub fn scope(&self, root: &Path) -> String {
        self.relative(&resolve_in(".", root)).unwrap_or_default()
    }

    pub fn absolute(&self, path: &str) -> PathBuf {
        self.top.join(path)
    }

    pub fn head(&self) -> Result<HeadState, git2::Error> {
        let head = self.inner.find_reference("HEAD")?;
        let Some(target) = head.symbolic_target()?.map(String::from) else {
            let commit = head.peel_to_commit()?.id().to_string();
            return Ok(HeadState::Detached { commit });
        };
        let name = target
            .strip_prefix("refs/heads/")
            .unwrap_or(&target)
            .to_string();
        match self.inner.find_reference(&target) {
            Ok(branch) => Ok(HeadState::Branch {
                name,
                commit: branch.peel_to_commit()?.id().to_string(),
            }),
            Err(e) if e.code() == ErrorCode::NotFound => Ok(HeadState::Unborn { name }),
            Err(e) => Err(e),
        }
    }

    /// The tree of `commit`.
    pub(super) fn tree(&self, commit: Option<&str>) -> Result<Option<git2::Tree<'_>>, git2::Error> {
        let Some(commit) = commit else {
            return Ok(None);
        };
        let commit = self.inner.find_commit(Oid::from_str(commit)?)?;
        commit.tree().map(Some)
    }

    /// What keeps git from making an ordinary commit now.
    pub fn in_progress(&self) -> Option<&'static str> {
        Some(match self.inner.state() {
            RepositoryState::Clean => return None,
            RepositoryState::Merge => "a merge",
            RepositoryState::Revert | RepositoryState::RevertSequence => "a revert",
            RepositoryState::CherryPick | RepositoryState::CherryPickSequence => "a cherry-pick",
            RepositoryState::Bisect => "a bisect",
            RepositoryState::Rebase
            | RepositoryState::RebaseInteractive
            | RepositoryState::RebaseMerge => "a rebase",
            RepositoryState::ApplyMailbox | RepositoryState::ApplyMailboxOrRebase => {
                "applying patches"
            }
        })
    }

    /// The references the user has, without Crustly's own.
    pub fn refs(&self) -> Result<Refs, git2::Error> {
        let mut refs = Refs::new();
        let head = self.inner.find_reference("HEAD")?;
        let text = match head.symbolic_target()? {
            Some(target) => target.to_string(),
            None => head.target().map(|t| t.to_string()).unwrap_or_default(),
        };
        refs.insert("HEAD".to_string(), text);
        for reference in self.inner.references()? {
            let reference = reference?;
            let name = String::from_utf8_lossy(reference.name_bytes()).into_owned();
            if name.starts_with("refs/crustly/") {
                continue;
            }
            if let Some(target) = reference.target() {
                refs.insert(name, target.to_string());
            }
        }
        Ok(refs)
    }

    /// Whether the history of `commit` holds `other`.
    pub fn contains(&self, commit: &str, other: &str) -> bool {
        let (Ok(commit), Ok(other)) = (Oid::from_str(commit), Oid::from_str(other)) else {
            return false;
        };
        commit == other
            || self
                .inner
                .graph_descendant_of(commit, other)
                .unwrap_or(false)
    }

    /// The paths under `scope` that differ from `HEAD`, untracked files
    /// included. The second list names what cannot be handled.
    pub fn dirty(&self, scope: &str) -> Result<(Dirty, Vec<String>), git2::Error> {
        let mut options = StatusOptions::new();
        options
            .include_untracked(true)
            .recurse_untracked_dirs(true)
            .exclude_submodules(true)
            .disable_pathspec_match(true)
            .update_index(false);
        if !scope.is_empty() {
            options.pathspec(scope)?;
        }
        let mut dirty = Dirty::new();
        let mut unusable = Vec::new();
        for entry in self.inner.statuses(Some(&mut options))?.iter() {
            match std::str::from_utf8(entry.path_bytes()) {
                Ok(path) if path.ends_with('/') => {
                    unusable.push(format!("{path} (a repository of its own)"));
                }
                Ok(path) => {
                    dirty.insert(path.to_string(), entry.status());
                }
                Err(_) => {
                    let path = String::from_utf8_lossy(entry.path_bytes());
                    unusable.push(format!("{path} (its name is not UTF-8)"));
                }
            }
        }
        Ok((dirty, unusable))
    }

    /// Whether git knows `path`: it is in the index or in `HEAD`.
    pub fn is_tracked(&self, path: &str) -> bool {
        let staged = self
            .inner
            .index()
            .is_ok_and(|index| index.get_path(Path::new(path), 0).is_some());
        staged || {
            let head = self.head().ok();
            let tree = head.and_then(|h| self.tree(h.commit()).ok().flatten());
            tree.is_some_and(|tree| tree.get_path(Path::new(path)).is_ok())
        }
    }

    /// What `path` holds now. With `store`, its bytes are put in the object
    /// database, as they are.
    pub fn content(&self, path: &str, store: bool) -> std::io::Result<Content> {
        let file = self.absolute(path);
        let metadata = match std::fs::symlink_metadata(&file) {
            Ok(metadata) => metadata,
            Err(e) if is_absent(&e) => return Ok(Content::Absent),
            Err(e) => return Err(e),
        };
        let blob = |bytes: &[u8]| {
            let id = if store {
                self.inner.blob(bytes)
            } else {
                Oid::hash_object(ObjectType::Blob, bytes)
            };
            id.map(|id| id.to_string()).map_err(std::io::Error::other)
        };
        if metadata.is_symlink() {
            let target = std::fs::read_link(&file)?;
            return Ok(Content::Link {
                blob: blob(&link_bytes(&target))?,
            });
        }
        if !metadata.is_file() {
            return Ok(Content::NotKept {
                blob: None,
                why: "not a file".to_string(),
            });
        }
        let bytes = match std::fs::read(&file) {
            Ok(bytes) => bytes,
            Err(e) if is_absent(&e) => return Ok(Content::Absent),
            Err(e) => return Err(e),
        };
        Ok(Content::File {
            blob: blob(&bytes)?,
            executable: is_executable(&metadata),
        })
    }

    /// The bytes of a stored blob.
    pub fn blob(&self, id: &str) -> Result<Vec<u8>, git2::Error> {
        Ok(self.inner.find_blob(Oid::from_str(id)?)?.content().to_vec())
    }

    /// The program git runs to convert `path`, when there is one: its
    /// content cannot be produced here.
    pub(super) fn external_filter(&self, path: &str) -> Option<String> {
        let flags = git2::AttrCheckFlags::FILE_THEN_INDEX;
        let name = self
            .inner
            .get_attr(Path::new(path), "filter", flags)
            .ok()??;
        (!matches!(name, "" | "false" | "true")).then(|| name.to_string())
    }

    /// What git would check out for `paths` from `commit`, as raw bytes; put
    /// in the object database with `store`. A path that is not in the commit
    /// is absent.
    pub fn checked_out(
        &self,
        commit: Option<&str>,
        paths: &[String],
        store: bool,
    ) -> Result<BTreeMap<String, Content>, String> {
        match self.tree(commit).map_err(|e| e.message().to_string())? {
            Some(tree) => self.checked_out_tree(&tree, paths, store),
            None => Ok(paths.iter().map(|p| (p.clone(), Content::Absent)).collect()),
        }
    }

    /// Whether git would store `content` at `path` as `commit` holds it: line
    /// endings may differ from what it checks out, and `git status` says that
    /// the file is unchanged.
    pub(super) fn is_stored(
        &self,
        commit: Option<&str>,
        path: &str,
        content: &Content,
    ) -> Result<bool, git2::Error> {
        let Content::File { blob, executable } = content else {
            return Ok(false);
        };
        let tree = self.tree(commit)?;
        let Some(entry) = tree.and_then(|t| t.get_path(Path::new(path)).ok()) else {
            return Ok(false);
        };
        let mode_differs = cfg!(unix) && *executable != (entry.filemode() == 0o100755);
        if mode_differs || self.external_filter(path).is_some() {
            return Ok(false);
        }
        let bytes = self.blob(blob)?;
        let mut writer = self.inner.blob_writer(Some(Path::new(path)))?;
        std::io::Write::write_all(&mut writer, &bytes)
            .map_err(|e| git2::Error::from_str(&e.to_string()))?;
        Ok(writer.commit()? == entry.id())
    }

    /// The same, from a tree.
    pub(super) fn checked_out_tree(
        &self,
        tree: &git2::Tree<'_>,
        paths: &[String],
        store: bool,
    ) -> Result<BTreeMap<String, Content>, String> {
        let error = |e: git2::Error| e.message().to_string();
        let mut found = BTreeMap::new();
        let mut files = Vec::new();
        for path in paths {
            let content = match tree.get_path(Path::new(path)) {
                Err(_) => Content::Absent,
                Ok(entry) if entry.filemode() == 0o120000 => Content::Link {
                    blob: entry.id().to_string(),
                },
                Ok(entry) if entry.kind() != Some(ObjectType::Blob) => Content::NotKept {
                    blob: None,
                    why: "not a file".to_string(),
                },
                Ok(entry) => match self.external_filter(path) {
                    Some(filter) => Content::NotKept {
                        blob: None,
                        why: format!("stored through the filter `{filter}`"),
                    },
                    None => {
                        files.push((path.clone(), entry.filemode() == 0o100755));
                        continue;
                    }
                },
            };
            found.insert(path.clone(), content);
        }
        if files.is_empty() {
            return Ok(found);
        }
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let mut checkout = git2::build::CheckoutBuilder::new();
        checkout
            .force()
            .recreate_missing(true)
            .update_index(false)
            .refresh(false)
            .disable_pathspec_match(true)
            .target_dir(dir.path());
        for (path, _) in &files {
            checkout.path(path.as_str()).map_err(error)?;
        }
        self.inner
            .checkout_tree(tree.as_object(), Some(&mut checkout))
            .map_err(error)?;
        for (path, executable) in files {
            let bytes = std::fs::read(dir.path().join(&path)).map_err(|e| e.to_string())?;
            let blob = if store {
                self.inner.blob(&bytes)
            } else {
                Oid::hash_object(ObjectType::Blob, &bytes)
            };
            let blob = blob.map_err(error)?.to_string();
            let executable = executable && cfg!(unix);
            found.insert(path, Content::File { blob, executable });
        }
        Ok(found)
    }
}

/// Nothing is there, or a parent is not a directory.
pub(super) fn is_absent(e: &std::io::Error) -> bool {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    matches!(e.kind(), NotFound | NotADirectory)
}

#[cfg(unix)]
fn link_bytes(target: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    target.as_os_str().as_bytes().to_vec()
}

#[cfg(not(unix))]
fn link_bytes(target: &Path) -> Vec<u8> {
    target.to_string_lossy().replace('\\', "/").into_bytes()
}

#[cfg(unix)]
pub(super) fn is_executable(metadata: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    metadata.permissions().mode() & 0o100 != 0
}

#[cfg(not(unix))]
pub(super) fn is_executable(_: &std::fs::Metadata) -> bool {
    false
}
