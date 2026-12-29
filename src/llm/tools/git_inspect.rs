//! Git Inspect Tool
//!
//! Reads the repository's state and history through libgit2: fixed
//! operations, and no way to pass a Git command or option through. It starts
//! no process, so none of the programs a repository can name in its Git
//! configuration (`core.fsmonitor`, `diff.external`, `filter.*.clean`,
//! `diff.*.textconv`, `gpg.program`) runs, and it leaves the index alone.
//!
//! Offered in Ask mode and to the `reviewer` sub-agent, where there is no
//! shell; see `docs/ask-code-modes.md`.

use super::error::{Result, ToolError};
use super::r#trait::{Tool, ToolCapability, ToolExecutionContext, ToolResult};
use super::sandbox::{check_path, resolve_in};
use async_trait::async_trait;
use git2::{BranchType, Commit, Delta, Diff, DiffOptions, Oid, Repository, Sort};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const DEFAULT_LOG: usize = 20;
const MAX_LOG: usize = 100;

/// Longest output whatever the window, in characters.
const MAX_OUTPUT_CHARS: usize = 60_000;

/// How many commits `log` with a `path` looks at.
const MAX_WALK: usize = 10_000;

pub struct GitInspectTool;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Operation {
    Status,
    Branches,
    ChangedFiles,
    Diff,
    Log,
    Show,
}

#[derive(Debug, Deserialize)]
struct GitInput {
    operation: Operation,
    #[serde(default)]
    staged: bool,
    #[serde(default)]
    from: Option<String>,
    #[serde(default)]
    to: Option<String>,
    #[serde(default)]
    revision: Option<String>,
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    limit: Option<usize>,
}

#[async_trait]
impl Tool for GitInspectTool {
    fn name(&self) -> &str {
        "git_inspect"
    }

    fn description(&self) -> &str {
        "Read Git's state and history; changes nothing. status; branches; changed_files \
         (paths and line counts); diff (uncommitted changes, or from..to); log; show \
         (one commit with its diff)."
    }

    fn input_schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "operation": {
                    "type": "string",
                    "enum": ["status", "branches", "changed_files", "diff", "log", "show"]
                },
                "from": { "type": "string", "description": "Commit, branch or tag (changed_files, diff)" },
                "to": { "type": "string", "description": "Same; default: the working tree" },
                "staged": { "type": "boolean", "description": "diff: only what is staged" },
                "revision": { "type": "string", "description": "show: the commit; default HEAD" },
                "path": { "type": "string", "description": "Limit diff, log or show to a file or directory" },
                "limit": { "type": "integer", "description": "log: 1-100, default 20" }
            },
            "required": ["operation"]
        })
    }

    fn capabilities(&self) -> Vec<ToolCapability> {
        vec![ToolCapability::ReadFiles]
    }

    fn is_read_only(&self, _input: &Value) -> bool {
        true
    }

    fn requires_approval(&self) -> bool {
        false
    }

    fn validate_input(&self, input: &Value) -> Result<()> {
        serde_json::from_value::<GitInput>(input.clone())
            .map(|_| ())
            .map_err(|e| ToolError::InvalidInput(format!("Invalid input: {e}")))
    }

    async fn execute(&self, input: Value, context: &ToolExecutionContext) -> Result<ToolResult> {
        let input: GitInput = serde_json::from_value(input)?;
        if let Some(path) = &input.path {
            if let Err(reason) = check_path(path, &context.working_directory) {
                return Ok(ToolResult::error(reason));
            }
        }
        let context = context.clone();
        let (outcome, limit) = tokio::task::spawn_blocking(move || {
            let limit = output_limit(context.context_window);
            (inspect(&input, &context, limit), limit)
        })
        .await
        .map_err(|e| ToolError::Execution(format!("git_inspect stopped: {e}")))?;
        Ok(match outcome {
            Ok(text) => ToolResult::success(cut(text, limit)),
            Err(message) => ToolResult::error(message),
        })
    }
}

/// At most a quarter of the model's window, at about four characters a token.
fn output_limit(window: Option<u32>) -> usize {
    window.map_or(MAX_OUTPUT_CHARS, |tokens| {
        (tokens as usize).clamp(2_000, MAX_OUTPUT_CHARS)
    })
}

fn cut(text: String, limit: usize) -> String {
    let total = text.chars().count();
    if total <= limit {
        return text;
    }
    let mut kept: String = text.chars().take(limit).collect();
    if let Some(end) = kept.rfind('\n') {
        kept.truncate(end);
    }
    let shown = kept.chars().count();
    format!(
        "{kept}\n[Cut: {shown} of {total} characters shown. Narrow it with path, limit, or \
         changed_files first.]"
    )
}

type Outcome<T> = std::result::Result<T, String>;

fn git(e: git2::Error) -> String {
    format!("Git: {}", e.message())
}

struct Inspector<'a> {
    repository: &'a Repository,
    /// The repository's working tree, symlinks resolved.
    top: PathBuf,
    /// The directory the model works in, symlinks resolved.
    root: PathBuf,
    context: &'a ToolExecutionContext,
    /// Files left out because `[security] deny_paths` covers them.
    denied: BTreeSet<PathBuf>,
}

fn inspect(input: &GitInput, context: &ToolExecutionContext, limit: usize) -> Outcome<String> {
    let Ok(repository) = Repository::discover(&context.working_directory) else {
        return Ok("This directory is not in a Git repository.".to_string());
    };
    let Some(top) = repository.workdir() else {
        return Ok("This Git repository has no working tree.".to_string());
    };
    let top = resolve_in(".", top);
    let mut inspector = Inspector {
        repository: &repository,
        top,
        root: resolve_in(".", &context.working_directory),
        context,
        denied: BTreeSet::new(),
    };
    let mut text = match input.operation {
        Operation::Status => inspector.status()?,
        Operation::Branches => inspector.branches()?,
        Operation::ChangedFiles => {
            let diff = inspector.diff(input)?;
            inspector.changed_files(&diff)?
        }
        Operation::Diff => {
            let diff = inspector.diff(input)?;
            inspector.patch(&diff, limit)?
        }
        Operation::Log => inspector.log(input)?,
        Operation::Show => inspector.show(input, limit)?,
    };
    // Ahead of the text: the end is what a cut removes.
    let mut notes = String::new();
    if !inspector.denied.is_empty() {
        notes.push_str(&format!(
            "[{} file(s) left out: covered by deny_paths]\n",
            inspector.denied.len()
        ));
    }
    let touches_tree = matches!(
        input.operation,
        Operation::Status | Operation::Diff | Operation::ChangedFiles
    );
    if touches_tree && inspector.uses_lfs() {
        notes.push_str(
            "[This repository uses Git LFS, whose filter is not run here: LFS files can \
             appear as modified]\n",
        );
    }
    if text.trim().is_empty() {
        text = "No changes.".to_string();
    }
    Ok(format!("{notes}{text}"))
}

impl<'a> Inspector<'a> {
    /// `path` (relative to the repository) as the model names it, relative
    /// to its directory. `None` when it may not see it: outside its
    /// directory, or covered by `deny_paths`.
    fn visible(&mut self, path: &Path) -> Option<String> {
        let absolute = self.top.join(path);
        let relative = absolute.strip_prefix(&self.root).ok()?;
        let name = relative.to_string_lossy().replace('\\', "/");
        if self
            .context
            .path_policy
            .denies("git_inspect", &name, &self.context.working_directory)
        {
            self.denied.insert(path.to_path_buf());
            return None;
        }
        Some(name)
    }

    fn uses_lfs(&self) -> bool {
        let names_lfs = |path: PathBuf| {
            std::fs::read_to_string(path).is_ok_and(|text| text.contains("filter=lfs"))
        };
        names_lfs(self.top.join(".gitattributes"))
            || names_lfs(self.repository.path().join("info/attributes"))
    }

    fn commit(&self, revision: &str) -> Outcome<Commit<'a>> {
        self.repository
            .revparse_single(revision)
            .and_then(|object| object.peel_to_commit())
            .map_err(|_| format!("'{revision}' is not a commit, branch or tag of this repository."))
    }

    fn status(&mut self) -> Outcome<String> {
        let mut out = match self.repository.head() {
            Ok(head) if self.repository.head_detached().unwrap_or(false) => {
                let id = head.target().map(short).unwrap_or_default();
                format!("HEAD detached at {id}\n")
            }
            Ok(head) => format!("Branch: {}\n", head.shorthand().unwrap_or("?")),
            Err(_) => "No commit yet\n".to_string(),
        };
        let mut options = git2::StatusOptions::new();
        options
            .include_untracked(true)
            .recurse_untracked_dirs(true)
            .include_ignored(false)
            .renames_head_to_index(true)
            .update_index(false);
        let statuses = self.repository.statuses(Some(&mut options)).map_err(git)?;
        let (mut staged, mut unstaged, mut untracked) = (Vec::new(), Vec::new(), Vec::new());
        for entry in statuses.iter() {
            let mut add = |delta: Option<git2::DiffDelta<'_>>, list: &mut Vec<String>| {
                if let Some(line) = delta.and_then(|delta| self.describe(&delta)) {
                    list.push(line);
                }
            };
            add(entry.head_to_index(), &mut staged);
            if entry.status().is_wt_new() {
                add(entry.index_to_workdir(), &mut untracked);
            } else {
                add(entry.index_to_workdir(), &mut unstaged);
            }
        }
        let sections = [
            ("Staged", staged),
            ("Not staged", unstaged),
            ("Untracked", untracked),
        ];
        let before = out.len();
        for (title, lines) in sections {
            if !lines.is_empty() {
                out.push_str(&format!("{title}:\n  {}\n", lines.join("\n  ")));
            }
        }
        if out.len() == before {
            out.push_str("Nothing changed\n");
        }
        Ok(out)
    }

    /// One changed file: its status letter and name(s). `None` when the
    /// model may not see it, under either name.
    fn describe(&mut self, delta: &git2::DiffDelta<'_>) -> Option<String> {
        let letter = match delta.status() {
            Delta::Added | Delta::Untracked => 'A',
            Delta::Deleted => 'D',
            Delta::Renamed => 'R',
            Delta::Copied => 'C',
            Delta::Typechange => 'T',
            Delta::Conflicted => 'U',
            _ => 'M',
        };
        let old = delta.old_file().path().map(Path::to_path_buf);
        let new = delta.new_file().path().map(Path::to_path_buf);
        let new_name = new.as_deref().or(old.as_deref())?.to_path_buf();
        let name = self.visible(&new_name)?;
        match old {
            Some(old) if old != new_name => {
                let old = self.visible(&old)?;
                Some(format!("{letter} {old} -> {name}"))
            }
            _ => Some(format!("{letter} {name}")),
        }
    }

    fn branches(&mut self) -> Outcome<String> {
        let mut out = String::new();
        let branches = self
            .repository
            .branches(Some(BranchType::Local))
            .map_err(git)?;
        for branch in branches.flatten() {
            let (branch, _) = branch;
            let name = String::from_utf8_lossy(branch.name_bytes().map_err(git)?).into_owned();
            let mark = if branch.is_head() { "*" } else { " " };
            let tip = branch.get().target();
            out.push_str(&format!(
                "{mark} {name} {}",
                tip.map(short).unwrap_or_default()
            ));
            if let Ok(upstream) = branch.upstream() {
                let upstream_name = upstream
                    .name_bytes()
                    .map(|n| String::from_utf8_lossy(n).into_owned())
                    .unwrap_or_default();
                out.push_str(&format!(" -> {upstream_name}"));
                if let (Some(local), Some(remote)) = (tip, upstream.get().target()) {
                    if let Ok((ahead, behind)) = self.repository.graph_ahead_behind(local, remote) {
                        out.push_str(&format!(" (ahead {ahead}, behind {behind})"));
                    }
                }
            }
            out.push('\n');
        }
        if out.is_empty() {
            out.push_str("No local branch yet.");
        }
        Ok(out)
    }

    /// Limits a diff to `path` and to what the model may see at all.
    fn diff_options(&self, path: Option<&str>) -> Outcome<DiffOptions> {
        let mut options = DiffOptions::new();
        options
            .include_untracked(false)
            .update_index(false)
            .disable_pathspec_match(true);
        let wanted = match path {
            Some(path) => resolve_in(path, &self.root),
            None => self.root.clone(),
        };
        if let Ok(relative) = wanted.strip_prefix(&self.top) {
            if !relative.as_os_str().is_empty() {
                options
                    .pathspec(relative.to_string_lossy().replace('\\', "/"))
                    .map_err(git)?;
            }
        }
        Ok(options)
    }

    fn diff(&self, input: &GitInput) -> Outcome<Diff<'a>> {
        if input.revision.is_some() {
            return Err("'revision' is for show; compare commits with 'from' and 'to'".to_string());
        }
        let repository = self.repository;
        let mut options = self.diff_options(input.path.as_deref())?;
        let options = Some(&mut options);
        let tree = |revision: &str| self.commit(revision)?.tree().map_err(git);
        let head = || repository.head().ok().and_then(|h| h.peel_to_tree().ok());
        let mut diff = match (&input.from, &input.to) {
            (None, None) if input.staged => {
                repository.diff_tree_to_index(head().as_ref(), None, options)
            }
            (Some(from), None) if input.staged => {
                repository.diff_tree_to_index(Some(&tree(from)?), None, options)
            }
            (None, None) => repository.diff_tree_to_workdir_with_index(head().as_ref(), options),
            (Some(from), None) => {
                repository.diff_tree_to_workdir_with_index(Some(&tree(from)?), options)
            }
            (from, Some(to)) => {
                let from = tree(from.as_deref().unwrap_or("HEAD"))?;
                repository.diff_tree_to_tree(Some(&from), Some(&tree(to)?), options)
            }
        }
        .map_err(git)?;
        diff.find_similar(None).map_err(git)?;
        Ok(diff)
    }

    fn changed_files(&mut self, diff: &Diff<'_>) -> Outcome<String> {
        let mut out = String::new();
        for index in 0..diff.deltas().len() {
            let Some(delta) = diff.get_delta(index) else {
                continue;
            };
            let Some(line) = self.describe(&delta) else {
                continue;
            };
            let counts = git2::Patch::from_diff(diff, index)
                .map_err(git)?
                .and_then(|patch| patch.line_stats().ok());
            out.push_str(&match counts {
                Some((_, added, removed)) => format!("{line} +{added} -{removed}\n"),
                None => format!("{line} (binary)\n"),
            });
        }
        Ok(out)
    }

    /// The unified diff of the files the model may see, and no more of it
    /// than can be shown.
    fn patch(&mut self, diff: &Diff<'_>, limit: usize) -> Outcome<String> {
        let mut out = String::new();
        for index in 0..diff.deltas().len() {
            let Some(delta) = diff.get_delta(index) else {
                continue;
            };
            let Some(line) = self.describe(&delta) else {
                continue;
            };
            if out.len() > 4 * limit {
                // Far past the cut: the names still tell what else changed.
                out.push_str(&line);
                out.push('\n');
                continue;
            }
            match git2::Patch::from_diff(diff, index).map_err(git)? {
                Some(mut patch) => {
                    let text = patch.to_buf().map_err(git)?;
                    out.push_str(&String::from_utf8_lossy(&text));
                }
                None => out.push_str(&format!("{line} (binary)\n")),
            }
        }
        Ok(out)
    }

    fn log(&mut self, input: &GitInput) -> Outcome<String> {
        let limit = input.limit.unwrap_or(DEFAULT_LOG).clamp(1, MAX_LOG);
        let mut walk = self.repository.revwalk().map_err(git)?;
        walk.set_sorting(Sort::TIME).map_err(git)?;
        if walk.push_head().is_err() {
            return Ok("No commit yet.".to_string());
        }
        let mut out = String::new();
        let mut found = 0;
        for id in walk.flatten().take(MAX_WALK) {
            let commit = self.repository.find_commit(id).map_err(git)?;
            if let Some(path) = input.path.as_deref() {
                let diff = self.commit_diff(&commit, Some(path))?;
                if diff.deltas().len() == 0 {
                    continue;
                }
            }
            out.push_str(&headline(&commit));
            out.push('\n');
            found += 1;
            if found == limit {
                break;
            }
        }
        if out.is_empty() {
            out.push_str("No commit found.");
        }
        Ok(out)
    }

    /// What `commit` changed, compared with its first parent.
    fn commit_diff(&self, commit: &Commit<'_>, path: Option<&str>) -> Outcome<Diff<'a>> {
        let parent = commit.parent(0).ok().and_then(|p| p.tree().ok());
        let mut options = self.diff_options(path)?;
        self.repository
            .diff_tree_to_tree(
                parent.as_ref(),
                Some(&commit.tree().map_err(git)?),
                Some(&mut options),
            )
            .map_err(git)
    }

    fn show(&mut self, input: &GitInput, limit: usize) -> Outcome<String> {
        let commit = self.commit(input.revision.as_deref().unwrap_or("HEAD"))?;
        let mut diff = self.commit_diff(&commit, input.path.as_deref())?;
        diff.find_similar(None).map_err(git)?;
        let message = String::from_utf8_lossy(commit.message_bytes()).into_owned();
        let patch = self.patch(&diff, limit)?;
        Ok(format!(
            "{}\n\n{}\n\n{patch}",
            headline(&commit),
            message.trim_end()
        ))
    }
}

fn short(id: Oid) -> String {
    id.to_string().chars().take(10).collect()
}

/// Hash, date, author, subject.
fn headline(commit: &Commit<'_>) -> String {
    let date = chrono::DateTime::from_timestamp(commit.time().seconds(), 0)
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_default();
    let author = commit.author();
    let message = String::from_utf8_lossy(commit.message_bytes()).into_owned();
    format!(
        "{} {date} {} | {}",
        short(commit.id()),
        String::from_utf8_lossy(author.name_bytes()),
        message.lines().next().unwrap_or("")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::tools::sandbox::DenyPathPrefixRule;
    use crate::llm::tools::ToolRegistry;
    use std::sync::Arc;
    use uuid::Uuid;

    fn commit_all(repository: &Repository, message: &str) -> Oid {
        let mut index = repository.index().unwrap();
        index
            .add_all(["*"], git2::IndexAddOption::DEFAULT, None)
            .unwrap();
        index.write().unwrap();
        let tree = repository.find_tree(index.write_tree().unwrap()).unwrap();
        let author = git2::Signature::now("Ada", "ada@example.invalid").unwrap();
        let parent = repository.head().ok().and_then(|h| h.peel_to_commit().ok());
        let parents: Vec<&Commit> = parent.iter().collect();
        repository
            .commit(Some("HEAD"), &author, &author, message, &tree, &parents)
            .unwrap()
    }

    fn project() -> (tempfile::TempDir, Repository) {
        let dir = tempfile::tempdir().unwrap();
        let repository = Repository::init(dir.path()).unwrap();
        std::fs::write(dir.path().join("a.txt"), "one\n").unwrap();
        std::fs::write(dir.path().join("secret.txt"), "hidden one\n").unwrap();
        commit_all(&repository, "first");
        (dir, repository)
    }

    async fn run(dir: &Path, input: Value) -> ToolResult {
        let context = ToolExecutionContext::new(Uuid::new_v4())
            .with_working_directory(dir.to_path_buf())
            .with_read_only_mode(true);
        GitInspectTool.execute(input, &context).await.unwrap()
    }

    #[tokio::test]
    async fn every_operation_answers() {
        let (dir, repository) = project();
        std::fs::write(dir.path().join("a.txt"), "one\ntwo\n").unwrap();
        std::fs::write(dir.path().join("new.txt"), "x\n").unwrap();

        let status = run(dir.path(), serde_json::json!({"operation": "status"})).await;
        assert!(status.output.contains("M a.txt"), "{}", status.output);
        assert!(status.output.contains("A new.txt"), "{}", status.output);
        let diff = run(dir.path(), serde_json::json!({"operation": "diff"})).await;
        assert!(diff.output.contains("+two"), "{}", diff.output);
        let staged = serde_json::json!({"operation": "diff", "staged": true});
        assert_eq!(run(dir.path(), staged).await.output, "No changes.");

        let second = commit_all(&repository, "second\n\nwith a body");
        let files =
            serde_json::json!({"operation": "changed_files", "from": "HEAD~1", "to": "HEAD"});
        let files = run(dir.path(), files).await;
        assert!(files.output.contains("M a.txt +1 -0"), "{}", files.output);
        let log = run(
            dir.path(),
            serde_json::json!({"operation": "log", "path": "new.txt"}),
        )
        .await;
        assert!(log.output.contains("Ada | second"), "{}", log.output);
        assert!(!log.output.contains("first"), "{}", log.output);
        let show = serde_json::json!({"operation": "show", "revision": second.to_string()});
        let show = run(dir.path(), show).await;
        assert!(show.output.contains("with a body"), "{}", show.output);
        assert!(show.output.contains("+two"), "{}", show.output);
        let branches = run(dir.path(), serde_json::json!({"operation": "branches"})).await;
        assert!(branches.output.starts_with("* "), "{}", branches.output);
    }

    #[tokio::test]
    async fn only_commits_are_accepted_as_revisions() {
        let (dir, _repository) = project();
        for bad in ["--output=x", "HEAD:a.txt", "nope", ""] {
            for input in [
                serde_json::json!({"operation": "show", "revision": bad}),
                serde_json::json!({"operation": "diff", "from": bad}),
                serde_json::json!({"operation": "changed_files", "to": bad}),
            ] {
                let result = run(dir.path(), input.clone()).await;
                assert!(!result.success, "{input}: {}", result.output);
            }
        }
        assert!(!dir.path().join("x").exists());
    }

    #[tokio::test]
    async fn outside_git_it_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let result = run(dir.path(), serde_json::json!({"operation": "status"})).await;
        assert!(result.success);
        assert!(result.output.contains("not in a Git repository"));
    }

    /// AT-09: a denied file stays out of every operation, and a renamed one
    /// too.
    #[tokio::test]
    async fn denied_files_are_left_out_and_counted() {
        let (dir, repository) = project();
        std::fs::rename(dir.path().join("secret.txt"), dir.path().join("open.txt")).unwrap();
        std::fs::write(dir.path().join("a.txt"), "changed\n").unwrap();
        let mut index = repository.index().unwrap();
        index.remove_path(Path::new("secret.txt")).unwrap();
        index.write().unwrap();
        commit_all(&repository, "rename");
        let mut registry = ToolRegistry::new();
        registry.register(Arc::new(GitInspectTool));
        registry.set_policy(Arc::new(DenyPathPrefixRule::new("secret.txt")));
        let context = ToolExecutionContext::new(Uuid::new_v4())
            .with_working_directory(dir.path().to_path_buf())
            .with_read_only_mode(true);
        for input in [
            serde_json::json!({"operation": "show"}),
            serde_json::json!({"operation": "diff", "from": "HEAD~1", "to": "HEAD"}),
        ] {
            let result = registry
                .execute("git_inspect", input, &context)
                .await
                .unwrap();
            assert!(result.output.contains("+changed"), "{}", result.output);
            assert!(!result.output.contains("hidden"), "{}", result.output);
            assert!(result.output.contains("left out"), "{}", result.output);
        }
        let named = serde_json::json!({"operation": "diff", "path": "secret.txt"});
        assert!(matches!(
            registry.execute("git_inspect", named, &context).await,
            Err(ToolError::PermissionDenied(_))
        ));
    }

    /// The model's directory is the boundary, also inside a larger
    /// repository.
    #[tokio::test]
    async fn files_above_the_working_directory_are_not_shown() {
        let (dir, repository) = project();
        let sub = dir.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        std::fs::write(sub.join("b.txt"), "b\n").unwrap();
        commit_all(&repository, "sub");
        std::fs::write(dir.path().join("a.txt"), "outside\n").unwrap();
        std::fs::write(sub.join("b.txt"), "inside\n").unwrap();
        for operation in ["status", "diff", "changed_files"] {
            let result = run(&sub, serde_json::json!({ "operation": operation })).await;
            assert!(result.output.contains("b.txt"), "{}", result.output);
            assert!(!result.output.contains("a.txt"), "{}", result.output);
        }
    }

    #[tokio::test]
    async fn output_is_cut_to_the_window() {
        let (dir, _repository) = project();
        std::fs::write(dir.path().join("a.txt"), "line of text\n".repeat(5_000)).unwrap();
        let context = ToolExecutionContext::new(Uuid::new_v4())
            .with_working_directory(dir.path().to_path_buf())
            .with_context_window(8_192);
        let result = GitInspectTool
            .execute(serde_json::json!({"operation": "diff"}), &context)
            .await
            .unwrap();
        assert!(result.output.len() < 9_000);
        assert!(result.output.contains("[Cut:"));
    }
}
