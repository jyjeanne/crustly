//! Cargo: compiler messages as JSON, and the text of `cargo test`.

use super::Found;
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

/// `cargo ... --message-format=json`.
pub(super) fn json(stdout: &str) -> Vec<Found> {
    stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|v| v["reason"] == "compiler-message")
        .filter_map(|v| message(&v["message"]))
        .collect()
}

fn message(message: &Value) -> Option<Found> {
    let level = message["level"].as_str()?;
    if !matches!(
        level,
        "error" | "warning" | "error: internal compiler error"
    ) {
        return None;
    }
    let text = message["message"].as_str()?;
    let code = message["code"]["code"].as_str().map(String::from);
    let spans = message["spans"].as_array().map_or(&[][..], Vec::as_slice);
    // "aborting due to 2 previous errors", "3 warnings emitted".
    if spans.is_empty() && code.is_none() && is_summary(text) {
        return None;
    }
    let span = spans.iter().find(|s| s["is_primary"] == true);
    let number = |key: &str| span?[key].as_u64().and_then(|n| u32::try_from(n).ok());
    let mut full = text.to_string();
    // What the message is about is often in the label only.
    if let Some(label) = span.and_then(|s| s["label"].as_str()) {
        if !text.contains(label) {
            full.push_str(&format!(": {label}"));
        }
    }
    let children = message["children"].as_array();
    let help = children.into_iter().flatten().find_map(|child| {
        let help = child["message"]
            .as_str()
            .filter(|_| child["level"] == "help")?;
        let replacement = child["spans"]
            .as_array()
            .and_then(|s| s.first())
            .and_then(|s| s["suggested_replacement"].as_str())
            .filter(|r| !r.is_empty());
        // "for further information visit ..." helps no one here.
        (!help.contains("https://")).then(|| match replacement {
            Some(r) => format!("{help}: `{r}`"),
            None => help.to_string(),
        })
    });
    Some(Found {
        warning: level == "warning",
        code,
        message: full,
        file: span.and_then(|s| s["file_name"].as_str()).map(String::from),
        line: number("line_start"),
        column: number("column_start"),
        suggestion: help,
    })
}

fn is_summary(text: &str) -> bool {
    text.starts_with("aborting due to")
        || text.starts_with("could not compile")
        || text.ends_with("warning emitted")
        || text.ends_with("warnings emitted")
        || text.starts_with("Some errors have detailed explanations")
}

/// The text of `cargo test`: compiler errors, or the tests that failed.
pub(super) fn test(stdout: &str, stderr: &str) -> Vec<Found> {
    static COMPILER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?m)^error(?:\[(?P<code>\w+)\])?: (?P<message>.+)\n +--> (?P<file>.+?):(?P<line>\d+):(?P<column>\d+)$",
        )
        .expect("valid pattern")
    });
    static FAILED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?m)^test (?P<name>.+?)(?: - should panic)? \.\.\. FAILED$")
            .expect("valid pattern")
    });
    // Rust 1.73 put the message on its own lines, after the place.
    static PANIC: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?m)^thread '.*' (?:\(\d+\) )?panicked at (?P<file>[^\n]+?):(?P<line>\d+):(?P<column>\d+):?$")
            .expect("valid pattern")
    });
    let number = |m: Option<regex::Match>| m.and_then(|m| m.as_str().parse().ok());

    let mut found: Vec<Found> = COMPILER
        .captures_iter(stderr)
        .map(|c| Found {
            code: c.name("code").map(|m| m.as_str().to_string()),
            message: c["message"].to_string(),
            file: Some(c["file"].to_string()),
            line: number(c.name("line")),
            column: number(c.name("column")),
            ..Default::default()
        })
        .collect();
    for c in FAILED.captures_iter(stdout) {
        let name = &c["name"];
        let block = stdout
            .split_once(&format!("---- {name} stdout ----\n"))
            .map_or("", |(_, rest)| rest);
        let end = ["\n---- ", "\n\nfailures:", "\ntest result:"]
            .iter()
            .filter_map(|mark| block.find(mark))
            .min();
        let block = end.map_or(block, |end| &block[..end]);
        let place = PANIC.captures(block);
        let message = match &place {
            Some(p) => &block[p.get(0).map_or(0, |m| m.end())..],
            None => block,
        };
        let message: Vec<&str> = message
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with("note: "))
            .take(8)
            .collect();
        found.push(Found {
            code: Some(name.to_string()),
            message: match message.is_empty() {
                true => "test failed".to_string(),
                false => message.join("\n"),
            },
            file: place.as_ref().map(|p| p["file"].to_string()),
            line: place.as_ref().and_then(|p| number(p.name("line"))),
            column: place.as_ref().and_then(|p| number(p.name("column"))),
            ..Default::default()
        });
    }
    found
}

#[cfg(test)]
mod tests {
    use super::super::tests::parsed;
    use super::super::{Parser, Severity};

    /// AT-22, AT-23.
    #[test]
    fn compiler_messages_as_json() {
        let line = |level: &str, code: &str, line: u32| {
            serde_json::json!({
                "reason": "compiler-message",
                "message": {
                    "level": level, "message": "mismatched types", "code": { "code": code },
                    "spans": [
                        { "is_primary": false, "file_name": "src/x.rs", "line_start": 1, "column_start": 1 },
                        { "is_primary": true, "file_name": "src/lib.rs", "line_start": line,
                          "column_start": 5, "label": "expected `u8`, found `&str`" }
                    ],
                    "children": [
                        { "level": "note", "message": "x", "spans": [] },
                        { "level": "help", "message": "consider", "spans": [{ "suggested_replacement": "1" }] }
                    ]
                }
            })
            .to_string()
        };
        let summary = serde_json::json!({
            "reason": "compiler-message",
            "message": { "level": "error", "message": "aborting due to 2 previous errors",
                         "code": null, "spans": [], "children": [] }
        });
        let out = [
            r#"{"reason":"compiler-artifact"}"#.to_string(),
            line("error", "E0308", 3),
            line("error", "E0308", 3),
            line("error", "E0308", 9),
            line("warning", "unused", 1),
            summary.to_string(),
            r#"{"reason":"compiler-mess"#.to_string(),
        ]
        .join("\n");
        let all = parsed(Parser::CargoJson, &out, "");
        assert_eq!(all.len(), 2, "{all:?}");
        let first = &all[0];
        assert_eq!(first.code.as_deref(), Some("E0308"));
        assert_eq!(first.file.as_deref(), Some("src/lib.rs"));
        assert_eq!(
            (first.line, first.column, first.count),
            (Some(3), Some(5), 2)
        );
        assert_eq!(
            first.message,
            "mismatched types: expected `u8`, found `&str`"
        );
        assert_eq!(first.suggestion.as_deref(), Some("consider: `1`"));
        assert_eq!(all[1].severity, Severity::Warning);
        assert!(parsed(Parser::CargoJson, "not json", "").is_empty());
    }

    #[test]
    fn failed_tests_with_their_place() {
        let out = "\
running 3 tests
test a::ok ... ok
test a::adds ... FAILED
test a::other ... FAILED

failures:

---- a::adds stdout ----

thread 'a::adds' (1234) panicked at src/lib.rs:12:9:
assertion `left == right` failed
  left: 3
 right: 4
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- a::other stdout ----
Error: \"no\"


failures:
    a::adds
    a::other

test result: FAILED. 1 passed; 2 failed; 0 ignored
";
        let all = parsed(
            Parser::CargoTest,
            out,
            "error: test failed, to rerun pass `--lib`\n",
        );
        assert_eq!(all.len(), 2, "{all:?}");
        assert_eq!(all[0].code.as_deref(), Some("a::adds"));
        assert_eq!(all[0].line, Some(12));
        assert!(all[0].message.ends_with("right: 4"), "{}", all[0].message);
        assert_eq!(all[1].message, "Error: \"no\"");

        let err = "error[E0425]: cannot find value `x` in this scope\n  --> src/lib.rs:2:5\n   |\n";
        let all = parsed(Parser::CargoTest, "", err);
        assert_eq!(all[0].code.as_deref(), Some("E0425"));
        assert_eq!((all[0].line, all[0].column), (Some(2), Some(5)));
    }
}
