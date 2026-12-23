//! What Crustly changed: the content of each path before and after
//! (docs/git-checkpoints.md §5.4, §5.5).
//!
//! Ownership comes from here and never from a diff, which cannot say who
//! wrote a line.

pub mod recorder;

use serde::{Deserialize, Serialize};

/// What a path holds. `blob` is the git id of its raw bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Content {
    Absent,
    File {
        blob: String,
        executable: bool,
    },
    Link {
        blob: String,
    },
    /// Something is there that no checkpoint holds: a file named like a
    /// secret, a very large one, a directory.
    NotKept {
        /// Known for a file that was read.
        blob: Option<String>,
        why: String,
    },
}

impl Content {
    /// Whether both are the same, as far as that is known.
    pub fn is(&self, other: &Content) -> bool {
        match (self, other) {
            (Content::NotKept { blob: a, .. }, Content::NotKept { blob: b, .. }) => {
                a.is_some() && a == b
            }
            (Content::NotKept { blob: Some(a), .. }, Content::File { blob: b, .. })
            | (Content::File { blob: a, .. }, Content::NotKept { blob: Some(b), .. }) => a == b,
            _ => self == other,
        }
    }

    pub fn blob(&self) -> Option<&str> {
        match self {
            Content::Absent => None,
            Content::File { blob, .. } | Content::Link { blob } => Some(blob),
            Content::NotKept { blob, .. } => blob.as_deref(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// An edit tool wrote it.
    Tool,
    /// Seen after a command: a user's edit made meanwhile looks the same.
    Shell,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    /// Relative to the working tree, `/`-separated.
    pub path: String,
    pub before: Content,
    pub after: Content,
    pub source: Source,
    /// The user edited between two Crustly writes.
    pub broken: bool,
    /// What the file held after such an edit, when a command then changed it.
    #[serde(skip)]
    pub discarded: Option<Content>,
}

impl Change {
    /// This change followed by a later one to the same path.
    pub fn then(self, next: Change) -> Change {
        let source = match (self.source, next.source) {
            (Source::Tool, Source::Tool) => Source::Tool,
            _ => Source::Shell,
        };
        let edited = !self.after.is(&next.before);
        let discarded = (edited && next.source == Source::Shell).then_some(next.before);
        Change {
            broken: self.broken || next.broken || edited,
            discarded: next.discarded.or(discarded).or(self.discarded),
            path: self.path,
            before: self.before,
            after: next.after,
            source,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(blob: &str) -> Content {
        Content::File {
            blob: blob.to_string(),
            executable: false,
        }
    }

    fn change(before: Content, after: Content, source: Source) -> Change {
        Change {
            path: "a".to_string(),
            before,
            after,
            source,
            broken: false,
            discarded: None,
        }
    }

    #[test]
    fn a_chain_keeps_its_ends() {
        let first = change(Content::Absent, file("1"), Source::Tool);
        let joined = first
            .clone()
            .then(change(file("1"), file("2"), Source::Tool));
        assert_eq!(joined, change(Content::Absent, file("2"), Source::Tool));
        let seen = first
            .clone()
            .then(change(file("1"), file("2"), Source::Shell));
        assert_eq!(seen.source, Source::Shell);
        // The user wrote 9 in between; what follows does not mend it.
        let broken = first.then(change(file("9"), file("2"), Source::Tool));
        assert!(broken.broken);
        assert!(
            broken
                .then(change(file("2"), file("3"), Source::Tool))
                .broken
        );
    }

    #[test]
    fn what_is_not_kept_is_the_same_only_when_that_is_known() {
        let not_kept = |blob: Option<&str>| Content::NotKept {
            blob: blob.map(String::from),
            why: "secret".to_string(),
        };
        assert!(not_kept(Some("1")).is(&file("1")));
        assert!(file("1").is(&not_kept(Some("1"))));
        assert!(!not_kept(Some("1")).is(&file("2")));
        assert!(!not_kept(None).is(&not_kept(None)));
        assert!(!not_kept(None).is(&Content::Absent));
    }
}
