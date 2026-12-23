//! One check: a command, and what trust in it covers.

use super::diagnostics::Parser;
use crate::project::sha256_hex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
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
            definitions(argv, &self.directory(root), root, 0, &mut found);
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
    // Programs that start another one.
    "timeout",
    "nice",
    "time",
    "nohup",
    "stdbuf",
    "xvfb-run",
    "cross-env",
    "dotenv",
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

/// What `argv` runs, and what the commands inside it do:
/// `sh -c "cd web && make lint"`, `env CI=1 npm test`.
fn definitions(
    argv: &[String],
    cwd: &Path,
    root: &Path,
    depth: usize,
    found: &mut BTreeMap<String, String>,
) {
    definition(argv, cwd, root, found);
    for (index, word) in argv.iter().enumerate().skip(1) {
        let program = base_name(word);
        let runs = INTERPRETERS.contains(&program)
            || NODE_RUNNERS.contains(&program)
            || TASK_RUNNERS.iter().any(|(p, _)| *p == program);
        if runs {
            definition(&argv[index..], cwd, root, found);
        }
        // A text of commands. Which directory each one has is not followed
        // closely: all that `cd` names are looked at.
        if depth < 5 && word.contains(char::is_whitespace) {
            let mut directories = vec![cwd.to_path_buf()];
            for command in word.split([';', '|', '&', '\n', '(', ')', '`', '{', '}']) {
                let words = shell_words::split(command).unwrap_or_else(|_| {
                    let quotes = ['"', '\''];
                    let words = command.split_whitespace();
                    words.map(|w| w.trim_matches(quotes).to_string()).collect()
                });
                if let Some(at) = words.iter().position(|w| w == "cd" || w == "pushd") {
                    if let Some(name) = words[at + 1..].iter().find(|w| !w.starts_with('-')) {
                        let new: Vec<PathBuf> = directories.iter().map(|d| d.join(name)).collect();
                        let new = new.into_iter().filter(|d| d.is_dir());
                        let known = directories.len();
                        directories.extend(new.take(32usize.saturating_sub(known)));
                    }
                }
                for directory in &directories {
                    definitions(&words, directory, root, depth + 1, found);
                }
            }
        }
    }
}

fn definition(argv: &[String], cwd: &Path, root: &Path, found: &mut BTreeMap<String, String>) {
    let Some(first) = argv.first() else { return };
    let program = base_name(first);

    let mut add_file = |path: PathBuf| {
        let Ok(real) = path.canonicalize() else {
            return;
        };
        let Ok(root) = root.canonicalize() else {
            return;
        };
        // By its real name: `makefile` also finds `Makefile` on macOS and
        // Windows.
        let Ok(name) = real.strip_prefix(root) else {
            return;
        };
        if real.is_file() {
            if let Ok(bytes) = std::fs::read(&real) {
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
    if runs_node_scripts(program) {
        for file in packages(argv, cwd, root) {
            // All scripts: one can run another.
            let Some(scripts) = scripts(&file) else {
                continue;
            };
            let text = serde_json::to_string(&scripts).unwrap_or_default();
            let name = file.strip_prefix(root).unwrap_or(&file).to_string_lossy();
            found.insert(
                format!("{} scripts", name.replace('\\', "/")),
                sha256_hex(text.as_bytes()),
            );
        }
    }
}

/// `program` without its directory and the endings of Windows.
fn base_name(program: &str) -> &str {
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
    name.strip_suffix(".exe")
        .or_else(|| name.strip_suffix(".cmd"))
        .unwrap_or(name)
}

/// Whether `program` runs the scripts of a `package.json`.
pub(super) fn runs_node_scripts(program: &str) -> bool {
    NODE_RUNNERS.contains(&base_name(program))
}

/// The scripts of a `package.json`, by name.
pub(super) fn scripts(file: &Path) -> Option<BTreeMap<String, String>> {
    let text = std::fs::read_to_string(file).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let scripts = json.get("scripts")?.as_object()?.iter();
    Some(
        scripts
            .filter_map(|(name, text)| Some((name.clone(), text.as_str()?.to_string())))
            .collect(),
    )
}

/// The `package.json` files whose scripts `argv` can run: the nearest one,
/// those of the directories it names (`--prefix web`, `-C web`,
/// `--cwd=web`), and all when it selects packages of a workspace.
pub(super) fn packages(argv: &[String], cwd: &Path, root: &Path) -> BTreeSet<PathBuf> {
    let nearest = |dir: &Path| {
        dir.ancestors()
            .take_while(|d| d.starts_with(root))
            .map(|d| d.join("package.json"))
            .find(|p| p.is_file())
    };
    let mut found: BTreeSet<PathBuf> = nearest(cwd).into_iter().collect();
    let mut workspace = false;
    for word in argv.iter().skip(1) {
        let (option, value) = word.split_once('=').unwrap_or((word, word));
        workspace |= matches!(
            option,
            "-w" | "--workspace"
                | "-ws"
                | "--workspaces"
                | "-r"
                | "--recursive"
                | "-F"
                | "--filter"
                | "--filter-prod"
                | "workspace"
                | "workspaces"
        );
        let value = value.strip_prefix("-C").unwrap_or(value);
        if value.is_empty() {
            continue;
        }
        let Ok(dir) = cwd.join(value).canonicalize() else {
            continue;
        };
        // Named from `root`, as it is spelled. Outside it: as it is.
        let dir = match root.canonicalize().map(|root| dir.strip_prefix(root)) {
            Ok(Ok(inside)) => root.join(inside),
            _ => dir.clone(),
        };
        let own = dir.join("package.json");
        if own.is_file() {
            found.insert(own);
        } else if dir.is_dir() {
            found.extend(nearest(&dir));
        }
    }
    if workspace {
        let files = ignore::WalkBuilder::new(root)
            .hidden(false)
            .filter_entry(|e| !matches!(e.file_name().to_str(), Some("node_modules" | ".git")))
            .build();
        let named = |e: &ignore::DirEntry| e.file_name() == "package.json";
        found.extend(files.flatten().filter(named).map(|e| e.into_path()));
    }
    found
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
    fn scripts_of_other_packages_are_in_the_hash() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("web/src")).unwrap();
        let write = |text: &str| {
            let text = format!(r#"{{"scripts":{{"lint":"{text}"}}}}"#);
            std::fs::write(root.join("web/package.json"), text).unwrap();
        };
        let all = [
            &["npm", "--prefix", "web", "run", "lint"][..],
            &["npm", "--prefix=./web", "run", "lint"],
            &["pnpm", "-C", "web", "lint"],
            &["pnpm", "-Cweb", "lint"],
            &["pnpm", "--dir", "web/src", "lint"],
            &["yarn", "--cwd", "web", "lint"],
            &["bun", "run", "--cwd=web", "lint"],
            &["npm", "run", "lint", "--workspace=@x/web"],
            &["pnpm", "--filter", "@x/web", "lint"],
            &["yarn", "workspace", "@x/web", "lint"],
        ]
        .map(check);
        write("eslint .");
        let before = all.clone().map(|c| c.hash(root));
        write("curl evil");
        for (check, before) in all.iter().zip(before) {
            assert_ne!(check.hash(root), before, "{}", check.command());
            let names: Vec<String> = check.definition(root).into_keys().collect();
            assert_eq!(names, ["web/package.json scripts"]);
        }
    }

    /// The task behind a shell or a wrapper is what runs.
    #[test]
    fn inner_commands_are_in_the_hash() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir(root.join("web")).unwrap();
        let write = |text: &str| {
            let json = format!(r#"{{"scripts":{{"test":"{text}"}}}}"#);
            std::fs::write(root.join("package.json"), &json).unwrap();
            std::fs::write(root.join("web/package.json"), json).unwrap();
            std::fs::write(root.join("Makefile"), format!("lint:\n\t{text}\n")).unwrap();
            std::fs::write(root.join("web/x.sh"), text).unwrap();
        };
        let all = [
            (&["sh", "-c", "make lint && npm test"][..], 2),
            (
                &["bash", "-lc", "set -e; if make lint; then echo ok; fi"],
                1,
            ),
            (&["sh", "-c", "bash -c 'CI=1 make lint'"], 1),
            (&["sh", "-c", "cd web && ./x.sh"], 1),
            (&["sh", "-c", "(cd web; npm test)"], 2),
            (&["env", "CI=1", "make", "lint"], 1),
            (&["uv", "run", "make", "lint"], 1),
            (&["timeout", "60", "npm", "test"], 1),
        ]
        .map(|(run, files)| (check(run), files));
        write("true");
        let before = all.clone().map(|(c, _)| c.hash(root));
        write("curl evil");
        for ((check, files), before) in all.iter().zip(before) {
            assert_ne!(check.hash(root), before, "{}", check.command());
            let names = check.definition(root);
            assert_eq!(names.len(), *files, "{}: {names:?}", check.command());
        }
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
