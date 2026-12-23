//! The last check (build, test, lint) of each session, for the
//! `read_diagnostics` tool (docs/ask-code-modes.md §5.5).
//!
//! Kept in memory only: build output can contain secrets.

use super::tree_state::TreeState;
use chrono::{DateTime, Utc};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

/// How much of a check's output is kept: the end, where errors are summed up.
const KEPT_OUTPUT: usize = 16 * 1024;

/// One check command that ran, passed or failed.
pub struct CheckResult {
    command: String,
    exit_code: Option<i32>,
    finished: DateTime<Utc>,
    output: String,
    cut: bool,
    /// The working tree at that moment; `None` outside Git.
    tree: Option<TreeState>,
}

impl std::fmt::Debug for CheckResult {
    /// Without the output, which must not reach a log.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CheckResult")
            .field("exit_code", &self.exit_code)
            .field("finished", &self.finished)
            .finish_non_exhaustive()
    }
}

/// The last `max` bytes of `text`, on a character boundary.
fn tail(text: &str, max: usize) -> &str {
    let mut start = text.len().saturating_sub(max);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    &text[start..]
}

impl CheckResult {
    /// Reads the working tree: call it off the async threads.
    pub fn new(command: &str, exit_code: Option<i32>, output: &str, root: &Path) -> Self {
        let kept = tail(output, KEPT_OUTPUT);
        Self {
            command: command.to_string(),
            exit_code,
            finished: Utc::now(),
            output: kept.to_string(),
            cut: kept.len() < output.len(),
            tree: TreeState::read(root),
        }
    }

    /// The result for the model, with at most `max` bytes of output.
    pub fn describe(&self, root: &Path, max: usize) -> String {
        let outcome = match self.exit_code {
            Some(0) => "passed (exit code 0)".to_string(),
            Some(code) => format!("failed (exit code {code})"),
            None => "ended without an exit code".to_string(),
        };
        let seconds = (Utc::now() - self.finished).num_seconds().max(0);
        let age = match seconds {
            0..=59 => format!("{seconds} s ago"),
            60..=3599 => format!("{} min ago", seconds / 60),
            _ => format!("{} h ago", seconds / 3600),
        };
        let changed = self
            .tree
            .as_ref()
            .map(|tree| tree.changed_since(root, &HashSet::new()));
        let freshness = match changed {
            None => "Not in Git: whether files changed since is unknown.".to_string(),
            Some(None) => "Whether files changed since could not be read.".to_string(),
            Some(Some(files)) if files.is_empty() => {
                "The working tree has not changed since.".to_string()
            }
            Some(Some(files)) => format!(
                "The working tree CHANGED since ({}{}): this result may be out of date.",
                files.iter().take(5).cloned().collect::<Vec<_>>().join(", "),
                if files.len() > 5 { ", ..." } else { "" }
            ),
        };
        let output = tail(&self.output, max);
        let note = if self.cut || output.len() < self.output.len() {
            " (only the end is shown)"
        } else {
            ""
        };
        format!(
            "Last check: `{}` {outcome}, {age}.\n{freshness}\nOutput{note}:\n{output}",
            self.command
        )
    }
}

/// The last check of each session of an agent service, shared with its
/// sub-agents.
#[derive(Debug, Default)]
pub struct CheckLog(Mutex<HashMap<Uuid, Arc<CheckResult>>>);

impl CheckLog {
    pub fn record(&self, session: Uuid, result: CheckResult) {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(session, Arc::new(result));
    }

    pub fn last(&self, session: Uuid) -> Option<Arc<CheckResult>> {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&session)
            .cloned()
    }
}

/// What `read_diagnostics` can say in one request.
#[derive(Debug, Clone, Default)]
pub struct Diagnostics {
    pub last: Option<Arc<CheckResult>>,
    /// The project's check command, configured or inferred.
    pub command: Option<String>,
}
