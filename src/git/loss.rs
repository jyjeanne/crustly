//! What a destructive operation would lose, for the prompt that asks about it
//! (docs/git-checkpoints.md, GIT-66). Read through libgit2, which runs no
//! program a repository names.

use super::policy::{GitClass, GitOperation};
use crate::project::sha256_hex;
use git2::{BranchType, Oid, Repository, Status, StatusOptions};
use std::collections::BTreeSet;
use std::path::Path;

/// Commits counted before giving up on an exact number.
const MAX_COUNTED: usize = 10_000;
/// Names shown per kind.
const SHOWN: usize = 8;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Loss {
    /// Files whose uncommitted changes go.
    pub modified: BTreeSet<String>,
    /// Untracked files to delete.
    pub untracked: BTreeSet<String>,
    /// Ignored files to delete: no checkpoint holds them.
    pub ignored: BTreeSet<String>,
    /// Files whose staged state goes; their content stays.
    pub unstaged: BTreeSet<String>,
    /// Commits that no branch or tag would contain.
    pub commits: usize,
    /// What else there is to say.
    pub notes: Vec<String>,
    /// For part of it, the loss is not known.
    pub unknown: bool,
    /// Commits to keep reachable, so that all this can be recovered.
    pub tips: BTreeSet<String>,
    /// Where `HEAD` was.
    head: String,
}

impl Loss {
    /// What the operation would lose, computed now.
    pub fn assess(operations: &[GitOperation], root: &Path) -> Self {
        let mut loss = Self::default();
        if let Ok(repository) = Repository::discover(root) {
            loss.head = head_text(&repository);
            loss.tips
                .extend(head_commit(&repository).map(|c| c.to_string()));
        }
        for operation in operations
            .iter()
            .filter(|op| op.class >= GitClass::Destructive)
        {
            let repository = operation
                .dir
                .as_deref()
                .and_then(|dir| Repository::discover(dir).ok());
            let known = repository
                .and_then(|mut repository| loss.add(operation, &mut repository).ok())
                .unwrap_or(false);
            // `"$B"` names nothing that could be looked up.
            if !known || operation.dynamic {
                loss.unknown = true;
            }
        }
        if loss.unknown {
            // Whatever it touches can then be found again.
            if let Ok(mut repository) = Repository::discover(root) {
                let _ = loss.keep_everything(&mut repository);
            }
        }
        loss
    }

    /// Identifies the operations together with where they run and what they
    /// would lose: an approval covers exactly this (GIT-65).
    pub fn fingerprint(&self, operations: &[GitOperation], call: &str) -> String {
        sha256_hex(format!("{call}\n{operations:?}\n{self:?}").as_bytes())
    }

    fn keep_everything(&mut self, repository: &mut Repository) -> Result<(), git2::Error> {
        for reference in repository.references()?.flatten() {
            let name = reference.name().unwrap_or_default();
            if name.starts_with("refs/heads/") || name.starts_with("refs/tags/") {
                self.tips.extend(reference.target().map(|t| t.to_string()));
            }
        }
        for (_, _, id) in stashes(repository)? {
            self.tips.insert(id.to_string());
        }
        Ok(())
    }

    /// Whether the loss of `operation` could be computed.
    fn add(
        &mut self,
        operation: &GitOperation,
        repository: &mut Repository,
    ) -> Result<bool, git2::Error> {
        let args: Vec<&str> = operation.args.iter().map(String::as_str).collect();
        let (name, args) = args.split_first().unwrap_or((&"", &[]));
        let short = |letter: char| {
            args.iter()
                .any(|a| a.starts_with('-') && !a.starts_with("--") && a.contains(letter))
        };
        let long = |flag: &str| args.contains(&flag);
        let operands: Vec<&str> = args
            .iter()
            .filter(|a| !a.starts_with('-'))
            .copied()
            .collect();
        let dir = operation.dir.as_deref().unwrap_or(Path::new("."));
        // One that cannot be translated may mean any file.
        let mut vague = false;
        let mut paths = |operands: &[&str]| -> Vec<String> {
            let found = operands
                .iter()
                .map(|path| in_repository(repository, dir, path));
            found.collect::<Option<_>>().unwrap_or_else(|| {
                vague = true;
                vec![".".to_string()]
            })
        };
        match *name {
            "reset" => {
                let target = operands
                    .first()
                    .and_then(|spec| repository.revparse_single(spec).ok())
                    .and_then(|o| o.peel_to_commit().ok())
                    .map(|c| c.id());
                if long("--hard") || long("--merge") || long("--keep") {
                    self.changes(repository, &[])?;
                    if target.is_none() && !operands.is_empty() {
                        return Ok(false);
                    }
                } else {
                    let named = if target.is_some() {
                        &operands[1..]
                    } else {
                        &operands[..]
                    };
                    self.staged(repository, &paths(named))?;
                }
                if let (Some(target), Some(head)) = (target, head_commit(repository)) {
                    if operands.len() == 1 {
                        self.moves(repository, "HEAD", head, Some(target))?;
                    }
                }
            }
            "clean" => {
                let clean = Clean::parse(args);
                let has = |letter| clean.letters.contains(letter);
                let paths = paths(&clean.paths);
                self.untracked_files(repository, &paths, has('d'), has('x'), has('X'))?;
                if clean.excludes {
                    self.notes
                        .push("of these files, those that match -e are kept".to_string());
                }
            }
            "restore" | "checkout" | "rm" => {
                let creates = *name == "checkout" && short('B');
                if *name == "restore" && (long("--staged") || short('S')) {
                    self.staged(repository, &paths(&operands))?;
                    if !(long("--worktree") || short('W')) {
                        return Ok(true);
                    }
                }
                if creates {
                    self.branch(repository, operands.first().copied(), None)?;
                }
                let dashes = args.iter().position(|a| *a == "--");
                let named: Vec<&str> = match dashes {
                    Some(at) => args[at + 1..].to_vec(),
                    None => operands.clone(),
                };
                let whole = creates || short('f') || long("--force") && *name == "checkout";
                let paths = if whole { Vec::new() } else { paths(&named) };
                if !whole && paths.is_empty() {
                    return Ok(false);
                }
                self.changes(repository, &paths)?;
            }
            "switch" => {
                self.changes(repository, &[])?;
                if short('C') || long("--force-create") {
                    self.branch(repository, operands.first().copied(), None)?;
                }
            }
            "branch" => {
                // `-M old new` replaces `new`; `old` lives on under that name.
                let renames =
                    ['m', 'M', 'c', 'C'].into_iter().any(short) || long("--move") || long("--copy");
                let branches = match operands.last() {
                    Some(replaced) if renames => std::slice::from_ref(replaced),
                    _ => &operands[..],
                };
                for branch in branches {
                    let deletes = short('D') || short('d') || long("--delete");
                    let found = self.branch(repository, Some(branch), None)?;
                    if !deletes {
                        break;
                    }
                    if !found {
                        return Ok(false);
                    }
                }
            }
            "tag" => {
                for tag in &operands {
                    let name = format!("refs/tags/{tag}");
                    if let Ok(reference) = repository.find_reference(&name) {
                        self.tips.extend(reference.target().map(|t| t.to_string()));
                        if let Ok(commit) = reference.peel_to_commit() {
                            self.moves(repository, &name, commit.id(), None)?;
                        }
                        self.notes.push(format!("the tag {tag}"));
                    } else if short('d') || long("--delete") {
                        return Ok(false);
                    }
                }
            }
            "stash" => {
                let all = stashes(repository)?;
                let verb = operands.first().copied().unwrap_or_default();
                let number = operands.get(1).map_or(Some(0), |which| {
                    which
                        .trim_start_matches("stash@{")
                        .trim_end_matches('}')
                        .parse()
                        .ok()
                });
                let lost: Vec<_> = match verb {
                    "clear" => all,
                    _ => all
                        .into_iter()
                        .filter(|(index, ..)| Some(*index) == number)
                        .collect(),
                };
                if lost.is_empty() && verb != "clear" {
                    return Ok(false);
                }
                for (index, message, id) in lost {
                    self.tips.insert(id.to_string());
                    self.notes.push(format!("stash@{{{index}}}: {message}"));
                }
            }
            "commit" if long("--amend") => {
                self.commits += 1;
                self.notes
                    .push("the last commit is replaced by another one".to_string());
            }
            "rebase" => {
                let Some(head) = head_commit(repository) else {
                    return Ok(false);
                };
                self.moves(repository, "HEAD", head, None)?;
                self.notes
                    .push("commits of the branch are replaced by others".to_string());
            }
            "merge" | "cherry-pick" | "revert" | "am"
                if long("--abort") || long("--quit") || long("--skip") =>
            {
                self.changes(repository, &[])?;
            }
            "push" => {
                self.notes.push(
                    "it changes the remote repository, which cannot be undone from here"
                        .to_string(),
                );
            }
            _ => return Ok(false),
        }
        if vague {
            self.notes
                .push("a path could not be read, so this is all it may concern".to_string());
        }
        Ok(true)
    }

    /// Uncommitted changes of tracked files, all of them or under `paths`.
    fn changes(&mut self, repository: &Repository, paths: &[String]) -> Result<(), git2::Error> {
        let changed = Status::all() - Status::WT_NEW - Status::IGNORED - Status::CURRENT;
        let found = statuses(repository, paths, false)?;
        self.modified.extend(
            found
                .into_iter()
                .filter(|(_, status)| status.intersects(changed))
                .map(|(path, _)| path),
        );
        Ok(())
    }

    fn staged(&mut self, repository: &Repository, paths: &[String]) -> Result<(), git2::Error> {
        let staged = Status::INDEX_NEW
            | Status::INDEX_MODIFIED
            | Status::INDEX_DELETED
            | Status::INDEX_RENAMED
            | Status::INDEX_TYPECHANGE;
        let found = statuses(repository, paths, false)?;
        self.unstaged.extend(
            found
                .into_iter()
                .filter(|(_, status)| status.intersects(staged))
                .map(|(path, _)| path),
        );
        Ok(())
    }

    fn untracked_files(
        &mut self,
        repository: &Repository,
        paths: &[String],
        directories: bool,
        all: bool,
        only_ignored: bool,
    ) -> Result<(), git2::Error> {
        for (path, status) in statuses(repository, paths, true)? {
            // Without `-d`, untracked directories stay, unless a path is given.
            if path.ends_with('/') && !directories && paths.is_empty() {
                continue;
            }
            if status.contains(Status::IGNORED) {
                if all || only_ignored {
                    self.ignored.insert(path);
                }
            } else if status.contains(Status::WT_NEW) && !only_ignored {
                self.untracked.insert(path);
            }
        }
        Ok(())
    }

    /// The branch goes from where it is. False when there is none.
    fn branch(
        &mut self,
        repository: &Repository,
        name: Option<&str>,
        to: Option<Oid>,
    ) -> Result<bool, git2::Error> {
        let Some(branch) = name.and_then(|n| repository.find_branch(n, BranchType::Local).ok())
        else {
            return Ok(false);
        };
        if let Some(tip) = branch.get().target() {
            let name = branch.get().name()?.to_string();
            self.moves(repository, &name, tip, to)?;
        }
        Ok(true)
    }

    /// `reference` leaves `tip`: count the commits only it contains.
    fn moves(
        &mut self,
        repository: &Repository,
        reference: &str,
        tip: Oid,
        to: Option<Oid>,
    ) -> Result<(), git2::Error> {
        self.tips.insert(tip.to_string());
        let mut leaving = vec![reference.to_string()];
        let head = repository.head().ok();
        let head = head.as_ref().and_then(|h| h.name().ok().map(String::from));
        // HEAD and the branch it is on move together.
        match head {
            Some(head) if reference == "HEAD" => leaving.push(head),
            Some(head) if head == reference => leaving.push("HEAD".to_string()),
            _ => {}
        }
        let mut walk = repository.revwalk()?;
        walk.push(tip)?;
        if let Some(to) = to {
            walk.hide(to)?;
        }
        if !leaving.iter().any(|name| name == "HEAD") {
            if let Some(head) = head_commit(repository) {
                walk.hide(head)?;
            }
        }
        for other in repository.references()?.flatten() {
            let name = other.name().unwrap_or_default();
            if leaving.iter().any(|l| l == name)
                || name.starts_with("refs/crustly/")
                || name == "refs/stash"
            {
                continue;
            }
            if let Ok(commit) = other.peel_to_commit() {
                walk.hide(commit.id())?;
            }
        }
        self.commits += walk.take(MAX_COUNTED).count();
        Ok(())
    }

    /// For the prompt, one thing per line.
    pub fn describe(&self) -> String {
        let mut lines = Vec::new();
        let mut list = |what: &str, names: &BTreeSet<String>| {
            if names.is_empty() {
                return;
            }
            let mut text: Vec<&str> = names.iter().take(SHOWN).map(String::as_str).collect();
            let more = format!("and {} more", names.len().saturating_sub(SHOWN));
            if names.len() > SHOWN {
                text.push(&more);
            }
            lines.push(format!("{} {what}: {}", names.len(), text.join(", ")));
        };
        list("file(s) lose their uncommitted changes", &self.modified);
        list("untracked file(s) are deleted", &self.untracked);
        list(
            "ignored file(s) are deleted, and no checkpoint can bring them back",
            &self.ignored,
        );
        list("file(s) are no longer staged", &self.unstaged);
        if self.commits > 0 {
            let more = if self.commits >= MAX_COUNTED { "+" } else { "" };
            lines.push(format!(
                "{}{more} commit(s) that no branch or tag would contain",
                self.commits
            ));
        }
        lines.extend(self.notes.iter().take(SHOWN).cloned());
        if self.notes.len() > SHOWN {
            lines.push(format!("and {} more", self.notes.len() - SHOWN));
        }
        if self.unknown {
            lines.push("what is lost could not be computed".to_string());
        } else if lines.is_empty() {
            lines.push("no loss was found".to_string());
        }
        lines.join("\n")
    }
}

/// The arguments of `git clean`.
#[derive(Default)]
struct Clean<'a> {
    letters: String,
    paths: Vec<&'a str>,
    /// Files that match a pattern stay.
    excludes: bool,
}

impl<'a> Clean<'a> {
    fn parse(args: &[&'a str]) -> Self {
        let mut clean = Self::default();
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            if *arg == "--" {
                clean.paths.extend(args.by_ref());
            } else if let Some(long) = arg.strip_prefix("--") {
                clean.excludes |= long.starts_with("exclude");
                if long == "exclude" {
                    args.next();
                }
            } else if let Some(short) = arg.strip_prefix('-') {
                // What follows `e` is its pattern.
                let (letters, pattern) = match short.split_once('e') {
                    Some((letters, pattern)) => (letters, Some(pattern)),
                    None => (short, None),
                };
                clean.letters.push_str(letters);
                clean.excludes |= pattern.is_some();
                if pattern == Some("") {
                    args.next();
                }
            } else {
                clean.paths.push(arg);
            }
        }
        clean
    }
}

/// `path`, given from `dir`, relative to the working tree. A pattern of
/// git's own (`:(glob)...`) is refused by returning nothing.
fn in_repository(repository: &Repository, dir: &Path, path: &str) -> Option<String> {
    if path.starts_with(':') {
        return None;
    }
    let top = repository.workdir()?.canonicalize().ok()?;
    let path = crate::llm::tools::sandbox::resolve_in(path, dir);
    let inside = path
        .strip_prefix(crate::llm::tools::sandbox::resolve_in(
            &top.to_string_lossy(),
            &top,
        ))
        .ok()?;
    let text = inside.to_str()?.replace('\\', "/");
    Some(if text.is_empty() { ".".into() } else { text })
}

fn statuses(
    repository: &Repository,
    paths: &[String],
    untracked: bool,
) -> Result<Vec<(String, Status)>, git2::Error> {
    let mut options = StatusOptions::new();
    options
        .include_untracked(untracked)
        .include_ignored(untracked)
        .update_index(false);
    if !paths.iter().any(|p| p == ".") {
        for path in paths {
            options.pathspec(path.as_str())?;
        }
    }
    Ok(repository
        .statuses(Some(&mut options))?
        .iter()
        .map(|entry| {
            let path = String::from_utf8_lossy(entry.path_bytes()).into_owned();
            (path, entry.status())
        })
        .collect())
}

fn stashes(repository: &mut Repository) -> Result<Vec<(usize, String, Oid)>, git2::Error> {
    let mut found = Vec::new();
    repository.stash_foreach(|index, message, id| {
        found.push((index, message.to_string(), *id));
        true
    })?;
    Ok(found)
}

fn head_commit(repository: &Repository) -> Option<Oid> {
    Some(repository.head().ok()?.peel_to_commit().ok()?.id())
}

fn head_text(repository: &Repository) -> String {
    let name = repository
        .find_reference("HEAD")
        .ok()
        .and_then(|h| h.symbolic_target().ok().flatten().map(String::from))
        .unwrap_or_default();
    format!("{name} {:?}", head_commit(repository))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::policy::classify_args;
    use crate::git::test_support::Repo;

    fn loss(repo: &Repo, command: &str) -> Loss {
        let args = shell_words::split(command).unwrap();
        Loss::assess(&[classify_args(&args, Some(repo.path()))], repo.path())
    }

    fn names(set: &BTreeSet<String>) -> Vec<&str> {
        set.iter().map(String::as_str).collect()
    }

    #[test]
    fn a_reset_loses_changes_and_commits() {
        let repo = Repo::new(&[("a", "one\n"), ("b", "one\n")]);
        repo.write("a", "two\n");
        repo.git(&["commit", "-qam", "two"]);
        repo.write("b", "changed\n");
        repo.write("new", "x");
        let lost = loss(&repo, "reset --hard HEAD~1");
        assert_eq!(names(&lost.modified), ["b"]);
        assert_eq!(lost.commits, 1);
        assert!(lost.untracked.is_empty() && !lost.unknown);
        // Another branch still has it.
        repo.git(&["branch", "keep"]);
        assert_eq!(loss(&repo, "reset --hard HEAD~1").commits, 0);
        repo.git(&["add", "b"]);
        let mixed = loss(&repo, "reset");
        assert!(mixed.modified.is_empty());
        assert_eq!(names(&mixed.unstaged), ["b"]);
    }

    #[test]
    fn a_clean_deletes_untracked_and_ignored_files() {
        let repo = Repo::new(&[("a", "one\n"), (".gitignore", "*.log\n")]);
        repo.write("x.log", "1");
        repo.write("new", "1");
        repo.write("dir/other", "1");
        let lost = loss(&repo, "clean -f");
        assert_eq!(names(&lost.untracked), ["new"]);
        assert!(lost.ignored.is_empty());
        let lost = loss(&repo, "clean -fdx");
        assert_eq!(names(&lost.untracked), ["dir/", "new"]);
        assert_eq!(names(&lost.ignored), ["x.log"]);
        assert!(lost.describe().contains("no checkpoint"));
    }

    #[test]
    fn named_paths_only() {
        let repo = Repo::new(&[("a", "1\n"), ("b", "1\n")]);
        repo.write("a", "2\n");
        repo.write("b", "2\n");
        assert_eq!(names(&loss(&repo, "checkout -- a").modified), ["a"]);
        assert_eq!(names(&loss(&repo, "restore b").modified), ["b"]);
        assert_eq!(names(&loss(&repo, "restore .").modified), ["a", "b"]);
        assert_eq!(names(&loss(&repo, "checkout -f main").modified), ["a", "b"]);
    }

    #[test]
    fn a_pattern_to_keep_is_not_a_path() {
        let repo = Repo::new(&[("a", "one\n")]);
        repo.write("notes", "1");
        repo.write("dir/other", "1");
        for command in [
            "clean -fd -e build",
            "clean -fde build",
            "clean -fd -ebuild",
            "clean -fd --exclude build",
            "clean -fd --exclude=build",
        ] {
            let lost = loss(&repo, command);
            assert_eq!(names(&lost.untracked), ["dir/", "notes"], "{command}");
        }
        // The letters of a pattern are not options.
        let lost = loss(&repo, "clean -f -ed");
        assert_eq!(names(&lost.untracked), ["notes"]);
        // A directory that is named goes without `-d`.
        let lost = loss(&repo, "clean -f -edx -- notes dir");
        assert_eq!(names(&lost.untracked), ["dir/", "notes"]);
    }

    #[test]
    fn what_cannot_be_read_is_not_called_harmless() {
        let repo = Repo::new(&[("a", "1\n"), ("b", "1\n")]);
        repo.write("a", "2\n");
        repo.write("b", "2\n");
        let both = loss(&repo, "checkout -- a :/");
        assert_eq!(names(&both.modified), ["a", "b"]);
        repo.git(&["branch", "x"]);
        for command in [
            "branch -D nope",
            "tag -d nope",
            "reset --hard nope",
            "stash drop",
        ] {
            let lost = loss(&repo, command);
            assert!(lost.unknown && !lost.tips.is_empty(), "{command}");
        }
        assert!(!loss(&repo, "branch -M x new").unknown);
        let word = |text: &str| crate::git::policy::Word {
            dynamic: text.starts_with('$'),
            ..crate::git::policy::Word::plain(text)
        };
        let args = ["branch", "-D", "$B"].map(word);
        let op = crate::git::policy::classify(&args, &[], Some(repo.path()));
        assert!(Loss::assess(&[op], repo.path()).unknown);
    }

    #[test]
    fn a_forced_rename_loses_the_branch_it_replaces() {
        let repo = Repo::new(&[("a", "1\n")]);
        repo.git(&["branch", "feature"]);
        repo.write("a", "2\n");
        repo.git(&["commit", "-qam", "only on main"]);
        let tip = repo.head();
        repo.git(&["switch", "-q", "feature"]);
        for command in [
            "branch -M feature main",
            "branch -C feature main",
            "branch -M main",
        ] {
            let lost = loss(&repo, command);
            assert_eq!(lost.commits, 1, "{command}");
            assert!(lost.tips.contains(&tip), "{command}");
        }
    }

    /// AT-47, first part.
    #[test]
    fn deleting_a_branch_counts_its_own_commits() {
        let repo = Repo::new(&[("a", "1\n")]);
        repo.git(&["switch", "-qc", "topic"]);
        for n in ["2\n", "3\n"] {
            repo.write("a", n);
            repo.git(&["commit", "-qam", "more"]);
        }
        let tip = repo.head();
        repo.git(&["switch", "-q", "main"]);
        let lost = loss(&repo, "branch -D topic");
        assert_eq!(lost.commits, 2);
        assert!(lost.tips.contains(&tip));
    }

    #[test]
    fn stashes_and_unknown_operations() {
        let repo = Repo::new(&[("a", "1\n")]);
        repo.write("a", "2\n");
        repo.git(&["stash", "-q"]);
        let lost = loss(&repo, "stash drop");
        assert_eq!(lost.notes.len(), 1, "{lost:?}");
        assert_eq!(lost.tips.len(), 2);
        let lost = loss(&repo, "gc");
        assert!(lost.unknown && lost.describe().contains("could not be computed"));
        assert_eq!(lost.tips.len(), 2);
    }

    #[test]
    fn the_fingerprint_follows_head_and_the_loss() {
        let repo = Repo::new(&[("a", "1\n")]);
        let ops = [classify_args(&["gc".to_string()], Some(repo.path()))];
        let print = || Loss::assess(&ops, repo.path()).fingerprint(&ops, "x");
        let first = print();
        assert_eq!(first, print());
        repo.write("a", "2\n");
        repo.git(&["commit", "-qam", "two"]);
        assert_ne!(first, print());
    }
}
