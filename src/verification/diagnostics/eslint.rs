//! `eslint -f json`.

use super::Found;
use serde_json::Value;

pub(super) fn parse(stdout: &str) -> Vec<Found> {
    // A package manager prints its own lines first.
    let start = stdout.find("[{").unwrap_or(0);
    let files: Vec<Value> = serde_json::Deserializer::from_str(&stdout[start..])
        .into_iter()
        .next()
        .and_then(Result::ok)
        .unwrap_or_default();
    let mut found = Vec::new();
    for file in &files {
        for message in file["messages"].as_array().into_iter().flatten() {
            let number = |key: &str| message[key].as_u64().and_then(|n| u32::try_from(n).ok());
            found.push(Found {
                warning: message["severity"] == 1,
                code: message["ruleId"].as_str().map(String::from),
                message: message["message"].as_str().unwrap_or_default().to_string(),
                file: file["filePath"].as_str().map(String::from),
                line: number("line"),
                column: number("column"),
                suggestion: message["suggestions"][0]["desc"].as_str().map(String::from),
            });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::super::{tests::parsed, Parser, Severity};

    /// AT-22, AT-23.
    #[test]
    fn messages_of_each_file() {
        let out = r#"> lint
[{"filePath":"ROOT/src/a.ts","messages":[
 {"ruleId":"no-unused-vars","severity":2,"message":"'x' is unused.","line":1,"column":7},
 {"ruleId":null,"severity":1,"message":"Odd","line":2,"column":1}]},
 {"filePath":"ROOT/src/b.ts","messages":[]}]
"#;
        let all = parsed(Parser::EslintJson, out, "");
        assert_eq!(all.len(), 2, "{all:?}");
        assert_eq!(all[0].file.as_deref(), Some("src/a.ts"));
        assert_eq!(all[0].code.as_deref(), Some("no-unused-vars"));
        assert_eq!(all[1].severity, Severity::Warning);
        assert!(parsed(Parser::EslintJson, &out[..60], "").is_empty());
    }
}
