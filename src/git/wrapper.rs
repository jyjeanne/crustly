//! `crustly` standing in for `git` in the processes the agent starts
//! (docs/git-checkpoints.md §8.1, GIT-70, GIT-71).
//!
//! A script or a build tool calls git without the shell tool seeing it. Found
//! first on their `PATH`, this judges the operation as the shell tool would
//! and refuses what the user would have to confirm. It acts on the user's
//! repository only: package managers reset and clean clones of their own.

use super::policy::{self, GitClass, GitOperation};
use super::repo::Repo;
use crate::llm::tools::sandbox::resolve_in;
use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// The git directory of the user's repository, shared by its worktrees.
const REPOSITORY: &str = "CRUSTLY_GIT_REPO";
/// As a shell says that a command cannot be run.
const REFUSED: u8 = 126;

const NAME: &str = if cfg!(windows) { "git.exe" } else { "git" };

/// The variables that put `program` in front of git for work in `root`.
/// `None` when `root` has no repository, or this cannot be set up.
pub fn environment(program: &Path, root: &Path) -> Option<HashMap<String, String>> {
    let repository = Repo::open(root).ok()?.common_dir();
    let dir = match link(program) {
        Ok(dir) => dir,
        Err(e) => {
            tracing::warn!("Scripts can reach git directly: {e}");
            return None;
        }
    };
    let path = std::env::var_os("PATH").unwrap_or_default();
    let path = std::env::join_paths(
        std::iter::once(dir.clone())
            .chain(std::env::split_paths(&path).filter(|p| !is_stand_in(p))),
    )
    .ok()?;
    Some(HashMap::from([
        ("PATH".to_string(), path.into_string().ok()?),
        (
            REPOSITORY.to_string(),
            repository.to_string_lossy().into_owned(),
        ),
    ]))
}

/// Whether `dir` is one that [`link`] makes, for this program or for another
/// build of it: two that took each other for git would call one another
/// for ever.
fn is_stand_in(dir: &Path) -> bool {
    let name = |path: &Path| path.file_name().and_then(OsStr::to_str).map(String::from);
    let id = name(dir).and_then(|n| n.strip_prefix("git-").map(String::from));
    id.is_some_and(|id| id.len() == 12 && id.chars().all(|c| c.is_ascii_hexdigit()))
        && dir.parent().and_then(name).as_deref() == Some("crustly")
}

/// A directory that holds `program` under the name `git`.
fn link(program: &Path) -> std::io::Result<PathBuf> {
    let program = program.canonicalize()?;
    let id = crate::project::sha256_hex(program.to_string_lossy().as_bytes());
    let dir = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("crustly")
        .join(format!("git-{}", &id[..12]));
    std::fs::create_dir_all(&dir)?;
    let link = dir.join(NAME);
    if is_current(&link, &program) {
        return Ok(dir);
    }
    let new = dir.join(format!(".{:08x}", rand::random::<u32>()));
    place(&program, &new)?;
    std::fs::rename(&new, &link).inspect_err(|_| {
        let _ = std::fs::remove_file(&new);
    })?;
    Ok(dir)
}

#[cfg(unix)]
fn is_current(link: &Path, program: &Path) -> bool {
    std::fs::read_link(link).is_ok_and(|to| to == program)
}

#[cfg(unix)]
fn place(program: &Path, at: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(program, at)
}

/// Links need a privilege on Windows, so it is the same file or a copy.
#[cfg(not(unix))]
fn is_current(link: &Path, program: &Path) -> bool {
    let facts = |path: &Path| {
        let metadata = std::fs::metadata(path).ok()?;
        Some((metadata.len(), metadata.modified().ok()?))
    };
    facts(link).is_some_and(|f| Some(f) == facts(program))
}

#[cfg(not(unix))]
fn place(program: &Path, at: &Path) -> std::io::Result<()> {
    std::fs::hard_link(program, at).or_else(|_| std::fs::copy(program, at).map(|_| ()))
}

/// Act as `git` when started under that name. Called before anything else in
/// `main`.
pub fn stand_in() -> Option<ExitCode> {
    let mut args = std::env::args_os();
    let name = PathBuf::from(args.next()?);
    if !name
        .file_stem()
        .is_some_and(|n| n.eq_ignore_ascii_case("git"))
    {
        return None;
    }
    let args: Vec<OsString> = args.collect();
    if let Some(repository) = std::env::var_os(REPOSITORY) {
        let words: Vec<String> = args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let dir = std::env::current_dir().unwrap_or_default();
        let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        if let Some(refused) = refusal(&words, &dir, Path::new(&repository), env) {
            eprintln!(
                "crustly: refused `{}`: it can destroy work in this repository, so the user has \
                 to confirm it. Run this git command by itself with the shell tool, where the \
                 user can be asked. Do not look for another way to do the same.",
                refused.display()
            );
            return Some(ExitCode::from(REFUSED));
        }
    }
    Some(run_git(&args))
}

/// The operation `args` ask for, when it is one the user must confirm and it
/// concerns `repository`.
fn refusal(
    args: &[String],
    dir: &Path,
    repository: &Path,
    env: impl Fn(&str) -> Option<String>,
) -> Option<GitOperation> {
    let operation = policy::classify_args(args, Some(dir));
    if operation.class < GitClass::Destructive {
        return None;
    }
    // The same options git reads, in its order.
    let mut dir = dir.to_path_buf();
    let mut git_dir = env("GIT_DIR");
    let mut work_tree = env("GIT_WORK_TREE");
    let mut words = args.iter();
    while let Some(word) = words.next().filter(|w| w.starts_with('-')) {
        let (name, mut value) = match word.split_once('=') {
            Some((name, value)) => (name, Some(value.to_string())),
            None => (word.as_str(), None),
        };
        if matches!(
            name,
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace"
        ) && value.is_none()
        {
            value = words.next().cloned();
        }
        match name {
            "-C" => dir = dir.join(value.unwrap_or_default()),
            "--git-dir" => git_dir = value,
            "--work-tree" => work_tree = value,
            _ => {}
        }
    }
    let is_users = |dir: &Path| {
        Repo::open(dir).is_ok_and(|repo| repo.common_dir() == resolve_in(".", repository))
    };
    let named = match git_dir {
        Some(git_dir) => git2::Repository::open(dir.join(git_dir))
            .is_ok_and(|r| resolve_in(".", r.commondir()) == resolve_in(".", repository)),
        None => is_users(&dir),
    };
    // Another repository's git can still write into the user's files.
    let written = work_tree.is_some_and(|tree| is_users(&dir.join(tree)));
    (named || written).then_some(operation)
}

/// Hand over to the real git.
fn run_git(args: &[OsString]) -> ExitCode {
    let Some(git) = real_git() else {
        eprintln!("crustly: git was not found");
        return ExitCode::from(127);
    };
    let mut command = Command::new(git);
    command.args(args);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Returns only when it fails.
        let error = command.exec();
        eprintln!("crustly: git could not be started: {error}");
        ExitCode::from(REFUSED)
    }
    #[cfg(not(unix))]
    match command.status() {
        Ok(status) => ExitCode::from(status.code().unwrap_or(1) as u8),
        Err(error) => {
            eprintln!("crustly: git could not be started: {error}");
            ExitCode::from(REFUSED)
        }
    }
}

/// The first git on the `PATH` that is not `crustly`.
fn real_git() -> Option<PathBuf> {
    let own = std::env::current_exe().and_then(|p| p.canonicalize()).ok();
    let path = std::env::var_os("PATH")?;
    let found = std::env::split_paths(&path)
        .filter(|dir| !is_stand_in(dir))
        .map(|dir| dir.join(OsStr::new(NAME)))
        .find(|git| is_program(git) && git.canonicalize().ok() != own);
    found
}

#[cfg(unix)]
fn is_program(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_program(path: &Path) -> bool {
    path.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_support::Repo as Project;

    #[test]
    fn the_stand_ins_of_other_builds_are_recognised() {
        assert!(is_stand_in(Path::new("/c/crustly/git-0123456789ab")));
        for other in [
            "/c/crustly/git-core",
            "/usr/bin",
            "/c/x/git-0123456789ab",
            "/",
        ] {
            assert!(!is_stand_in(Path::new(other)), "{other}");
        }
    }

    /// AT-48, AT-49, GIT-70.
    #[test]
    fn only_losses_in_the_users_repository_are_refused() {
        let users = Project::new(&[("a", "1\n"), ("sub/b", "1\n")]);
        let other = Project::new(&[("a", "1\n")]);
        let repository = users.path().join(".git");
        let refused = |args: &[&str], dir: &Path, env: &[(&str, &str)]| {
            let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
            let env = |name: &str| {
                let found = env.iter().find(|(n, _)| *n == name);
                found.map(|(_, v)| v.to_string())
            };
            refusal(&args, dir, &repository, env).is_some()
        };
        let (here, there) = (users.path(), other.path());
        let (here_text, there_text) = (here.to_str().unwrap(), there.to_str().unwrap());
        let reset = ["reset", "--hard"];
        assert!(refused(&reset, here, &[]));
        assert!(refused(&reset, &here.join("sub"), &[]));
        assert!(!refused(&["status"], here, &[]));
        assert!(!refused(&["commit", "-m", "x"], here, &[]));
        assert!(!refused(&reset, there, &[]));
        assert!(refused(&["-C", here_text, "reset", "--hard"], there, &[]));
        assert!(!refused(&["-C", there_text, "reset", "--hard"], here, &[]));

        let git_dir = repository.to_str().unwrap();
        assert!(refused(&reset, there, &[("GIT_DIR", git_dir)]));
        let option = format!("--git-dir={git_dir}");
        assert!(refused(&[&option, "gc"], there, &[]));
        let others = there.join(".git");
        let others = [("GIT_DIR", others.to_str().unwrap())];
        assert!(!refused(&reset, there, &others));
        assert!(refused(
            &["--work-tree", here_text, "reset", "--hard"],
            there,
            &others
        ));

        // A linked worktree is the same repository.
        let linked = tempfile::tempdir().unwrap();
        let linked = linked.path().join("w");
        users.git(&["worktree", "add", "-q", linked.to_str().unwrap()]);
        assert!(refused(&reset, &linked, &[]));
    }
}
