//! How a plan task or a proposal step ended, from what the run did and what
//! happened to its files: never from words in the reply
//! (docs/architect-editor.md §8.2).

use super::middleware::is_file_edit;
use super::proposal::hash_file;
use super::AgentResponse;
use crate::llm::tools::sandbox::resolve_in;
use crate::plan::PlannedFile;
use std::collections::BTreeMap;
use std::path::Path;

/// The content hashes of a step's files before it ran.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileSnapshot(BTreeMap<String, Option<String>>);

impl FileSnapshot {
    /// The files as they are now.
    pub fn take<'a>(files: impl IntoIterator<Item = &'a PlannedFile>, root: &Path) -> Self {
        let hash = |f: &PlannedFile| hash_file(&resolve_in(&f.path, root));
        Self(
            files
                .into_iter()
                .map(|f| (f.path.clone(), hash(f)))
                .collect(),
        )
    }

    /// Known hashes by path, for a step whose files may already be changed.
    pub fn known(hashes: BTreeMap<String, Option<String>>) -> Self {
        Self(hashes)
    }

    /// The hash each file has.
    pub fn hashes(&self) -> &BTreeMap<String, Option<String>> {
        &self.0
    }

    /// The files that changed since, and those that did not.
    pub fn compare(&self, root: &Path) -> (Vec<String>, Vec<String>) {
        let changed = |(path, before): &(&String, &Option<String>)| {
            hash_file(&resolve_in(path, root)) != **before
        };
        let (changed, unchanged): (Vec<_>, Vec<_>) = self.0.iter().partition(changed);
        let names = |files: Vec<(&String, &Option<String>)>| {
            files.into_iter().map(|(path, _)| path.clone()).collect()
        };
        (names(changed), names(unchanged))
    }
}

/// How a step ended.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StepOutcome {
    /// Planned files the step changed.
    pub changed: Vec<String>,
    /// Planned files it left as they were. Listed even when it completed.
    pub unchanged: Vec<String>,
    /// Why it failed; `None` when it completed.
    pub failure: Option<String>,
}

/// Judge a run that ended without an error. `before` holds the step's
/// planned files; a task that lists none fails when it tried to edit files
/// and no edit succeeded.
pub fn judge(response: &AgentResponse, before: &FileSnapshot, root: &Path) -> StepOutcome {
    let (changed, unchanged) = before.compare(root);
    let edits = || response.tool_log.iter().filter(|r| is_file_edit(&r.name));
    let failure = if response.stopped.is_some() {
        Some("stopped at a limit or by the loop guard before it was done".to_string())
    } else if !before.0.is_empty() && changed.is_empty() {
        Some(format!(
            "none of its files changed ({})",
            unchanged.join(", ")
        ))
    } else if before.0.is_empty() && edits().count() > 0 && edits().all(|r| !r.success) {
        Some("every file edit it tried failed or was denied".to_string())
    } else {
        None
    };
    StepOutcome {
        changed,
        unchanged,
        failure,
    }
}
