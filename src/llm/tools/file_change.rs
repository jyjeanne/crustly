//! What a tool changed in a file, line by line.

use std::path::{Path, PathBuf};

/// A file a tool wrote, created or deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub path: PathBuf,
    /// Lines added and removed.
    pub added: u32,
    pub removed: u32,
}

impl FileChange {
    /// The change from `old` to `new`; a file that is not there is empty.
    pub fn between(path: &Path, old: &str, new: &str) -> Self {
        let stats = git2::Patch::from_buffers(old.as_bytes(), None, new.as_bytes(), None, None)
            .and_then(|patch| patch.line_stats());
        let (_, added, removed) = stats.unwrap_or_default();
        Self {
            path: path.to_path_buf(),
            added: added as u32,
            removed: removed as u32,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffKind {
    Same,
    Added,
    Removed,
    /// Lines left out here.
    Gap,
}

/// A line of a diff, with its number in the new file, or in the old one when
/// it is removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffKind,
    pub number: u32,
    pub text: String,
}

/// The lines that differ between `old` and `new`, with some around them.
/// `None` when they cannot be compared.
pub fn diff_lines(old: &str, new: &str) -> Option<Vec<DiffLine>> {
    let patch = git2::Patch::from_buffers(old.as_bytes(), None, new.as_bytes(), None, None).ok()?;
    // Told only where it is a change itself.
    let same_ends = old.contains("\r\n") == new.contains("\r\n");
    let mut lines = Vec::new();
    for hunk in 0..patch.num_hunks() {
        let (_, count) = patch.hunk(hunk).ok()?;
        if hunk > 0 {
            lines.push(DiffLine {
                kind: DiffKind::Gap,
                number: 0,
                text: String::new(),
            });
        }
        for line in 0..count {
            let line = patch.line_in_hunk(hunk, line).ok()?;
            let (kind, number) = match line.origin() {
                '+' => (DiffKind::Added, line.new_lineno()),
                '-' => (DiffKind::Removed, line.old_lineno()),
                ' ' => (DiffKind::Same, line.new_lineno()),
                // "No newline at end of file".
                _ => continue,
            };
            let text = String::from_utf8_lossy(line.content());
            let mut text = text.strip_suffix('\n').unwrap_or(&text);
            if same_ends || kind == DiffKind::Same {
                text = text.strip_suffix('\r').unwrap_or(text);
            }
            lines.push(DiffLine {
                kind,
                number: number.unwrap_or(0),
                text: text.to_string(),
            });
        }
    }
    Some(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_counts_its_lines() {
        let count = |old: &str, new: &str| {
            let change = FileChange::between(Path::new("a"), old, new);
            (change.added, change.removed)
        };
        assert_eq!(count("", "a\nb\n"), (2, 0));
        assert_eq!(count("a\nb\n", ""), (0, 2));
        assert_eq!(count("a\nb\nc\n", "a\nX\nY\nc\n"), (2, 1));
        assert_eq!(count("a\n", "a\n"), (0, 0));
    }

    #[test]
    fn a_diff_numbers_its_lines() {
        let old: String = (1..=30).map(|n| format!("line {n}\n")).collect();
        let new = old
            .replace("line 2\n", "line two\n")
            .replace("line 29\n", "");
        let lines = diff_lines(&old, &new).unwrap();
        let of = |kind| {
            let lines = lines.iter().filter(move |line| line.kind == kind);
            lines
                .map(|line| (line.number, line.text.as_str()))
                .collect::<Vec<_>>()
        };
        assert_eq!(of(DiffKind::Added), [(2, "line two")]);
        assert_eq!(of(DiffKind::Removed), [(2, "line 2"), (29, "line 29")]);
        assert_eq!(of(DiffKind::Gap).len(), 1);
        assert!(of(DiffKind::Same).contains(&(1, "line 1")));
        assert!(!of(DiffKind::Same).contains(&(15, "line 15")));
    }
}
