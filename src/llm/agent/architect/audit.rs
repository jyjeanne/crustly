//! What changed in the working tree while the editor worked, whoever
//! changed it: a shell command can write files that no scope check saw
//! (docs/architect-editor.md §7.4). Read through libgit2, which runs no
//! program a repository could name in its configuration.

use crate::llm::agent::proposal::hash_file;
use crate::llm::tools::sandbox::resolve_in;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Component, Path, PathBuf};

/// The state of a Git working tree: where HEAD is, and the content hash of
/// every file that differs from it.
pub struct TreeState {
    head: Option<git2::Oid>,
    modified: BTreeMap<PathBuf, Option<String>>,
}

impl TreeState {
    /// `None` outside Git, or when Git's state cannot be read.
    pub fn read(root: &Path) -> Option<Self> {
        let repository = git2::Repository::discover(root).ok()?;
        let top = repository.workdir()?.to_path_buf();
        let mut options = git2::StatusOptions::new();
        options
            .include_untracked(true)
            .recurse_untracked_dirs(true)
            .include_ignored(false)
            .update_index(false);
        let statuses = repository.statuses(Some(&mut options)).ok()?;
        let modified = statuses
            .iter()
            .filter_map(|entry| Some(top.join(entry.path().ok()?)))
            .map(|path| (path.clone(), hash_file(&path)))
            .collect();
        Some(Self {
            head: head(&repository),
            modified,
        })
    }

    /// Files with uncommitted changes, absolute.
    pub fn modified(&self, root: &Path) -> HashSet<PathBuf> {
        self.modified
            .keys()
            .map(|path| resolve_in(&path.to_string_lossy(), root))
            .collect()
    }

    /// The files that changed since, except `planned` ones (absolute,
    /// resolved) and Crustly's own. Relative to `root` when below it.
    /// `None` when the state can no longer be read.
    pub fn changed_since(&self, root: &Path, planned: &HashSet<PathBuf>) -> Option<Vec<String>> {
        let now = Self::read(root)?;
        let mut changed: BTreeSet<PathBuf> = self
            .modified
            .keys()
            .chain(now.modified.keys())
            .filter(
                |path| match (self.modified.get(*path), now.modified.get(*path)) {
                    (Some(before), Some(after)) => before != after,
                    // Clean on one side only.
                    _ => true,
                },
            )
            .cloned()
            .collect();
        if self.head != now.head {
            // Committed meanwhile: clean again, but changed. A file whose
            // change was only committed is the same as before.
            let committed = committed_between(root, self.head, now.head).unwrap_or_default();
            let same = |path: &PathBuf| {
                self.modified
                    .get(path)
                    .is_some_and(|before| *before == hash_file(path))
            };
            changed.extend(committed);
            changed.retain(|path| !same(path));
        }
        let top = resolve_in(".", root);
        Some(
            changed
                .into_iter()
                .map(|path| resolve_in(&path.to_string_lossy(), root))
                .filter(|path| !planned.contains(path) && !is_crustlys(path))
                .map(|path| {
                    path.strip_prefix(&top)
                        .unwrap_or(&path)
                        .to_string_lossy()
                        .replace('\\', "/")
                })
                .collect(),
        )
    }
}

fn head(repository: &git2::Repository) -> Option<git2::Oid> {
    repository.head().ok()?.target()
}

fn committed_between(
    root: &Path,
    from: Option<git2::Oid>,
    to: Option<git2::Oid>,
) -> Option<Vec<PathBuf>> {
    let repository = git2::Repository::discover(root).ok()?;
    let top = repository.workdir()?.to_path_buf();
    let tree =
        |oid: Option<git2::Oid>| oid.and_then(|oid| repository.find_commit(oid).ok()?.tree().ok());
    let diff = repository
        .diff_tree_to_tree(tree(from).as_ref(), tree(to).as_ref(), None)
        .ok()?;
    Some(
        diff.deltas()
            .flat_map(|d| [d.old_file().path(), d.new_file().path()])
            .flatten()
            .map(|path| top.join(path))
            .collect(),
    )
}

/// Files Crustly itself writes while it works.
fn is_crustlys(path: &Path) -> bool {
    path.components().any(|part| match part {
        Component::Normal(name) => {
            name == ".crustly" || name.to_string_lossy().starts_with(".crustly_plan_")
        }
        _ => false,
    })
}

/// Lines added and removed between two contents; `None` for a binary file.
pub fn line_counts(before: &[u8], after: &[u8]) -> Option<(usize, usize)> {
    if before.contains(&0) || after.contains(&0) {
        return None;
    }
    if before == after {
        return Some((0, 0));
    }
    let patch = git2::Patch::from_buffers(before, None, after, None, None).ok()?;
    let (_, added, removed) = patch.line_stats().ok()?;
    Some((added, removed))
}
