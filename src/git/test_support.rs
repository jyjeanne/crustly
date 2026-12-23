//! Temporary repositories, driven with the real `git`.

use std::path::Path;
use std::process::Command;

pub struct Repo {
    dir: tempfile::TempDir,
}

impl Repo {
    /// On `main`, with one commit that holds `files`.
    pub fn new(files: &[(&str, &str)]) -> Self {
        let repo = Self::empty();
        for (name, text) in files {
            repo.write(name, text);
        }
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-qm", "first", "--allow-empty"]);
        repo
    }

    /// Without a commit.
    pub fn empty() -> Self {
        let repo = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        repo.git(&["init", "-q", "-b", "main"]);
        for (key, value) in [
            ("user.name", "Test"),
            ("user.email", "test@example.com"),
            ("core.autocrlf", "false"),
            ("commit.gpgsign", "false"),
            ("gc.auto", "0"),
        ] {
            repo.git(&["config", key, value]);
        }
        repo
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    /// Run git, which must succeed.
    pub fn git(&self, args: &[&str]) -> String {
        let (ok, output) = self.try_git(args);
        assert!(ok, "git {args:?}: {output}");
        output
    }

    pub fn try_git(&self, args: &[&str]) -> (bool, String) {
        let output = Command::new("git")
            .args(args)
            .current_dir(self.path())
            .output()
            .unwrap();
        let text = [output.stdout, output.stderr].concat();
        (
            output.status.success(),
            String::from_utf8_lossy(&text).trim_end().to_string(),
        )
    }

    pub fn write(&self, name: &str, text: impl AsRef<[u8]>) {
        let path = self.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    pub fn read(&self, name: &str) -> Option<String> {
        std::fs::read(self.path().join(name))
            .ok()
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }

    pub fn head(&self) -> String {
        self.git(&["rev-parse", "HEAD"])
    }

    /// Everything the user would notice: refs outside `refs/crustly/`,
    /// `HEAD`, the bytes of the index and the status.
    pub fn visible_state(&self) -> (String, Vec<u8>, String) {
        let refs = self
            .git(&["for-each-ref", "--format=%(refname) %(objectname)"])
            .lines()
            .filter(|line| !line.starts_with("refs/crustly/"))
            .collect::<Vec<_>>()
            .join("\n");
        let head = std::fs::read_to_string(self.path().join(".git/HEAD")).unwrap();
        let index = std::fs::read(self.path().join(".git/index")).unwrap_or_default();
        // Without this, `git status` itself refreshes the index.
        let status = self.git(&["--no-optional-locks", "status", "--porcelain"]);
        (format!("{refs}\n{head}"), index, status)
    }

    #[cfg(unix)]
    pub fn hook(&self, name: &str, script: &str) {
        use std::os::unix::fs::PermissionsExt;
        let path = self.path().join(".git/hooks").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}
