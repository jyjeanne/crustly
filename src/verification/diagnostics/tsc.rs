//! `tsc --noEmit --pretty false`.

use super::Found;
use regex::Regex;
use std::sync::LazyLock;

pub(super) fn parse(stdout: &str) -> Vec<Found> {
    static LINE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:(?P<file>.+?)\((?P<line>\d+),(?P<column>\d+)\): )?(?P<level>error|warning) (?P<code>TS\d+): (?P<message>.*)$")
            .expect("valid pattern")
    });
    let mut found: Vec<Found> = Vec::new();
    for line in stdout.lines() {
        if let Some(c) = LINE.captures(line) {
            found.push(Found {
                warning: &c["level"] == "warning",
                code: Some(c["code"].to_string()),
                message: c["message"].to_string(),
                file: c.name("file").map(|m| m.as_str().to_string()),
                line: c.name("line").and_then(|m| m.as_str().parse().ok()),
                column: c.name("column").and_then(|m| m.as_str().parse().ok()),
                ..Default::default()
            });
        } else if let (true, Some(last)) = (line.starts_with("  "), found.last_mut()) {
            // The reasons, indented under the message.
            last.message.push_str(&format!("\n{line}"));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::super::{tests::parsed, Parser};

    /// AT-22.
    #[test]
    fn errors_with_their_reasons() {
        let out = "\
src/a.ts(3,7): error TS2322: Type 'A' is not assignable to type 'B'.
  Property 'x' is missing in type 'A'.
error TS5023: Unknown compiler option 'y'.
";
        let all = parsed(Parser::Tsc, out, "");
        assert_eq!(all.len(), 2, "{all:?}");
        assert_eq!(all[0].file.as_deref(), Some("src/a.ts"));
        assert_eq!((all[0].line, all[0].column), (Some(3), Some(7)));
        assert!(all[0].message.ends_with("missing in type 'A'."));
        assert_eq!(
            (all[1].code.as_deref(), &all[1].file),
            (Some("TS5023"), &None)
        );
    }
}
