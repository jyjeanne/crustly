//! What the runs of a session did besides answering, for the drawer
//! (docs/tui-redesign.md §5.3). Kept while the application runs.

use crate::llm::tools::{FileChange, SubAgentReport};
use std::path::Path;

#[derive(Debug, Default)]
pub struct SessionLog {
    /// Tokens before and after each compaction, oldest first.
    pub compactions: Vec<(u32, u32)>,
    /// In start order.
    pub agents: Vec<SubAgentReport>,
    /// What Crustly's file tools changed, the last one changed at the end.
    /// Not `git status`: what a shell command changed is not in it.
    pub files: Vec<FileChange>,
}

impl SessionLog {
    pub fn agent_changed(&mut self, report: SubAgentReport) {
        match self.agents.iter_mut().find(|known| known.id == report.id) {
            Some(known) => *known = report,
            None => self.agents.push(report),
        }
    }

    pub fn file_changed(&mut self, mut change: FileChange) {
        if let Some(at) = self.files.iter().position(|file| file.path == change.path) {
            let before = self.files.remove(at);
            change.added += before.added;
            change.removed += before.removed;
        }
        self.files.push(change);
    }
}

/// The branch checked out in the repository around `directory`, or the start
/// of the commit when there is none.
pub fn git_branch(directory: &Path) -> Option<String> {
    let repository = git2::Repository::discover(directory).ok()?;
    let head = repository.find_reference("HEAD").ok()?;
    // Not `Repository::head`, which has nothing to say before the first
    // commit.
    match head.symbolic_target() {
        Ok(Some(target)) => {
            let branch = target.strip_prefix("refs/heads/").unwrap_or(target);
            Some(branch.to_string())
        }
        _ => head.target().map(|id| id.to_string()[..7].to_string()),
    }
}
