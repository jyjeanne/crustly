//! What a formatter overwrote outside the request (VER-29): kept until the
//! user asks for it back. Never put back by itself, and never with git.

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
    /// Read `paths`. `None` when they are too large together.
    pub fn read<'a>(root: &Path, paths: impl IntoIterator<Item = &'a String>) -> Option<Self> {
        let mut files = BTreeMap::new();
        let mut room = MAX_BYTES;
        for path in paths {
            let bytes = std::fs::read(root.join(path)).ok()?;
            room = room.checked_sub(bytes.len())?;
            files.insert(path.clone(), bytes);
        }
        Some(Self(files))
    }

    /// Store the content of `paths` as it was, for [`restore`].
    pub fn keep(&self, root: &Path, paths: &BTreeSet<String>) -> io::Result<()> {
        let dir = write::ensure_private_dir(root, "cache")?.join(DIR);
        if dir.exists() {
            std::fs::remove_dir_all(&dir)?;
        }
        std::fs::create_dir(&dir)?;
        let mut entries = Vec::new();
        for (index, path) in paths.iter().enumerate() {
            let Some(bytes) = self.0.get(path) else {
                continue;
            };
            std::fs::write(dir.join(index.to_string()), bytes)?;
            entries.push(Entry {
                path: path.clone(),
                index,
                after: std::fs::read(root.join(path)).ok().map(|b| sha256_hex(&b)),
            });
        }
        std::fs::write(dir.join(MANIFEST), serde_json::to_vec(&entries)?)
    }
}

#[derive(Serialize, Deserialize)]
struct Entry {
    path: String,
    index: usize,
    /// Hash of what the formatter wrote; `None` when it removed the file.
    after: Option<String>,
}

/// Put the kept files back. The first list has those restored, the second
/// those left alone because they changed since. `None`: nothing is kept.
pub fn restore(root: &Path) -> io::Result<Option<(Vec<String>, Vec<String>)>> {
    let dir: PathBuf = root.join(".crustly/cache").join(DIR);
    let manifest = match std::fs::read(dir.join(MANIFEST)) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let entries: Vec<Entry> = serde_json::from_slice(&manifest)?;
    let (mut restored, mut left) = (Vec::new(), Vec::new());
    for entry in entries {
        // `read_target` refuses a path that leaves the project.
        let now = write::read_target(root, &entry.path).map_err(io::Error::other)?;
        if now.map(|b| sha256_hex(&b)) != entry.after {
            left.push(entry.path);
            continue;
        }
        let bytes = std::fs::read(dir.join(entry.index.to_string()))?;
        std::fs::write(root.join(&entry.path), bytes)?;
        restored.push(entry.path);
    }
    std::fs::remove_dir_all(&dir)?;
    Ok(Some((restored, left)))
}
