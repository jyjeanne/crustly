//! Stage 8: replacing the artifacts safely (spec §7).
//!
//! Lock, conflict check, backup, temporary file + fsync + rename, rollback.
//! Several renames are not one atomic operation: a run killed midway leaves
//! its backup unmarked, and the next run offers to restore it.

use super::{sha256_hex, ProjectError};
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::Write;
use std::path::{Path, PathBuf};

const KEPT_BACKUPS: usize = 3;
const MANIFEST: &str = "manifest.json";
const COMPLETE: &str = "complete";

/// One file to replace. `path` is relative to the root, `/`-separated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub path: String,
    /// The content seen at stage 2, `None` when the file did not exist.
    pub before: Option<Vec<u8>>,
    pub after: Vec<u8>,
}

fn write_error(what: &Path, err: std::io::Error) -> ProjectError {
    ProjectError::Write(format!("{}: {err}", what.display()))
}

/// Create `.crustly` in `root`. Refuses a link that leaves the project.
pub fn ensure_crustly_dir(root: &Path) -> std::io::Result<PathBuf> {
    let dir = root.join(".crustly");
    fs::create_dir_all(&dir)?;
    if !fs::canonicalize(&dir)?.starts_with(fs::canonicalize(root)?) {
        return Err(std::io::Error::other(".crustly is outside the project"));
    }
    Ok(dir)
}

/// A directory of `.crustly` that git must not see.
pub fn ensure_private_dir(root: &Path, name: &str) -> std::io::Result<PathBuf> {
    let dir = ensure_crustly_dir(root)?.join(name);
    fs::create_dir_all(&dir)?;
    if !fs::canonicalize(&dir)?.starts_with(fs::canonicalize(root)?) {
        return Err(std::io::Error::other(format!(
            ".crustly/{name} is outside the project"
        )));
    }
    let ignore = dir.join(".gitignore");
    if !ignore.exists() {
        fs::write(ignore, "*\n")?;
    }
    Ok(dir)
}

/// The file a target really is: a link inside the root is followed, one
/// that leaves it is refused.
fn resolve(root: &Path, path: &str) -> Result<PathBuf, ProjectError> {
    let target = root.join(path);
    if !target.is_symlink() {
        // A linked parent directory must not lead outside either.
        let parent = target.parent().unwrap_or(root);
        let inside = match fs::canonicalize(parent) {
            Ok(parent) => {
                parent.starts_with(fs::canonicalize(root).map_err(|e| write_error(root, e))?)
            }
            // `.crustly` may not exist yet.
            Err(_) => true,
        };
        return if inside {
            Ok(target)
        } else {
            Err(ProjectError::ReadOnly(path.to_string()))
        };
    }
    let root = fs::canonicalize(root).map_err(|e| write_error(root, e))?;
    fs::canonicalize(&target)
        .ok()
        .filter(|real| real.starts_with(&root))
        .ok_or_else(|| ProjectError::ReadOnly(format!("{path} (a link out of the project)")))
}

/// The current content of a target, `None` when it does not exist.
pub fn read_target(root: &Path, path: &str) -> Result<Option<Vec<u8>>, ProjectError> {
    let target = resolve(root, path)?;
    match fs::read(&target) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(write_error(&target, e)),
    }
}

/// Whether every target can be replaced, before any work is done
/// (INIT-022).
pub fn check_writable(root: &Path, paths: &[String]) -> Result<(), ProjectError> {
    for path in paths {
        let target = resolve(root, path)?;
        let read_only = || ProjectError::ReadOnly(path.clone());
        if let Ok(metadata) = fs::metadata(&target) {
            if !metadata.is_file()
                || metadata.permissions().readonly()
                || OpenOptions::new().write(true).open(&target).is_err()
            {
                return Err(read_only());
            }
        }
        // The nearest directory that exists must accept a new file.
        let mut dir = target.parent().unwrap_or(root);
        while !dir.exists() && dir != root {
            dir = dir.parent().unwrap_or(root);
        }
        let probe = dir.join(format!(".crustly-probe-{:08x}", rand::random::<u32>()));
        if fs::metadata(dir).is_ok_and(|m| m.permissions().readonly())
            || OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&probe)
                .is_err()
        {
            return Err(read_only());
        }
        let _ = fs::remove_file(probe);
    }
    Ok(())
}

/// Held while an `/init` writes; freed by the system if the process dies.
pub struct Lock {
    _file: Option<File>,
    /// `.crustly`, when this run created it: removed again if nothing else
    /// was put in it, so that quitting leaves no trace.
    created: Option<PathBuf>,
    /// Set when the file system does not support locks.
    pub warning: Option<String>,
}

impl Drop for Lock {
    fn drop(&mut self) {
        let Some(dir) = &self.created else {
            return;
        };
        let only_lock = fs::read_dir(dir)
            .map(|entries| entries.flatten().all(|e| e.file_name() == LOCK))
            .unwrap_or(false);
        if only_lock {
            let _ = fs::remove_file(dir.join(LOCK));
            let _ = fs::remove_dir(dir);
        }
    }
}

const LOCK: &str = "project.lock";

pub fn lock(root: &Path) -> Result<Lock, ProjectError> {
    let new = !root.join(".crustly").exists();
    let dir = ensure_crustly_dir(root).map_err(|_| ProjectError::ReadOnly(".crustly".into()))?;
    let path = dir.join(LOCK);
    let created = new.then_some(dir);
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(|_| ProjectError::ReadOnly(".crustly/project.lock".into()))?;
    match file.try_lock() {
        Ok(()) => Ok(Lock {
            _file: Some(file),
            created,
            warning: None,
        }),
        Err(TryLockError::WouldBlock) => Err(ProjectError::Locked),
        Err(TryLockError::Error(e)) => Ok(Lock {
            _file: None,
            created,
            warning: Some(format!("this file system does not support locks ({e})")),
        }),
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct BackupFile {
    path: String,
    existed: bool,
    /// SHA-256 of the content being written.
    after: String,
}

/// A backup whose run did not finish.
#[derive(Debug)]
pub struct Interrupted {
    dir: PathBuf,
    run: String,
    files: Vec<BackupFile>,
}

impl Interrupted {
    pub fn describe(&self) -> String {
        let names: Vec<&str> = self.files.iter().map(|f| f.path.as_str()).collect();
        format!("{} ({})", self.run, names.join(", "))
    }
}

fn runs(root: &Path) -> Vec<PathBuf> {
    let mut runs: Vec<PathBuf> = fs::read_dir(root.join(".crustly/backups"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join(MANIFEST).is_file())
        .collect();
    runs.sort();
    runs
}

/// The most recent run that was killed while writing. Only meaningful while
/// holding the [`Lock`].
pub fn interrupted(root: &Path) -> Option<Interrupted> {
    let dir = runs(root)
        .into_iter()
        .rfind(|run| !run.join(COMPLETE).exists())?;
    let files = serde_json::from_slice(&fs::read(dir.join(MANIFEST)).ok()?).ok()?;
    Some(Interrupted {
        run: dir.file_name()?.to_string_lossy().into_owned(),
        dir,
        files,
    })
}

/// Put back the files an interrupted run replaced. A file changed since is
/// left alone and returned.
pub fn restore(root: &Path, run: &Interrupted) -> Result<Vec<String>, ProjectError> {
    let mut kept = Vec::new();
    for (index, file) in run.files.iter().enumerate() {
        let target = resolve(root, &file.path)?;
        let _ = fs::remove_file(temporary(&target, &run.run));
        let current = read_target(root, &file.path)?;
        let original = if file.existed {
            let backup = run.dir.join(index.to_string());
            Some(fs::read(&backup).map_err(|e| write_error(&backup, e))?)
        } else {
            None
        };
        if current == original {
            continue;
        }
        if current.is_none_or(|c| sha256_hex(&c) != file.after) {
            kept.push(file.path.clone());
            continue;
        }
        match original {
            Some(bytes) => replace(&target, &bytes, &run.run)?,
            None => fs::remove_file(&target).map_err(|e| write_error(&target, e))?,
        }
    }
    dismiss(root, run)?;
    Ok(kept)
}

/// Keep the files as the interrupted run left them.
pub fn dismiss(root: &Path, run: &Interrupted) -> Result<(), ProjectError> {
    for file in &run.files {
        let _ = fs::remove_file(temporary(&resolve(root, &file.path)?, &run.run));
    }
    let done = run.dir.join(COMPLETE);
    fs::write(&done, "").map_err(|e| write_error(&done, e))
}

fn temporary(target: &Path, run: &str) -> PathBuf {
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    target.with_file_name(format!(".{name}.crustly-{run}.tmp"))
}

/// Replace one file atomically, keeping its permissions.
fn replace(target: &Path, bytes: &[u8], run: &str) -> Result<(), ProjectError> {
    let temporary = temporary(target, run);
    let write = || -> std::io::Result<()> {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(bytes)?;
        if let Ok(metadata) = fs::metadata(target) {
            file.set_permissions(metadata.permissions())?;
        }
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, target)?;
        #[cfg(unix)]
        if let Some(parent) = target.parent() {
            // The rename itself must survive a power loss.
            let _ = File::open(parent).and_then(|d| d.sync_all());
        }
        Ok(())
    };
    write().map_err(|e| {
        let _ = fs::remove_file(&temporary);
        write_error(target, e)
    })
}

/// Write `changes`, in order, while holding `_lock`. Unchanged files are not
/// touched. On failure, files already replaced are restored.
pub fn commit(root: &Path, changes: &[Change], _lock: &Lock) -> Result<Vec<String>, ProjectError> {
    // Compare everything first: nothing is written on a conflict.
    for change in changes {
        if read_target(root, &change.path)? != change.before {
            return Err(ProjectError::Conflict(change.path.clone()));
        }
    }
    let changes: Vec<&Change> = changes
        .iter()
        .filter(|c| c.before.as_deref() != Some(c.after.as_slice()))
        .collect();
    if changes.is_empty() {
        return Ok(Vec::new());
    }

    let run = format!(
        "{}-{:04x}",
        chrono::Utc::now().format("%Y-%m-%dT%H-%M-%SZ"),
        rand::random::<u16>()
    );
    let backups =
        ensure_private_dir(root, "backups").map_err(|e| write_error(&root.join(".crustly"), e))?;
    let dir = backups.join(&run);
    let backup = || -> std::io::Result<()> {
        fs::create_dir_all(&dir)?;
        for (index, change) in changes.iter().enumerate() {
            if let Some(bytes) = &change.before {
                let mut file = File::create(dir.join(index.to_string()))?;
                file.write_all(bytes)?;
                file.sync_all()?;
            }
        }
        let files: Vec<BackupFile> = changes
            .iter()
            .map(|c| BackupFile {
                path: c.path.clone(),
                existed: c.before.is_some(),
                after: sha256_hex(&c.after),
            })
            .collect();
        // Last: a run without it had not replaced anything yet.
        let mut file = File::create(dir.join(MANIFEST))?;
        file.write_all(&serde_json::to_vec_pretty(&files)?)?;
        file.sync_all()
    };
    if let Err(e) = backup() {
        let _ = fs::remove_dir_all(&dir);
        return Err(write_error(&dir, e));
    }

    for (index, change) in changes.iter().enumerate() {
        let written = resolve(root, &change.path).and_then(|t| replace(&t, &change.after, &run));
        if let Err(err) = written {
            let mut left = Vec::new();
            for done in changes[..index].iter().rev() {
                let undone = resolve(root, &done.path).and_then(|target| match &done.before {
                    Some(bytes) => replace(&target, bytes, &run),
                    None => fs::remove_file(&target).map_err(|e| write_error(&target, e)),
                });
                if undone.is_err() {
                    left.push(done.path.as_str());
                }
            }
            if left.is_empty() {
                let _ = fs::write(dir.join(COMPLETE), "");
                return Err(err);
            }
            return Err(ProjectError::Write(format!(
                "{err}; {} could not be restored, the originals are in {}",
                left.join(", "),
                dir.display()
            )));
        }
    }
    let _ = fs::write(dir.join(COMPLETE), "");

    let complete: Vec<PathBuf> = runs(root)
        .into_iter()
        .filter(|r| r.join(COMPLETE).exists())
        .collect();
    for old in &complete[..complete.len().saturating_sub(KEPT_BACKUPS)] {
        let _ = fs::remove_dir_all(old);
    }
    Ok(changes.iter().map(|c| c.path.clone()).collect())
}

/// `.crustly/.gitignore` with what lets `project.json` be committed, or
/// `None` when it already does.
pub fn gitignore_with_profile(current: Option<&str>) -> Option<String> {
    gitignore_with(current, "project.json")
}

/// The same for another file of `.crustly`.
pub fn gitignore_with(current: Option<&str>, file: &str) -> Option<String> {
    let line = format!("!{file}");
    let text = current.unwrap_or("# Ignore all Crustly runtime files\n*\n!.gitignore\n");
    if current.is_some() && text.lines().any(|l| l.trim() == line) {
        return None;
    }
    let mut text = text.to_string();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&line);
    text.push('\n');
    Some(text)
}

/// Whether a rule outside `.crustly` hides the profile from git, which
/// `.crustly/.gitignore` cannot undo.
pub fn is_hidden_from_git(root: &Path) -> bool {
    let Ok(repository) = git2::Repository::discover(root) else {
        return false;
    };
    let Some(work) = repository.workdir() else {
        return false;
    };
    let (Ok(work), Ok(root)) = (fs::canonicalize(work), fs::canonicalize(root)) else {
        return false;
    };
    let Ok(relative) = root.strip_prefix(work) else {
        return false;
    };
    // The directory, not the file: a file inside an excluded directory
    // cannot be re-included.
    repository
        .is_path_ignored(relative.join(".crustly/"))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(root: &Path, path: &str, after: &str) -> Change {
        Change {
            path: path.into(),
            before: read_target(root, path).unwrap(),
            after: after.into(),
        }
    }

    #[test]
    fn commit_backs_up_and_keeps_three_runs() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let lock = lock(root).unwrap();
        for i in 0..5 {
            let changes = [
                change(root, "AGENTS.md", &format!("v{i}")),
                change(root, ".crustly/project.json", "same"),
            ];
            let written = commit(root, &changes, &lock).unwrap();
            assert_eq!(written.len(), if i == 0 { 2 } else { 1 });
        }
        assert_eq!(runs(root).len(), 3);
        assert_eq!(fs::read_to_string(root.join("AGENTS.md")).unwrap(), "v4");
        assert!(interrupted(root).is_none());
        assert!(commit(root, &[change(root, "AGENTS.md", "v4")], &lock)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn a_second_lock_is_refused_until_the_first_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let first = lock(dir.path()).unwrap();
        assert!(matches!(lock(dir.path()), Err(ProjectError::Locked)));
        drop(first);
        assert!(lock(dir.path()).is_ok());
    }

    #[test]
    fn a_change_in_between_is_a_conflict_and_nothing_is_written() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let lock = lock(root).unwrap();
        let changes = [change(root, "A", "1"), change(root, "B", "2")];
        fs::write(root.join("B"), "user").unwrap();
        assert!(matches!(
            commit(root, &changes, &lock),
            Err(ProjectError::Conflict(f)) if f == "B"
        ));
        assert!(!root.join("A").exists());
    }

    #[test]
    fn a_failure_rolls_back() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("A"), "old").unwrap();
        fs::write(root.join("file"), "").unwrap();
        let lock = lock(root).unwrap();
        let mut changes = vec![change(root, "A", "new"), change(root, "C", "new")];
        // A directory that cannot be created.
        changes.push(Change {
            path: "file/B".into(),
            before: None,
            after: b"x".to_vec(),
        });
        let error = commit(root, &changes, &lock);
        assert!(error.is_err());
        assert_eq!(fs::read_to_string(root.join("A")).unwrap(), "old");
        assert!(!root.join("C").exists());
    }

    /// Leave the state of a run killed after its first rename.
    fn killed(root: &Path) -> Interrupted {
        let lock = lock(root).unwrap();
        let changes = [change(root, "A", "new"), change(root, "B", "created")];
        commit(root, &changes, &lock).unwrap();
        let run = runs(root).pop().unwrap();
        fs::remove_file(run.join(COMPLETE)).unwrap();
        fs::remove_file(root.join("B")).unwrap();
        let name = run.file_name().unwrap().to_string_lossy().into_owned();
        fs::write(temporary(&root.join("B"), &name), "partial").unwrap();
        interrupted(root).unwrap()
    }

    #[test]
    fn an_interrupted_run_can_be_restored_or_dismissed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("A"), "old").unwrap();
        let run = killed(root);
        assert!(run.describe().contains("A, B"));
        assert!(restore(root, &run).unwrap().is_empty());
        assert_eq!(fs::read_to_string(root.join("A")).unwrap(), "old");
        assert!(!root.join("B").exists());
        assert!(interrupted(root).is_none());

        let run = killed(root);
        fs::write(root.join("A"), "edited since").unwrap();
        assert_eq!(restore(root, &run).unwrap(), ["A"]);
        assert_eq!(fs::read_to_string(root.join("A")).unwrap(), "edited since");
        let run = killed(root);
        dismiss(root, &run).unwrap();
        assert_eq!(fs::read_to_string(root.join("A")).unwrap(), "new");
        assert!(interrupted(root).is_none());
        let left = fs::read_dir(root)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().ends_with(".tmp"));
        assert!(!left);
    }

    #[test]
    fn read_only_targets_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let paths = ["AGENTS.md".to_string(), ".crustly/project.json".to_string()];
        check_writable(root, &paths).unwrap();
        fs::write(root.join("AGENTS.md"), "x").unwrap();
        check_writable(root, &paths).unwrap();
        let mut permissions = fs::metadata(root.join("AGENTS.md")).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(root.join("AGENTS.md"), permissions).unwrap();
        assert!(matches!(
            check_writable(root, &paths),
            Err(ProjectError::ReadOnly(f)) if f == "AGENTS.md"
        ));
    }

    #[cfg(unix)]
    #[test]
    fn links_are_followed_inside_the_root_only_and_modes_kept() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("docs")).unwrap();
        fs::write(root.join("docs/A.md"), "old").unwrap();
        fs::set_permissions(root.join("docs/A.md"), fs::Permissions::from_mode(0o640)).unwrap();
        std::os::unix::fs::symlink("docs/A.md", root.join("AGENTS.md")).unwrap();
        let lock = lock(root).unwrap();
        commit(root, &[change(root, "AGENTS.md", "new")], &lock).unwrap();
        assert!(root.join("AGENTS.md").is_symlink());
        let real = root.join("docs/A.md");
        assert_eq!(fs::read_to_string(&real).unwrap(), "new");
        assert_eq!(
            fs::metadata(&real).unwrap().permissions().mode() & 0o777,
            0o640
        );

        fs::write(outside.path().join("X"), "x").unwrap();
        std::os::unix::fs::symlink(outside.path().join("X"), root.join("OUT.md")).unwrap();
        assert!(check_writable(root, &["OUT.md".into()]).is_err());
        assert!(read_target(root, "OUT.md").is_err());
    }

    #[test]
    fn the_gitignore_lets_the_profile_through() {
        let created = gitignore_with_profile(None).unwrap();
        assert_eq!(gitignore_with_profile(Some(&created)), None);
        assert_eq!(
            gitignore_with_profile(Some("*")).unwrap(),
            "*\n!project.json\n"
        );
    }
}
