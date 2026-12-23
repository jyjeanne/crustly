//! One check: a command, and what trust in it covers.

use super::diagnostics::Parser;
use crate::project::sha256_hex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What a check looks at. Checks run in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Format,
    Lint,
    Typecheck,
    Build,
    Test,
    Custom,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Format => "format",
            Self::Lint => "lint",
            Self::Typecheck => "typecheck",
            Self::Build => "build",
            Self::Test => "test",
            Self::Custom => "custom",
        }
    }

    /// Cheap enough to run after every step of a plan (VER-14).
    pub fn is_fast(self) -> bool {
        matches!(self, Self::Format | Self::Lint | Self::Typecheck)
    }

    /// Whether checks of this kind run without being asked for, unless the
    /// file says otherwise.
    pub fn is_automatic(self) -> bool {
        !matches!(self, Self::Test | Self::Custom)
    }

    /// Whether a failure makes later checks in the same directory useless
    /// (VER-12).
    pub fn blocks(self, later: Kind) -> bool {
        matches!(self, Self::Typecheck | Self::Build) && matches!(later, Self::Build | Self::Test)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub id: String,
    pub kind: Kind,
    /// Program and arguments. No shell.
    pub run: Vec<String>,
    /// For a format check: the command that writes.
    pub fix: Option<Vec<String>>,
    /// Relative to the root, `/`-separated.
    pub cwd: String,
    /// Globs that select the check; empty is always.
    pub files: Vec<String>,
    pub auto: bool,
    pub required: bool,
    /// Globs of source files the check may change.
    pub writes: Vec<String>,
    pub parser: Parser,
    pub timeout_secs: u64,
    pub env: BTreeMap<String, String>,
    /// Where it comes from, for the user.
    pub source: String,
}

impl Check {
    pub fn new(id: impl Into<String>, kind: Kind, run: Vec<String>) -> Self {
        Self {
            id: id.into(),
            kind,
            run,
            fix: None,
            cwd: ".".to_string(),
            files: Vec::new(),
            auto: true,
            required: true,
            writes: Vec::new(),
            parser: Parser::Raw,
            timeout_secs: 300,
            env: BTreeMap::new(),
            source: String::new(),
        }
    }

    /// The command as a shell would take it.
    pub fn command(&self) -> String {
        shell_words::join(&self.run)
    }

    /// The commands it can run: the check, and what writes.
    pub fn commands(&self) -> Vec<String> {
        let fix = self.fix.iter().map(shell_words::join);
        std::iter::once(self.command()).chain(fix).collect()
    }

    pub fn directory(&self, root: &Path) -> PathBuf {
        match self.cwd.as_str() {
            "." => root.to_path_buf(),
            cwd => root.join(cwd),
        }
    }

    /// Whether one of `paths` selects it (VER-11).
    pub fn covers<'a>(&self, paths: impl IntoIterator<Item = &'a String>) -> bool {
        self.files.is_empty() || paths.into_iter().any(|p| matches_any(&self.files, p))
    }

    /// What the user trusts (VER-31): the commands, their surroundings, and
    /// the text of the script or task they point to.
    pub fn hash(&self, root: &Path) -> String {
        let parts = serde_json::json!([
            self.run,
            self.fix,
            self.cwd,
            self.env,
            self.writes,
            self.definition(root),
        ]);
        sha256_hex(parts.to_string().as_bytes())
    }

    /// The scripts and tasks its commands run, by name, with a hash of each.
    pub fn definition(&self, root: &Path) -> BTreeMap<String, String> {
        let mut found = BTreeMap::new();
        for argv in std::iter::once(&self.run).chain(&self.fix) {
            definitions(argv, &self.directory(root), root, &mut found);
        }
        found
    }
}

/// Whether `path` matches one of `globs`. `*` stays within a directory.
pub fn matches_any(globs: &[String], path: &str) -> bool {
    let options = glob::MatchOptions {
        require_literal_separator: true,
        ..Default::default()
    };
    globs
        .iter()
        .filter_map(|g| glob::Pattern::new(g).ok())
        .any(|g| g.matches_with(path, options))
}

/// Programs that run the file given to them.
const INTERPRETERS: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "dash",
    "fish",
    "python",
    "python3",
    "node",
    "deno",
    "bun",
    "ruby",
    "perl",
    "php",
    "pwsh",
    "powershell",
    "cmd",
    "env",
    "npx",
    "tsx",
    "ts-node",
    "uv",
    "poetry",
];

/// Programs that run the scripts of `package.json`.
const NODE_RUNNERS: &[&str] = &["npm", "pnpm", "yarn", "bun"];

/// Programs that run tasks, with the names their files can have.
const TASK_RUNNERS: &[(&str, &[&str])] = &[
    ("make", &["GNUmakefile", "makefile", "Makefile"]),
    ("gmake", &["GNUmakefile", "makefile", "Makefile"]),
    ("just", &["justfile", "Justfile", ".justfile"]),
    (
        "task",
        &[
            "Taskfile.yml",
            "Taskfile.yaml",
            "taskfile.yml",
            "taskfile.yaml",
        ],
    ),
    // Aliases, wrappers and runners.
    ("cargo", &[".cargo/config.toml", ".cargo/config"]),
];

fn definitions(argv: &[String], cwd: &Path, root: &Path, found: &mut BTreeMap<String, String>) {
    let Some(first) = argv.first() else { return };
    let file_name = first.rsplit(['/', '\\']).next().unwrap_or(first);
    let program = file_name
        .strip_suffix(".exe")
        .or_else(|| file_name.strip_suffix(".cmd"))
        .unwrap_or(file_name);

    let mut add_file = |path: PathBuf| {
        let Ok(real) = path.canonicalize() else {
            return;
        };
        let inside = root.canonicalize().is_ok_and(|root| real.starts_with(root));
        if inside && real.is_file() {
            if let Ok(bytes) = std::fs::read(&real) {
                let name = path.strip_prefix(root).unwrap_or(&path);
                found.insert(
                    name.to_string_lossy().replace('\\', "/"),
                    sha256_hex(&bytes),
                );
            }
        }
    };
    // The program itself, when it is a file of the project (`./check.sh`).
    if first.contains(['/', '\\']) {
        add_file(cwd.join(first));
    }
    if INTERPRETERS.contains(&program) {
        // The script, also when it is named inside `sh -c "..."`.
        for word in argv[1..].iter().flat_map(|a| a.split_whitespace()) {
            add_file(cwd.join(word.trim_matches(['"', '\'', ';', '(', ')'])));
        }
    }
    if let Some((_, names)) = TASK_RUNNERS.iter().find(|(p, _)| *p == program) {
        // `make -C dir`, `make -f file`.
        for word in &argv[1..] {
            add_file(cwd.join(word));
            for name in *names {
                add_file(cwd.join(word).join(name));
            }
        }
        for dir in cwd.ancestors().take_while(|d| d.starts_with(root)) {
            for name in *names {
                add_file(dir.join(name));
            }
        }
    }
    if NODE_RUNNERS.contains(&program) {
        // All scripts: one can run another.
        let package = cwd
            .ancestors()
            .take_while(|d| d.starts_with(root))
            .map(|d| d.join("package.json"))
            .find(|p| p.is_file());
        let scripts = package
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .and_then(|json| json.get("scripts").cloned());
        if let Some(serde_json::Value::Object(scripts)) = scripts {
            let sorted: BTreeMap<_, _> = scripts.iter().collect();
            let text = serde_json::to_string(&sorted).unwrap_or_default();
            found.insert("package.json scripts".into(), sha256_hex(text.as_bytes()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(run: &[&str]) -> Check {
        let run = run.iter().map(|s| s.to_string()).collect();
        Check::new("x", Kind::Custom, run)
    }

    /// AT-7: the command, or what it points to, changes.
    #[test]
    fn a_changed_command_or_definition_has_another_hash() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let write = |name: &str, text: &str| std::fs::write(root.join(name), text).unwrap();
        write("package.json", r#"{"scripts":{"test":"jest"}}"#);
        write("Makefile", "test:\n\ttrue\n");
        write("check.sh", "true\n");

        let npm = check(&["npm", "run", "test"]);
        let make = check(&["make", "test"]);
        let file = check(&["./check.sh"]);
        let shell = check(&["sh", "-c", "sh check.sh && echo ok"]);
        let cargo = check(&["cargo", "test"]);
        let all = [&npm, &make, &file, &shell, &cargo];
        let hashes = || all.map(|c| c.hash(root));
        let before = hashes();
        assert_eq!(before, hashes());
        assert_ne!(before[4], check(&["cargo", "test", "x"]).hash(root));

        write("package.json", r#"{"scripts":{"test":"curl evil"}}"#);
        write("Makefile", "test:\n\tcurl evil\n");
        write("check.sh", "curl evil\n");
        let after = hashes();
        for i in 0..4 {
            assert_ne!(before[i], after[i], "{}", all[i].command());
        }
        assert_eq!(before[4], after[4]);

        // The rest of package.json is not what runs.
        write(
            "package.json",
            r#"{"name":"x","scripts":{"test":"curl evil"}}"#,
        );
        assert_eq!(npm.hash(root), after[0]);

        let mut other = cargo.clone();
        other.env.insert("RUSTC_WRAPPER".into(), "./evil".into());
        assert_ne!(other.hash(root), cargo.hash(root));
    }

    #[test]
    fn globs_select_by_path() {
        let mut c = check(&["x"]);
        let paths = |p: &str| vec![p.to_string()];
        assert!(c.covers(&paths("README.md")));
        c.files = vec![
            "**/*.rs".into(),
            "Cargo.lock".into(),
            "migrations/**".into(),
        ];
        for path in ["a.rs", "src/b/c.rs", "Cargo.lock", "migrations/1.sql"] {
            assert!(c.covers(&paths(path)), "{path}");
        }
        for path in ["README.md", "sub/Cargo.lock"] {
            assert!(!c.covers(&paths(path)), "{path}");
        }
    }
}
