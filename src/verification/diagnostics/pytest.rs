//! `pytest -q --tb=short -rf`.

use super::Found;
use regex::Regex;
use std::sync::LazyLock;

/// Whether more failed than [`parse`] finds in the summary.
pub(super) fn is_incomplete(stdout: &str) -> bool {
    static TOTAL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\b(\d+) (?:failed|errors?)\b").expect("valid pattern"));
    let summary = stdout
        .rsplit_once(" short test summary info ")
        .map_or("", |(_, rest)| rest);
    let lines = summary
        .lines()
        .filter(|l| l.starts_with("FAILED ") || l.starts_with("ERROR "))
        .count();
    let last = stdout.lines().rev().find(|l| !l.trim().is_empty());
    let numbers = TOTAL.captures_iter(last.unwrap_or_default());
    let total: usize = numbers.filter_map(|c| c[1].parse::<usize>().ok()).sum();
    parse(stdout).len() < lines.max(total)
}

pub(super) fn parse(stdout: &str) -> Vec<Found> {
    static SUMMARY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?m)^(?:FAILED|ERROR) (?P<file>[^\s:]+)(?:::(?P<test>[^\s\[]+(?:\[.*?\])?))?(?: - (?P<message>.*))?$",
        )
        .expect("valid pattern")
    });
    // The last place in the test's own traceback.
    static PLACE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?m)^(?P<file>[^\s:]+\.py):(?P<line>\d+): ").expect("valid pattern")
    });
    SUMMARY
        .captures_iter(stdout)
        .map(|c| {
            let file = c["file"].to_string();
            let test = c.name("test").map(|m| m.as_str().to_string());
            let title = test.as_deref().unwrap_or_default().replace("::", ".");
            // `____ TestA.test_b ____`
            let block = stdout
                .split_once(&format!("_ {title} _"))
                .map_or("", |(_, rest)| rest);
            let end = ["\n____", "\n===="]
                .iter()
                .filter_map(|mark| block.find(mark))
                .min();
            let block = end.map_or(block, |end| &block[..end]);
            let places = PLACE.captures_iter(block).filter(|p| p["file"] == file);
            let line = places.last().and_then(|p| p["line"].parse().ok());
            let details: Vec<&str> = block
                .lines()
                .filter_map(|l| l.strip_prefix("E   "))
                .take(8)
                .collect();
            Found {
                message: match (details.is_empty(), c.name("message")) {
                    (false, _) => details.join("\n"),
                    (true, Some(m)) => m.as_str().to_string(),
                    (true, None) => "failed".to_string(),
                },
                code: test,
                file: Some(file),
                line,
                ..Default::default()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::{tests::parsed, Parser};

    /// AT-22.
    #[test]
    fn failures_with_their_place() {
        let out = "\
.FE                                                       [100%]
=================================== FAILURES ===================================
_________________________________ TestA.test_b _________________________________
test_a.py:9: in test_b
    assert add(1, 1) == 3
E   assert 2 == 3
E    +  where 2 = add(1, 1)
=========================== short test summary info ============================
FAILED test_a.py::TestA::test_b - assert 2 == 3
ERROR test_a.py - ImportError: no module
1 failed, 1 passed in 0.12s
";
        let all = parsed(Parser::Pytest, out, "");
        assert_eq!(all.len(), 2, "{all:?}");
        assert_eq!(all[0].code.as_deref(), Some("TestA::test_b"));
        assert_eq!(
            (all[0].file.as_deref(), all[0].line),
            (Some("test_a.py"), Some(9))
        );
        assert!(all[0].message.starts_with("assert 2 == 3\n"));
        assert_eq!(all[1].message, "ImportError: no module");
    }

    #[test]
    fn a_name_with_spaces_is_read_and_a_lost_one_is_known() {
        let summary = "=== short test summary info ===\n";
        let out = format!(
            "{summary}FAILED test_a.py::test_b[a b] - assert 0\n\
             FAILED test_a.py::test_b[a - [b]]\n2 failed in 0.1s\n"
        );
        let all = parsed(Parser::Pytest, &out, "");
        let codes: Vec<_> = all.iter().filter_map(|d| d.code.as_deref()).collect();
        assert_eq!(codes, ["test_b[a b]", "test_b[a - [b]]"]);
        assert!(!super::is_incomplete(&out));
        let odd = format!("{out}FAILED odd name.py::test - x\n");
        assert!(super::is_incomplete(&odd));
        let error = format!("{summary}FAILED test_a.py::t - x\n1 failed, 1 error in 0.1s\n");
        assert!(super::is_incomplete(&error));
    }
}
