//! What a formatter overwrote outside the request (VER-29): kept until the
//! user asks for it back. Never put back by itself, and never with git.

use crate::project::inventory::{file_name, is_secret_name};
use crate::project::{sha256_hex, write};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

/// Without room for all the files it may write, a formatter is not run.
const MAX_BYTES: usize = 64 << 20;
const DIR: &str = "verification-restore";
const MANIFEST: &str = "manifest.json";

/// File contents, kept in memory while a formatter runs.
pub struct Saved(BTreeMap<String, Vec<u8>>);

impl Saved {
    /// Read `needed`, and as many of `others` as there is room for. `None`
    /// when a needed one cannot be kept.
    pub fn read(root: &Path, needed: &BTreeSet<String>, others: &BTreeSet<String>) -> Option<Self> {
        let mut files = BTreeMap::new();
        let mut room = MAX_BYTES;
        let mut add = |path: &String| -> Option<()> {
            let file = root.join(path);
            let size = usize::try_from(std::fs::metadata(&file).ok()?.len()).ok()?;
            if size > room || is_secret_name(file_name(path)) {
                return None;
            }
            let bytes = std::fs::read(&file).ok()?;
            room = room.checked_sub(bytes.len())?;
            files.insert(path.clone(), bytes);
            Some(())
        };
        for path in needed {
            add(path)?;
        }
        for path in others.difference(needed) {
            let _ = add(path);
        }
        Some(Self(files))
    }

    /// Store the content of `paths` as it was, for [`restore`], beside what
    /// is kept already. Gives the paths whose content is not known.
    pub fn keep(&self, root: &Path, paths: &BTreeSet<String>) -> io::Result<Vec<String>> {
        let (known, unknown): (Vec<_>, Vec<_>) =
            paths.iter().cloned().partition(|p| self.0.contains_key(p));
        if known.is_empty() {
            return Ok(unknown);
        }
        let dir = write::ensure_private_dir(root, "cache")?.join(DIR);
        std::fs::create_dir_all(&dir)?;
        let mut entries: Vec<Entry> = match std::fs::read(dir.join(MANIFEST)) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e),
        };
        let mut next = entries.iter().map(|e| e.index + 1).max().unwrap_or(0);
        for path in known {
            let bytes = &self.0[&path];
            let after = std::fs::read(root.join(&path)).ok().map(|b| sha256_hex(&b));
            let before = Some(sha256_hex(bytes));
            // Only formatters wrote it since: the oldest content is the
            // user's. Otherwise the user has changed it meanwhile.
            let newest = entries.iter_mut().rfind(|e| e.path == path);
            if let Some(old) = newest.filter(|e| e.after == before) {
                old.after = after;
                continue;
            }
            std::fs::write(dir.join(next.to_string()), bytes)?;
            entries.push(Entry {
                path,
                index: next,
                after,
            });
            next += 1;
        }
        write_manifest(&dir, &entries)?;
        Ok(unknown)
    }
}

/// A manifest cut short would lose what is kept.
fn write_manifest(dir: &Path, entries: &[Entry]) -> io::Result<()> {
    let new = dir.join("manifest.new");
    std::fs::write(&new, serde_json::to_vec(entries)?)?;
    std::fs::rename(new, dir.join(MANIFEST))
}

#[derive(Serialize, Deserialize)]
struct Entry {
    path: String,
    index: usize,
    /// Hash of what the formatter wrote; `None` when it removed the file.
    after: Option<String>,
}

/// Put the kept files back. The first list has those restored, the second
/// those left alone because they changed since, with where their earlier
/// content stays. `None`: nothing is kept.
pub fn restore(root: &Path) -> io::Result<Option<(Vec<String>, Vec<String>)>> {
    let dir: PathBuf = root.join(".crustly/cache").join(DIR);
    let manifest = match std::fs::read(dir.join(MANIFEST)) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let entries: Vec<Entry> = serde_json::from_slice(&manifest)?;
    let (mut restored, mut left) = (Vec::new(), Vec::new());
    let mut kept = Vec::new();
    // The newest content of a file first: it is what the last run replaced.
    for entry in entries.into_iter().rev() {
        // `read_target` refuses a path that leaves the project.
        let now = write::read_target(root, &entry.path).map_err(io::Error::other)?;
        let done = restored.contains(&entry.path);
        if done || now.map(|b| sha256_hex(&b)) != entry.after {
            left.push(format!(
                "{} (earlier content: .crustly/cache/{DIR}/{})",
                entry.path, entry.index
            ));
            kept.push(entry);
            continue;
        }
        let bytes = std::fs::read(dir.join(entry.index.to_string()))?;
        std::fs::write(root.join(&entry.path), bytes)?;
        restored.push(entry.path);
    }
    if kept.is_empty() {
        std::fs::remove_dir_all(&dir)?;
    } else {
        kept.reverse();
        write_manifest(&dir, &kept)?;
    }
    Ok(Some((restored, left)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_overrun_keeps_the_first_content() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let write = |name: &str, text: &str| std::fs::write(root.join(name), text).unwrap();
        let read = |name: &str| std::fs::read_to_string(root.join(name)).unwrap();
        let overrun = |changes: &[(&str, &str)]| {
            let paths: BTreeSet<String> = changes.iter().map(|(p, _)| p.to_string()).collect();
            let saved = Saved::read(root, &BTreeSet::new(), &paths).unwrap();
            for (path, text) in changes {
                write(path, text);
            }
            saved.keep(root, &paths).unwrap()
        };
        for name in ["b", "c", "d"] {
            write(name, "mine");
        }
        assert!(overrun(&[("b", "1"), ("d", "1")]).is_empty());
        write("d", "mine again");
        let unknown = overrun(&[("b", "2"), ("c", "2"), ("d", "2"), ("new", "2")]);
        assert_eq!(unknown, ["new"]);
        let (restored, left) = restore(root).unwrap().unwrap();
        assert_eq!((restored.len(), left.len()), (3, 1));
        assert_eq!(
            [read("b"), read("c"), read("d")],
            ["mine", "mine", "mine again"]
        );
        // The first content of `d` stays.
        let (path, kept) = left[0].split_once(" (earlier content: ").unwrap();
        assert_eq!(
            (path, read(kept.trim_end_matches(')')).as_str()),
            ("d", "mine")
        );
        assert!(restore(root).unwrap().unwrap().0.is_empty());
        assert_eq!(read("d"), "mine again");

        write("d", "1");
        assert_eq!(restore(root).unwrap().unwrap().0, ["d"]);
        assert_eq!(read("d"), "mine");
        assert_eq!(restore(root).unwrap(), None);
    }
}
