//! Stage 1: the project root.
//!
//! Not `memory::project::identify`: for a linked worktree that returns the
//! main repository, whereas analysis must cover the worktree itself.

use super::ProjectError;
use std::path::{Path, PathBuf};

/// Files that make a directory a project.
pub const MANIFESTS: &[&str] = &[
    "Cargo.toml",
    "package.json",
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "settings.gradle",
    "settings.gradle.kts",
    "pyproject.toml",
    "setup.py",
    "go.mod",
    "go.work",
];

/// The root to analyse from `start`, or `explicit` when given: that
/// directory, else the nearest ancestor with `.git`, else the highest one
/// with a manifest. The home directory is never a root unless explicit.
pub fn find_root(start: &Path, explicit: Option<&Path>) -> Result<PathBuf, ProjectError> {
    find_root_below(start, explicit, dirs::home_dir().as_deref())
}

/// Whether `dir` is a file system root (`/`, `D:\`), the home directory or
/// holds it: never a project, and too much to read.
pub fn is_too_broad(dir: &Path) -> bool {
    let real = std::fs::canonicalize(dir);
    real.is_ok_and(|d| d.parent().is_none())
        || dirs::home_dir().is_some_and(|home| holds(dir, &home))
}

fn holds(dir: &Path, home: &Path) -> bool {
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    real(home).starts_with(real(dir))
}

fn find_root_below(
    start: &Path,
    explicit: Option<&Path>,
    home: Option<&Path>,
) -> Result<PathBuf, ProjectError> {
    if let Some(root) = explicit {
        return match std::fs::canonicalize(root) {
            Ok(path) if path.is_dir() => Ok(path),
            _ => Err(ProjectError::NoRoot(root.display().to_string())),
        };
    }
    let start = std::fs::canonicalize(start).unwrap_or_else(|_| start.to_path_buf());
    let home = home.map(|h| std::fs::canonicalize(h).unwrap_or_else(|_| h.to_path_buf()));
    let candidates: Vec<&Path> = start
        .ancestors()
        .take_while(|dir| Some(*dir) != home.as_deref())
        .collect();
    if let Some(dir) = candidates.iter().find(|dir| dir.join(".git").exists()) {
        return Ok(dir.to_path_buf());
    }
    candidates
        .iter()
        .rev()
        .find(|dir| MANIFESTS.iter().any(|name| dir.join(name).is_file()))
        .map(|dir| dir.to_path_buf())
        .ok_or_else(|| ProjectError::NoRoot(start.display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn canon(p: &Path) -> PathBuf {
        fs::canonicalize(p).unwrap()
    }

    #[test]
    fn home_and_what_holds_it_are_recognised() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("me");
        let inside = home.join("notes");
        fs::create_dir_all(&inside).unwrap();
        assert!(holds(&home, &home) && holds(dir.path(), &home));
        assert!(!holds(&inside, &home));
        // On Windows, the root of the current drive.
        assert!(is_too_broad(Path::new("/")));
    }

    #[test]
    fn the_nearest_git_wins_over_a_higher_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("repo");
        fs::create_dir_all(repo.join("src/deep")).unwrap();
        fs::write(dir.path().join("Cargo.toml"), "").unwrap();
        // A worktree or submodule has a `.git` file.
        fs::write(repo.join(".git"), "gitdir: elsewhere\n").unwrap();
        assert_eq!(
            find_root(&repo.join("src/deep"), None).unwrap(),
            canon(&repo)
        );
    }

    #[test]
    fn without_git_the_highest_manifest_below_home_wins() {
        let home = tempfile::tempdir().unwrap();
        let top = home.path().join("top");
        fs::create_dir_all(top.join("inner")).unwrap();
        fs::write(home.path().join("package.json"), "{}").unwrap();
        fs::write(top.join("Cargo.toml"), "").unwrap();
        fs::write(top.join("inner/Cargo.toml"), "").unwrap();
        assert_eq!(
            find_root_below(&top.join("inner"), None, Some(home.path())).unwrap(),
            canon(&top)
        );
        assert!(matches!(
            find_root_below(home.path(), None, Some(home.path())),
            Err(ProjectError::NoRoot(_))
        ));
    }

    #[test]
    fn an_explicit_root_needs_no_manifest_but_must_exist() {
        let dir = tempfile::tempdir().unwrap();
        assert!(find_root(Path::new("/"), Some(dir.path())).is_ok());
        assert!(find_root(Path::new("/"), Some(&dir.path().join("no"))).is_err());
    }
}
