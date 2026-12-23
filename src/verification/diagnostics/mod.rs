//! What a check reports, read from its output (§8). A parser explains a
//! failure; it never decides whether there is one.

mod cargo;
mod eslint;
mod junit;
mod pytest;
mod tsc;

use super::output::{plain, Secrets};
use crate::project::sha256_hex;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

pub use junit::report_files;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// Whether a failure was there before the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    New,
    PreExisting,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub severity: Severity,
    /// `E0308`, `clippy::needless_borrow`, or the name of a failed test.
    pub code: Option<String>,
    pub message: String,
    /// Relative to the root, `/`-separated. `None` when outside it.
    pub file: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
    /// The same problem has the same one after an edit above it.
    pub fingerprint: String,
    pub origin: Origin,
    /// How many times it was reported, at different places.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub count: u32,
    /// The other lines.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<u32>,
}

fn one() -> u32 {
    1
}

fn is_one(n: &u32) -> bool {
    *n == 1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Parser {
    /// No diagnostics: the output is shown as it is.
    #[default]
    Raw,
    /// One path per line: files that are not formatted.
    FileList,
    CargoJson,
    CargoTest,
    Tsc,
    EslintJson,
    Pytest,
    JunitXml,
}

/// A problem as a parser found it, with the path as the program wrote it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Found {
    warning: bool,
    code: Option<String>,
    message: String,
    file: Option<String>,
    line: Option<u32>,
    column: Option<u32>,
    suggestion: Option<String>,
}

/// Where a check ran, to make its paths relative to the root.
pub struct Place<'a> {
    pub root: &'a Path,
    pub cwd: &'a Path,
}

impl Place<'_> {
    /// `path` relative to the root.
    pub fn relative(&self, path: &str) -> Option<String> {
        let path = path.trim().replace('\\', "/");
        let path = path.strip_prefix("//?/").unwrap_or(&path);
        let given = Path::new(path);
        let candidates = match given.is_absolute() {
            true => vec![given.to_path_buf()],
            // A workspace member's check can name files from the root.
            false => vec![self.cwd.join(given), self.root.join(given)],
        };
        let real_root = self.root.canonicalize().ok();
        for candidate in &candidates {
            let clean = without_dots(candidate);
            let found = clean.strip_prefix(self.root).ok().map(Path::to_path_buf);
            let found = found.or_else(|| {
                let real = candidate.canonicalize().ok()?;
                let inside = real.strip_prefix(real_root.as_ref()?).ok()?;
                Some(inside.to_path_buf())
            });
            match found {
                Some(inside) if candidate.exists() || candidates.len() == 1 => {
                    return Some(inside.to_string_lossy().replace('\\', "/"));
                }
                _ => {}
            }
        }
        None
    }
}

fn without_dots(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            part => out.push(part),
        }
    }
    out
}

/// The files a formatter lists. `None` when a line is not a file of the
/// project: what it would change is then not known (§6.3).
pub fn listed_files(stdout: &[u8], place: &Place) -> Option<Vec<String>> {
    let text = plain(&String::from_utf8_lossy(stdout));
    let mut files = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let file = place.relative(line)?;
        if !place.root.join(&file).is_file() {
            return None;
        }
        if !files.contains(&file) {
            files.push(file);
        }
    }
    (!files.is_empty()).then_some(files)
}

/// Whether a failed check has a failure that is not among the diagnostics:
/// its output has to be shown and counted too.
pub fn has_unexplained(
    parser: Parser,
    diagnostics: &[Diagnostic],
    exit_code: Option<i32>,
    (stdout, stderr): (&[u8], &[u8]),
) -> bool {
    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        let stdout = || plain(&String::from_utf8_lossy(stdout));
        return parser == Parser::Pytest && pytest::is_incomplete(&stdout());
    }
    // Some tools can be told to fail on warnings.
    let on_warnings = match parser {
        Parser::EslintJson => exit_code == Some(1),
        Parser::CargoJson => String::from_utf8_lossy(stderr).contains("warnings are denied by"),
        _ => false,
    };
    diagnostics.is_empty() || !on_warnings
}

/// The diagnostics of a failed check, without secrets, the same problem once.
/// `reports` holds the contents of report files, for the parser that reads
/// those.
pub fn parse(
    parser: Parser,
    check_id: &str,
    (stdout, stderr): (&[u8], &[u8]),
    reports: &[String],
    place: &Place,
    secrets: &Secrets,
) -> Vec<Diagnostic> {
    let text = |bytes: &[u8]| plain(&String::from_utf8_lossy(bytes));
    let found = match parser {
        Parser::Raw => Vec::new(),
        Parser::FileList => listed_files(stdout, place)
            .unwrap_or_default()
            .into_iter()
            .map(|file| Found {
                message: "not formatted".to_string(),
                file: Some(place.root.join(file).to_string_lossy().into_owned()),
                ..Default::default()
            })
            .collect(),
        Parser::CargoJson => cargo::json(&String::from_utf8_lossy(stdout)),
        Parser::CargoTest => cargo::test(&text(stdout), &text(stderr)),
        Parser::Tsc => tsc::parse(&text(stdout)),
        Parser::EslintJson => eslint::parse(&String::from_utf8_lossy(stdout)),
        Parser::Pytest => pytest::parse(&text(stdout)),
        Parser::JunitXml => reports.iter().flat_map(|r| junit::parse(r)).collect(),
    };
    let clean = |text: String| secrets.redact(&plain(&text)).trim().to_string();
    let mut all: Vec<Diagnostic> = Vec::new();
    let mut places = HashSet::new();
    for found in found {
        let file = found.file.as_deref().and_then(|f| place.relative(f));
        let code = found.code.map(clean);
        let message = clean(found.message);
        let diagnostic = Diagnostic {
            severity: match found.warning {
                true => Severity::Warning,
                false => Severity::Error,
            },
            fingerprint: fingerprint(check_id, code.as_deref(), file.as_deref(), &message),
            code,
            message,
            // A line of a file that is not known says nothing.
            line: found.line.filter(|_| file.is_some()),
            column: found.column.filter(|_| file.is_some()),
            file,
            suggestion: found.suggestion.map(clean),
            origin: Origin::Unknown,
            count: 1,
            also: Vec::new(),
        };
        // A library and its tests report the same place twice.
        let place = (diagnostic.line, diagnostic.column);
        if !places.insert((diagnostic.fingerprint.clone(), place)) {
            continue;
        }
        let same = |d: &&mut Diagnostic| d.fingerprint == diagnostic.fingerprint;
        match all.iter_mut().find(same) {
            Some(known) => {
                known.count += 1;
                known.also.extend(diagnostic.line);
            }
            None => all.push(diagnostic),
        }
    }
    all
}

/// VER-40. Without line and column: an edit above moves them.
pub fn fingerprint(check: &str, code: Option<&str>, file: Option<&str>, message: &str) -> String {
    let parts = serde_json::json!([check, code, file, normalised(message)]);
    sha256_hex(parts.to_string().as_bytes())[..16].to_string()
}

/// `text` without what differs from one run to the next.
fn normalised(text: &str) -> String {
    static VARYING: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"(?x)
            (?P<path> (?: \b[A-Za-z]:[\\/] | (?-u:\B)/ ) [^\s:'"`()]+ )
            | 0[xX][0-9a-fA-F]+
            | \d+ (?: \.\d+ )? (?: \s? (?: ms | µs | ns | s | m )\b )?
            "#,
        )
        .expect("valid pattern")
    });
    let text = VARYING.replace_all(text, "#");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn parsed(parser: Parser, stdout: &str, stderr: &str) -> Vec<Diagnostic> {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("src")).unwrap();
        for name in ["src/lib.rs", "src/a.ts", "test_a.py"] {
            std::fs::write(dir.path().join(name), "x\n").unwrap();
        }
        let root = dir.path().to_string_lossy().replace('\\', "/");
        let stdout = stdout.replace("ROOT", &root);
        let place = Place {
            root: dir.path(),
            cwd: dir.path(),
        };
        let streams = (stdout.as_bytes(), stderr.as_bytes());
        parse(parser, "x", streams, &[], &place, &Secrets::default())
    }

    /// AT-24.
    #[test]
    fn a_moved_or_retimed_problem_keeps_its_fingerprint() {
        let print = |message: &str| fingerprint("c", Some("E1"), Some("a.rs"), message);
        assert_eq!(
            print("took 1.25s at 0x7ffe in /tmp/abc/x.rs, line 10"),
            print("took 310ms at 0x1234 in /tmp/def/y.rs, line 20"),
        );
        assert_ne!(print("expected `a`"), print("expected `b`"));
        assert_ne!(print("x"), fingerprint("c", Some("E1"), Some("b.rs"), "x"));
        assert_ne!(print("and/or"), print("and/not"));
    }

    #[test]
    fn a_list_with_an_unknown_line_is_no_list() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.rs"), "").unwrap();
        let place = Place {
            root: dir.path(),
            cwd: dir.path(),
        };
        let absolute = dir.path().join("a.rs").display().to_string();
        let list = |text: &str| listed_files(text.as_bytes(), &place);
        assert_eq!(list(&format!("{absolute}\na.rs\n")).unwrap(), ["a.rs"]);
        assert_eq!(list("a.rs\nChecking formatting...\n"), None);
        assert_eq!(list("/etc/passwd\n"), None);
        assert_eq!(list(""), None);
    }

    #[test]
    fn a_workspace_member_can_name_files_from_the_root() {
        let dir = tempfile::tempdir().unwrap();
        let cwd = dir.path().join("web");
        std::fs::create_dir_all(cwd.join("src")).unwrap();
        std::fs::write(cwd.join("src/a.ts"), "").unwrap();
        let place = Place {
            root: dir.path(),
            cwd: &cwd,
        };
        for path in ["src/a.ts", "web/src/a.ts", "./src/../src/a.ts"] {
            assert_eq!(place.relative(path).as_deref(), Some("web/src/a.ts"));
        }
        assert_eq!(place.relative("../../x"), None);
    }
}
