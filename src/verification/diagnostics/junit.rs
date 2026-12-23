//! JUnit XML reports, as Maven, Gradle and others write them.

use super::Found;
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Where build tools put reports, relative to a module.
const DIRECTORIES: &[&str] = &[
    "target/surefire-reports",
    "target/failsafe-reports",
    "build/test-results",
    "test-results",
    "reports",
];

const MAX_FILES: usize = 2_000;
const MAX_BYTES: u64 = 5_000_000;

/// The reports under `cwd` written since `since`.
pub fn report_files(cwd: &Path, since: SystemTime) -> Vec<String> {
    let mut paths: Vec<PathBuf> = Vec::new();
    // `target` and `build` are ignored by git: filters are off.
    let walk = ignore::WalkBuilder::new(cwd)
        .standard_filters(false)
        .max_depth(Some(8))
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !matches!(
                name.as_ref(),
                "node_modules" | ".git" | "classes" | "debug" | "release"
            )
        })
        .build();
    for entry in walk.flatten() {
        let path = entry.path();
        let named = path.extension().is_some_and(|e| e == "xml");
        let parent = path
            .parent()
            .unwrap_or(cwd)
            .to_string_lossy()
            .replace('\\', "/");
        let fresh = || {
            entry.metadata().is_ok_and(|m| {
                m.is_file() && m.len() <= MAX_BYTES && m.modified().is_ok_and(|t| t >= since)
            })
        };
        if named && DIRECTORIES.iter().any(|d| parent.contains(d)) && fresh() {
            paths.push(path.to_path_buf());
        }
        if paths.len() >= MAX_FILES {
            break;
        }
    }
    paths.sort();
    paths
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .collect()
}

fn attribute(tag: &BytesStart, name: &str) -> Option<String> {
    let attribute = tag.try_get_attribute(name).ok().flatten()?;
    let text = attribute.value.into_owned();
    Some(match quick_xml::escape::unescape(&text) {
        Ok(text) => text.into_owned(),
        Err(_) => text,
    })
}

/// The failed tests of one report. A report that is cut gives what it has.
pub(super) fn parse(xml: &str) -> Vec<Found> {
    let mut reader = Reader::from_str(xml);
    let mut found = Vec::new();
    let mut case: Option<(String, String, Option<String>, Option<u32>)> = None;
    let mut failed = false;
    while let Ok(event) = reader.read_event() {
        match event {
            Event::Start(tag) | Event::Empty(tag) => match tag.name().as_ref() {
                "testcase" => {
                    let class = attribute(&tag, "classname").unwrap_or_default();
                    let name = attribute(&tag, "name").unwrap_or_default();
                    let line = attribute(&tag, "line").and_then(|l| l.parse().ok());
                    case = Some((class, name, attribute(&tag, "file"), line));
                    failed = false;
                }
                "failure" | "error" if !failed => {
                    let Some((class, name, file, line)) = &case else {
                        continue;
                    };
                    // Once per test, also when it has several failures.
                    failed = true;
                    let message = attribute(&tag, "message")
                        .or_else(|| attribute(&tag, "type"))
                        .unwrap_or_else(|| "test failed".to_string());
                    let code = match class.is_empty() {
                        true => name.clone(),
                        false => format!("{class}.{name}"),
                    };
                    found.push(Found {
                        code: Some(code),
                        message: message.lines().take(8).collect::<Vec<_>>().join("\n"),
                        file: file.clone(),
                        line: *line,
                        ..Default::default()
                    });
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AT-22, AT-23.
    #[test]
    fn failed_cases() {
        let xml = r#"<?xml version="1.0"?><testsuite>
<testcase classname="com.A" name="ok"/>
<testcase classname="com.A" name="adds"><failure message="expected: &lt;3&gt; but was: &lt;4&gt;" type="x">at com.A</failure><error message="again"/></testcase>
<testcase classname="com.A" name="boom"><error type="java.lang.NPE"/></testcase>
</testsuite>"#;
        let all = parse(xml);
        assert_eq!(all.len(), 2, "{all:?}");
        assert_eq!(all[0].code.as_deref(), Some("com.A.adds"));
        assert_eq!(all[0].message, "expected: <3> but was: <4>");
        assert_eq!(all[1].message, "java.lang.NPE");
        assert_eq!(parse(&xml[..xml.len() - 90]).len(), 1);
    }

    #[test]
    fn only_new_reports_are_read() {
        let dir = tempfile::tempdir().unwrap();
        let reports = dir.path().join("app/target/surefire-reports");
        std::fs::create_dir_all(&reports).unwrap();
        std::fs::write(reports.join("TEST-a.xml"), "<a/>").unwrap();
        std::fs::write(dir.path().join("pom.xml"), "<b/>").unwrap();
        let hour = std::time::Duration::from_secs(3600);
        let now = SystemTime::now();
        assert_eq!(report_files(dir.path(), now - hour), ["<a/>"]);
        assert!(report_files(dir.path(), now + hour).is_empty());
    }
}
