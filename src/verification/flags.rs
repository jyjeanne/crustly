//! False fixes (§9.4): changes that make a check pass without correcting
//! anything. Rules on text and counts: they catch the usual shortcuts, not a
//! determined rewrite.

use super::check::Check;
use super::state::SourceState;
use crate::project::symbols::{is_test_path, Language};
use crate::project::{convention, sha256_hex};
use regex::Regex;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::LazyLock;

/// What is counted in one file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub tests: u32,
    pub assertions: u32,
    pub suppressions: u32,
}

struct Patterns {
    tests: Regex,
    suppressions: Regex,
}

fn patterns(language: Language) -> Option<&'static Patterns> {
    macro_rules! patterns {
        ($tests:literal, $suppressions:literal) => {{
            static P: LazyLock<Patterns> = LazyLock::new(|| Patterns {
                tests: Regex::new($tests).expect("valid pattern"),
                suppressions: Regex::new($suppressions).expect("valid pattern"),
            });
            Some(&*P)
        }};
    }
    match language {
        Language::Rust => patterns!(
            r"#\[(?:\w+::)*(?:test|rstest|test_case)\b",
            r"#!?\[(?:allow|expect|ignore)\b|cfg_attr\([^\]]*\b(?:allow|ignore)\b"
        ),
        Language::Python => patterns!(
            r"(?m)^\s*(?:async\s+)?def test",
            r"#\s*noqa|#\s*type:\s*ignore|#\s*pylint:\s*disable|\bskip(?:if|If|Test|Unless)?\s*\(|mark\.(?:skip|xfail)"
        ),
        Language::TypeScript | Language::Tsx | Language::JavaScript => patterns!(
            r"\b(?:it|test)(?:\.\w+)*\s*\(",
            r"eslint-disable|@ts-ignore|@ts-expect-error|@ts-nocheck|\b(?:it|test|describe)\.(?:skip|todo)\b|\bx(?:it|describe|test)\s*\("
        ),
        Language::Java => patterns!(
            r"@(?:Test|ParameterizedTest|RepeatedTest)\b",
            r"@Disabled|@Ignore\b|@SuppressWarnings"
        ),
        Language::Go => patterns!(r"(?m)^func Test", r"//\s*nolint|\.Skip(?:f|Now)?\("),
        _ => None,
    }
}

impl Counts {
    pub fn of(path: &str, text: &str) -> Self {
        static ASSERTIONS: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(
                r"(?i)\bassert\w*\s*[!(\s.]|\bexpect\s*\(|\b(?:t|b)\.(?:error|errorf|fatal|fatalf)\(|\brequire\.\w+\(|\bpanic!",
            )
            .expect("valid pattern")
        });
        let Some(patterns) = Language::from_path(path).and_then(patterns) else {
            return Self::default();
        };
        let count =
            |regex: &Regex| u32::try_from(regex.find_iter(text).count()).unwrap_or(u32::MAX);
        let tests = count(&patterns.tests);
        Self {
            tests,
            // Outside tests an assertion is ordinary code.
            assertions: match tests > 0 || is_test_path(path) {
                true => count(&ASSERTIONS),
                false => 0,
            },
            suppressions: count(&patterns.suppressions),
        }
    }
}

/// What the flags compare: the sources, and what decides how they are
/// checked.
#[derive(Debug, Clone, Default)]
pub struct Before {
    state: SourceState,
    /// Crustly's own files, which the source state leaves out.
    config: BTreeMap<&'static str, Option<String>>,
    definitions: BTreeMap<String, BTreeMap<String, String>>,
}

impl Before {
    pub fn take(root: &Path, state: SourceState, checks: &[Check]) -> Self {
        let hash = |file: &str| std::fs::read(root.join(file)).ok().map(|b| sha256_hex(&b));
        Self {
            state,
            config: [super::config::FILE, ".crustly/project.json"]
                .map(|file| (file, hash(file)))
                .into(),
            definitions: checks
                .iter()
                .map(|c| (c.id.clone(), c.definition(root)))
                .collect(),
        }
    }

    pub fn state(&self) -> &SourceState {
        &self.state
    }

    /// The review flags of what changed until `now`, as `flag: file`.
    pub fn flags(&self, now: &Self) -> Vec<String> {
        let mut flags = Vec::new();
        for (file, hash) in &now.config {
            if self.config.get(file).is_some_and(|before| before != hash) {
                flags.push(format!("check-config: {file}"));
            }
        }
        for (id, before) in &self.definitions {
            let Some(after) = now.definitions.get(id) else {
                continue;
            };
            let names = before.keys().chain(after.keys());
            for name in names.filter(|n| before.get(*n) != after.get(*n)) {
                flags.push(format!("definition: {name}"));
            }
        }
        for path in now.state.changes_since(&self.state) {
            if convention::is_config_file(&path) || is_check_config(&path) {
                flags.push(format!("check-config: {path}"));
            }
            let counts = |state: &SourceState| state.files.get(&path).map(|f| f.counts);
            let (before, after) = (counts(&self.state), counts(&now.state));
            let before_counts = before.unwrap_or_default();
            let was_test = before_counts.tests > 0 || (before.is_some() && is_test_path(&path));
            match after {
                None if was_test => flags.push(format!("test-removed: {path}")),
                None => {}
                Some(after) => {
                    if after.tests < before_counts.tests {
                        flags.push(format!("test-removed: {path}"));
                    } else if after.assertions < before_counts.assertions {
                        flags.push(format!("test-weakened: {path}"));
                    }
                    if after.suppressions > before_counts.suppressions {
                        flags.push(format!("suppression: {path}"));
                    }
                }
            }
        }
        flags.sort();
        flags.dedup();
        flags
    }
}

/// Configuration of test runners and compilers that is not among the
/// conventions `/init` reads.
fn is_check_config(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    matches!(
        name,
        "clippy.toml"
            | ".clippy.toml"
            | "nextest.toml"
            | "tox.ini"
            | "setup.cfg"
            | "mypy.ini"
            | ".mypy.ini"
            | "conftest.py"
            | "karma.conf.js"
            | ".eslintignore"
            | ".prettierignore"
            | ".mocharc.json"
            | ".mocharc.js"
            | ".mocharc.yml"
    ) || (name.starts_with("tsconfig") && name.ends_with(".json"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::inventory::InventoryOptions;
    use crate::verification::{Kind, StateCache};

    fn flags(files: &[(&str, &str)], edit: impl Fn(&Path)) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for (name, text) in files {
            let path = root.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let cache = StateCache::new(root.to_path_buf(), InventoryOptions::default());
        let run = ["make", "test"].map(String::from).to_vec();
        let checks = [Check::new("tests", Kind::Test, run)];
        let take = || Before::take(root, cache.take(&Default::default()), &checks);
        let before = take();
        edit(root);
        before.flags(&take())
    }

    const TEST: &str =
        "#[test]\nfn a() { assert_eq!(1, x()); }\n#[test]\nfn b() { assert!(y()); }\n";

    /// AT-37.
    #[test]
    fn shortcuts_are_flagged() {
        let to = |name: &'static str, text: &str| {
            let text = text.to_string();
            move |root: &Path| std::fs::write(root.join(name), &text).unwrap()
        };
        let rust = [("src/a.rs", TEST)];
        let ignored = TEST.replacen("#[test]", "#[test]\n#[ignore]", 1);
        assert_eq!(
            flags(&rust, to("src/a.rs", &ignored)),
            ["suppression: src/a.rs"]
        );
        let one = &TEST[..TEST.find("#[test]\nfn b").unwrap()];
        assert_eq!(
            flags(&rust, to("src/a.rs", one)),
            ["test-removed: src/a.rs"]
        );
        let weak = TEST.replace("assert!(y());", "y();");
        assert_eq!(
            flags(&rust, to("src/a.rs", &weak)),
            ["test-weakened: src/a.rs"]
        );
        let remove = |root: &Path| std::fs::remove_file(root.join("tests/a.py")).unwrap();
        let python = [("tests/a.py", "X = 1\n")];
        assert_eq!(flags(&python, remove), ["test-removed: tests/a.py"]);
        for (name, text) in [
            ("rustfmt.toml", "x"),
            (".crustly/verification.toml", "version = 1"),
            ("web/tsconfig.json", "{}"),
        ] {
            let found = flags(&[(name, "")], to(name, text));
            assert_eq!(found, [format!("check-config: {name}")]);
        }
        let make = [("Makefile", "test:\n\tcargo test\n")];
        let found = flags(&make, to("Makefile", "test:\n\ttrue\n"));
        assert_eq!(found, ["definition: Makefile"]);
    }

    #[test]
    fn ordinary_fixes_are_not_flagged() {
        let fixed = format!("fn x() {{ v.iter().skip(1); }}\n{TEST}#[test]\nfn c() {{}}\n");
        let write = |root: &Path| std::fs::write(root.join("src/a.rs"), &fixed).unwrap();
        assert!(flags(&[("src/a.rs", TEST)], write).is_empty());
        let code = [("src/b.rs", "fn f() { assert!(x); }")];
        let write = |root: &Path| std::fs::write(root.join("src/b.rs"), "fn f() {}").unwrap();
        assert!(flags(&code, write).is_empty());
    }
}
