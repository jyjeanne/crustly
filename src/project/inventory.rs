//! Stage 3: the files of the repository, sorted, filtered and bounded.

use super::symbols::Language;
use super::{ProjectError, StopSignal};
use ignore::overrides::OverrideBuilder;
use ignore::WalkBuilder;
use std::path::Path;

/// Directories never entered.
const SKIPPED_DIRS: &[&str] = &[
    ".git",
    ".crustly",
    "target",
    "node_modules",
    "build",
    "dist",
    ".venv",
    "__pycache__",
];

/// Directories in which a manifest is not a project of its own.
const NOT_PROJECT_DIRS: &[&str] = &[
    "test",
    "tests",
    "__tests__",
    "fixture",
    "fixtures",
    "__fixtures__",
    "testdata",
    "example",
    "examples",
    "vendor",
    "vendored",
    "third_party",
    "thirdparty",
];

/// Whether [`scan`] leaves `path` out by its name alone, although it can be
/// a source file: `internal/build/gc.go`.
pub fn is_skipped_by_name(path: &str) -> bool {
    let name = file_name(path);
    is_generated_name(name)
        || is_secret_name(name)
        || parent_dir(path)
            .split('/')
            .any(|part| SKIPPED_DIRS.contains(&part))
}

/// Limits and filters of one inventory.
#[derive(Debug, Clone)]
pub struct InventoryOptions {
    pub max_files: usize,
    pub max_bytes: u64,
    /// A larger file is listed but never read.
    pub max_file_bytes: u64,
    /// When not empty, only matching files (and manifests) are kept.
    pub include: Vec<String>,
    /// Always win over `include`.
    pub exclude: Vec<String>,
}

impl Default for InventoryOptions {
    fn default() -> Self {
        Self {
            max_files: 20_000,
            max_bytes: 200_000_000,
            max_file_bytes: 1_048_576,
            include: Vec::new(),
            exclude: Vec::new(),
        }
    }
}

/// One file, by its `/`-separated path relative to the root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRecord {
    pub path: String,
    pub size: u64,
    pub mtime_ns: i64,
    pub language: Option<Language>,
}

impl FileRecord {
    pub fn name(&self) -> &str {
        file_name(&self.path)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Inventory {
    /// Sorted by path.
    pub files: Vec<FileRecord>,
    /// Limits reached: `max_files`, `max_bytes`, `timeout`.
    pub truncated: Vec<String>,
    /// Secret-like files left out, counted and never named.
    pub secret_files: usize,
    pub unreadable: usize,
    pub max_depth: usize,
    pub largest: u64,
}

impl Inventory {
    pub fn contains(&self, path: &str) -> bool {
        self.files
            .binary_search_by(|f| f.path.as_str().cmp(path))
            .is_ok()
    }

    /// Whether any file is under directory `dir` (`.` is the root).
    pub fn has_dir(&self, dir: &str) -> bool {
        self.under(dir).next().is_some()
    }

    /// The files under directory `dir`, in order.
    pub fn under<'a>(&'a self, dir: &'a str) -> impl Iterator<Item = &'a FileRecord> + 'a {
        let prefix = if dir == "." {
            String::new()
        } else {
            format!("{dir}/")
        };
        let start = self.files.partition_point(|f| f.path < prefix);
        self.files[start..]
            .iter()
            .take_while(move |f| f.path.starts_with(&prefix))
    }
}

pub fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The directory of `path`, `.` for a file at the root.
pub fn parent_dir(path: &str) -> &str {
    path.rsplit_once('/').map_or(".", |(dir, _)| dir)
}

/// `dir/name`, where `.` is the root.
pub fn join(dir: &str, name: &str) -> String {
    if dir == "." || dir.is_empty() {
        name.to_string()
    } else {
        format!("{dir}/{name}")
    }
}

/// Names that usually hold secrets: such files are never opened.
pub fn is_secret_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    if name.starts_with(".env") {
        return !matches!(name.as_str(), ".env.example" | ".env.sample");
    }
    let has_ext = |exts: &[&str]| exts.iter().any(|e| name.ends_with(e));
    // `id_*` are SSH keys (`id_rsa`); `id_map.rs` is code.
    (name.starts_with("id_") && Language::from_path(&name).is_none())
        || (name.starts_with("credentials") && Language::from_path(&name).is_none())
        || has_ext(&[".pem", ".key", ".p12", ".jks"])
}

/// Generated and minified files: listed nowhere, never parsed.
pub(crate) fn is_generated_name(name: &str) -> bool {
    [
        ".min.js",
        ".min.css",
        ".min.mjs",
        ".bundle.js",
        ".map",
        "_pb2.py",
        "_pb2_grpc.py",
        ".pb.go",
        ".g.dart",
    ]
    .iter()
    .any(|end| name.ends_with(end))
        || name.contains(".generated.")
}

/// Whether a manifest at `path` can be a project (not a fixture or example).
pub fn is_project_location(path: &str) -> bool {
    !parent_dir(path)
        .split('/')
        .any(|part| NOT_PROJECT_DIRS.contains(&part))
}

/// Files read by the manifest stage: they are kept first under a limit.
pub fn is_manifest(path: &str) -> bool {
    let name = file_name(path);
    super::root::MANIFESTS.contains(&name)
        || path.starts_with(".github/workflows/")
        || path == ".cargo/config.toml"
        || path.ends_with("/.cargo/config.toml")
        || matches!(
            name,
            "Makefile"
                | "makefile"
                | "GNUmakefile"
                | "justfile"
                | "Justfile"
                | "Taskfile.yml"
                | "Taskfile.yaml"
                | "Cargo.lock"
                | "package-lock.json"
                | "yarn.lock"
                | "pnpm-lock.yaml"
                | "pnpm-workspace.yaml"
                | "bun.lock"
                | "bun.lockb"
                | "uv.lock"
                | "poetry.lock"
                | "gradlew"
                | "mvnw"
                | "README.md"
                | "CONTRIBUTING.md"
                | "rust-toolchain.toml"
                | "rust-toolchain"
        )
        || super::convention::is_config_file(path)
}

/// Walk `root`. Selection under a limit happens after sorting, manifests
/// first, so the same repository is always cut in the same place.
pub fn scan(
    root: &Path,
    options: &InventoryOptions,
    stop: &StopSignal,
) -> Result<Inventory, ProjectError> {
    let started = std::time::Instant::now();
    let globs = |patterns: &[String], negate: bool| {
        let mut builder = OverrideBuilder::new(root);
        for pattern in patterns {
            let pattern = pattern.trim_start_matches('!');
            // `vendor/` as in a .gitignore: the directory and its content,
            // at any depth unless the pattern has another slash.
            let pattern = match pattern.strip_suffix('/') {
                Some(dir) if !dir.contains('/') => format!("**/{dir}/**"),
                Some(dir) => format!("{dir}/**"),
                None => pattern.to_string(),
            };
            let pattern = if negate {
                format!("!{pattern}")
            } else {
                pattern
            };
            builder
                .add(&pattern)
                .map_err(|e| ProjectError::Discovery(format!("bad glob: {e}")))?;
        }
        builder
            .build()
            .map_err(|e| ProjectError::Discovery(format!("bad glob: {e}")))
    };
    let exclude = globs(&options.exclude, true)?;
    let include = globs(&options.include, false)?;

    let mut inventory = Inventory::default();
    // Only files of the repository decide what is ignored: a global or
    // per-clone git exclude would make the result depend on the machine.
    let walk = WalkBuilder::new(root)
        .hidden(false)
        .follow_links(false)
        .parents(false)
        .git_global(false)
        .git_exclude(false)
        .require_git(false)
        .add_custom_ignore_filename(".crustlyignore")
        .overrides(exclude)
        .filter_entry(|entry| {
            let is_dir = entry.file_type().is_some_and(|t| t.is_dir());
            let name = entry.file_name().to_string_lossy();
            entry.depth() == 0 || !is_dir || !SKIPPED_DIRS.contains(&name.as_ref())
        })
        .build();
    let mut timed_out = false;
    for entry in walk {
        if stop.cancelled() {
            return Err(ProjectError::Interrupted);
        }
        if stop.timed_out() {
            timed_out = true;
            break;
        }
        let Ok(entry) = entry else {
            inventory.unreadable += 1;
            continue;
        };
        // `file_type` does not follow links, so a symlink is neither.
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let Some(path) = relative_path(root, entry.path()) else {
            continue;
        };
        let name = file_name(&path);
        if is_secret_name(name) {
            inventory.secret_files += 1;
            continue;
        }
        if is_generated_name(name) {
            continue;
        }
        if !options.include.is_empty()
            && !is_manifest(&path)
            && !include.matched(entry.path(), false).is_whitelist()
        {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            inventory.unreadable += 1;
            continue;
        };
        inventory.max_depth = inventory.max_depth.max(entry.depth());
        inventory.largest = inventory.largest.max(meta.len());
        inventory.files.push(FileRecord {
            language: Language::from_path(&path),
            size: meta.len(),
            mtime_ns: mtime_ns(&meta),
            path,
        });
    }

    inventory
        .files
        .sort_by(|a, b| (!is_manifest(&a.path), &a.path).cmp(&(!is_manifest(&b.path), &b.path)));
    if inventory.files.len() > options.max_files {
        inventory.files.truncate(options.max_files);
        inventory.truncated.push("max_files".to_string());
    }
    let mut total = 0u64;
    let fits = inventory.files.iter().position(|f| {
        if f.size <= options.max_file_bytes && (f.language.is_some() || is_manifest(&f.path)) {
            total += f.size;
        }
        total > options.max_bytes
    });
    if let Some(keep) = fits {
        inventory.files.truncate(keep);
        inventory.truncated.push("max_bytes".to_string());
    }
    if timed_out {
        inventory.truncated.push("timeout".to_string());
    }
    inventory.files.sort_by(|a, b| a.path.cmp(&b.path));
    tracing::debug!(
        elapsed_ms = started.elapsed().as_millis() as u64,
        files = inventory.files.len(),
        secret_files = inventory.secret_files,
        max_depth = inventory.max_depth,
        largest = inventory.largest,
        "project inventory"
    );
    Ok(inventory)
}

fn relative_path(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    let parts: Option<Vec<&str>> = relative
        .components()
        .map(|c| c.as_os_str().to_str())
        .collect();
    let path = parts?.join("/");
    // A name with a control character could forge lines in the output.
    (!path.is_empty() && !path.chars().any(char::is_control)).then_some(path)
}

fn mtime_ns(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX))
}

/// The text of a file of the inventory. `None` when it is too large, not
/// UTF-8, or no longer a plain file inside the root.
pub fn read_text(root: &Path, record: &FileRecord, max_file_bytes: u64) -> Option<String> {
    if record.size > max_file_bytes {
        return None;
    }
    let path = root.join(&record.path);
    let meta = std::fs::symlink_metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > max_file_bytes {
        return None;
    }
    let text = String::from_utf8(std::fs::read(&path).ok()?).ok()?;
    (!text.contains('\0')).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn paths(root: &Path, options: &InventoryOptions) -> Vec<String> {
        scan(root, options, &StopSignal::default())
            .unwrap()
            .files
            .into_iter()
            .map(|f| f.path)
            .collect()
    }

    #[test]
    fn ignored_secret_and_built_files_are_left_out() {
        let dir = tempfile::tempdir().unwrap();
        for path in [
            "src/a.rs",
            "target/b.rs",
            "node_modules/c.js",
            ".env",
            ".env.example",
            "id_rsa",
            "src/id_map.rs",
            "server.pem",
            "app.min.js",
            "ignored/x.rs",
            "private/y.rs",
            ".github/workflows/ci.yml",
        ] {
            write(dir.path(), path, "x");
        }
        write(dir.path(), ".gitignore", "ignored/\n");
        write(dir.path(), ".crustlyignore", "private/\n");
        let options = InventoryOptions::default();
        assert_eq!(
            paths(dir.path(), &options),
            [
                ".crustlyignore",
                ".env.example",
                ".github/workflows/ci.yml",
                ".gitignore",
                "src/a.rs",
                "src/id_map.rs"
            ]
        );
        let inventory = scan(dir.path(), &options, &StopSignal::default()).unwrap();
        assert_eq!(inventory.secret_files, 3);
    }

    #[test]
    fn exclusions_win_over_inclusions() {
        let dir = tempfile::tempdir().unwrap();
        for path in ["src/a.rs", "src/gen/b.rs", "docs/c.md", "Cargo.toml"] {
            write(dir.path(), path, "x");
        }
        let options = InventoryOptions {
            include: vec!["src/**".into()],
            exclude: vec!["src/gen/".into()],
            ..Default::default()
        };
        assert_eq!(paths(dir.path(), &options), ["Cargo.toml", "src/a.rs"]);
    }

    #[test]
    fn a_limit_keeps_manifests_first_and_the_same_files_every_time() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..50 {
            write(dir.path(), &format!("a/{i:02}.rs"), "x");
        }
        write(dir.path(), "z/Cargo.toml", "x");
        let options = InventoryOptions {
            max_files: 3,
            ..Default::default()
        };
        let first = scan(dir.path(), &options, &StopSignal::default()).unwrap();
        assert_eq!(first.truncated, ["max_files"]);
        let kept: Vec<_> = first.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(kept, ["a/00.rs", "a/01.rs", "z/Cargo.toml"]);
        assert_eq!(
            paths(dir.path(), &options),
            kept.iter().map(|s| s.to_string()).collect::<Vec<_>>()
        );
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        write(outside.path(), "secret.rs", "x");
        write(dir.path(), "a.rs", "x");
        std::os::unix::fs::symlink(outside.path(), dir.path().join("link")).unwrap();
        std::os::unix::fs::symlink(outside.path().join("secret.rs"), dir.path().join("l.rs"))
            .unwrap();
        assert_eq!(paths(dir.path(), &InventoryOptions::default()), ["a.rs"]);
    }
}
