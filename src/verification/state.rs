//! The source state a verdict is about (§4.2): the content of the files
//! `project::inventory` lists.

use super::flags::Counts;
use crate::project::inventory::{self, InventoryOptions};
use crate::project::{hex, StopSignal};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

/// Of a larger file, only the size and the time of its last change count.
const MAX_HASHED: u64 = 32 << 20;
/// Tests and suppressions are counted in smaller files only.
const MAX_COUNTED: u64 = 1 << 20;
/// A file changed this shortly before it was read can change again without
/// another time: file systems keep times with up to 2 s between them.
const SETTLED: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileState {
    pub hash: String,
    /// What a false fix would remove or add.
    pub counts: Counts,
}

/// The files of a project at one moment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceState {
    pub files: BTreeMap<String, FileState>,
    /// The inventory reached one of its limits: the state then covers the
    /// edited files only (VER-10).
    pub truncated: bool,
    edited: BTreeSet<String>,
}

impl SourceState {
    /// SHA-256 over the paths and contents, cut to 16 hex digits.
    pub fn id(&self) -> String {
        let mut hasher = Sha256::new();
        let mut add = |path: &str, hash: &str| {
            hasher.update((path.len() as u64).to_be_bytes());
            hasher.update(path);
            hasher.update(hash);
        };
        if self.truncated {
            for path in &self.edited {
                add(path, self.files.get(path).map_or("", |f| &f.hash));
            }
        } else {
            for (path, file) in &self.files {
                add(path, &file.hash);
            }
        }
        hex(&hasher.finalize())[..16].to_string()
    }

    /// The paths whose content is not what it was in `before`: changed, new
    /// or gone.
    pub fn changes_since(&self, before: &Self) -> BTreeSet<String> {
        // Of a cut inventory, a file that is missing may only be cut.
        let cut = self.truncated || before.truncated;
        let all: BTreeSet<&String> = self.files.keys().chain(before.files.keys()).collect();
        all.into_iter()
            .filter(|path| {
                let (now, then) = (self.files.get(*path), before.files.get(*path));
                match (now, then) {
                    (Some(now), Some(then)) => now.hash != then.hash,
                    _ => !cut || self.edited.contains(*path),
                }
            })
            .cloned()
            .collect()
    }
}

struct Known {
    size: u64,
    modified: Option<SystemTime>,
    state: FileState,
    /// Whether the same size and time mean the same content.
    settled: bool,
}

/// Content hashes by path: a file is read again only when its size or time
/// changed.
pub struct StateCache {
    root: PathBuf,
    options: InventoryOptions,
    known: Mutex<HashMap<String, Known>>,
}

impl StateCache {
    pub fn new(root: PathBuf, options: InventoryOptions) -> Self {
        Self {
            root,
            options,
            known: Mutex::default(),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The state now. `edited` holds the paths a cut inventory must not
    /// lose. Reads files: call it off the async threads.
    pub fn take(&self, edited: &BTreeSet<String>) -> SourceState {
        let stop = StopSignal::within(Duration::from_secs(60));
        // The home directory is not a project: only what was edited counts.
        let inventory = match crate::project::root::is_too_broad(&self.root) {
            true => None,
            false => inventory::scan(&self.root, &self.options, &stop)
                .map_err(|e| tracing::warn!("source state: {e}"))
                .ok(),
        };
        let truncated = inventory.as_ref().is_none_or(|i| !i.truncated.is_empty());
        let mut paths: BTreeSet<String> = inventory
            .into_iter()
            .flat_map(|i| i.files)
            .map(|f| f.path)
            .filter(|p| !is_own_file(p))
            .collect();
        if truncated {
            paths.extend(edited.iter().cloned());
        }
        let mut known = self.known.lock().unwrap_or_else(|e| e.into_inner());
        let mut files = BTreeMap::new();
        for path in paths {
            if let Some(state) = self.read(&path, &mut known) {
                files.insert(path, state);
            }
        }
        known.retain(|path, _| files.contains_key(path));
        SourceState {
            files,
            truncated,
            edited: edited.clone(),
        }
    }

    fn read(&self, path: &str, known: &mut HashMap<String, Known>) -> Option<FileState> {
        let file = self.root.join(path);
        let metadata = std::fs::symlink_metadata(&file).ok()?;
        if !metadata.is_file() {
            return None;
        }
        let (size, modified) = (metadata.len(), metadata.modified().ok());
        if let Some(known) = known.get(path) {
            if known.settled && known.size == size && known.modified == modified {
                return Some(known.state.clone());
            }
        }
        let now = SystemTime::now();
        let state = if size > MAX_HASHED {
            FileState {
                hash: format!("{size} {modified:?}"),
                counts: Counts::default(),
            }
        } else {
            let bytes = std::fs::read(&file).ok()?;
            FileState {
                hash: hex(&Sha256::digest(&bytes)),
                counts: match size <= MAX_COUNTED {
                    true => Counts::of(path, &String::from_utf8_lossy(&bytes)),
                    false => Counts::default(),
                },
            }
        };
        let settled = modified
            .and_then(|m| now.duration_since(m).ok())
            .is_some_and(|age| age >= SETTLED);
        known.insert(
            path.to_string(),
            Known {
                size,
                modified,
                state: state.clone(),
                settled,
            },
        );
        Some(state)
    }
}

/// Files Crustly keeps beside the sources: they are not the project's.
fn is_own_file(path: &str) -> bool {
    path.starts_with(".crustly_plan_") || path.starts_with(".crustly/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cache(root: &Path) -> StateCache {
        StateCache::new(root.to_path_buf(), InventoryOptions::default())
    }

    #[test]
    fn a_state_follows_the_content() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| std::fs::write(dir.path().join(name), text).unwrap();
        write("a.rs", "one");
        write(".gitignore", "*.log\n");
        let cache = cache(dir.path());
        let none = BTreeSet::new();
        let first = cache.take(&none);
        // Same size, at once: the time alone may not tell.
        write("a.rs", "two");
        let second = cache.take(&none);
        assert_ne!(first.id(), second.id());
        assert_eq!(second.changes_since(&first), ["a.rs".to_string()].into());

        write("x.log", "ignored");
        write(".crustly_plan_1.json", "{}");
        assert_eq!(cache.take(&none).id(), second.id());
        write("b.rs", "new");
        std::fs::remove_file(dir.path().join("a.rs")).unwrap();
        let third = cache.take(&none);
        let changed = ["a.rs".to_string(), "b.rs".to_string()].into();
        assert_eq!(third.changes_since(&second), changed);
        write("a.rs", "two");
        std::fs::remove_file(dir.path().join("b.rs")).unwrap();
        assert_eq!(cache.take(&none).id(), second.id());
    }

    #[test]
    fn a_cut_inventory_covers_the_edited_files() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["a.rs", "b.rs", "c.rs"] {
            std::fs::write(dir.path().join(name), name).unwrap();
        }
        let options = InventoryOptions {
            max_files: 1,
            ..Default::default()
        };
        let cache = StateCache::new(dir.path().to_path_buf(), options);
        let edited = BTreeSet::from(["c.rs".to_string()]);
        let first = cache.take(&edited);
        assert!(first.truncated);
        std::fs::write(dir.path().join("b.rs"), "x").unwrap();
        assert_eq!(cache.take(&edited).id(), first.id());
        std::fs::write(dir.path().join("c.rs"), "x").unwrap();
        let second = cache.take(&edited);
        assert_ne!(second.id(), first.id());
        assert_eq!(second.changes_since(&first), edited);
    }
}
