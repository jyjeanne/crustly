//! Edit File Tool
//!
//! Intelligently modify portions of files (find/replace, line-based edits).

use super::error::{validate_file_path, Result, ToolError};
use super::file_change::FileChange;
use super::file_read_cache::{FileFingerprint, ReadGate};
use super::r#trait::{Tool, ToolCapability, ToolExecutionContext, ToolResult};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::fs;

/// Edit file tool
pub struct EditTool;

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "operation")]
enum EditOperation {
    /// Replace old_text with new_text. Accepts `old_string`/`new_string` as
    /// aliases - the field names sent by Claude Code's and qwen-code's edit
    /// tools - so a model trained on either can drive this operation
    /// without knowing Crustly's names for the same fields.
    #[serde(rename = "replace")]
    Replace {
        #[serde(alias = "old_string")]
        old_text: String,
        #[serde(alias = "new_string")]
        new_text: String,
        /// Replace every occurrence of `old_text`. When false (default),
        /// `old_text` must match exactly once in the file - matching
        /// Claude Code's and qwen-code's edit tool semantics, which
        /// require enough surrounding context to make the match unique
        /// rather than silently rewriting every occurrence.
        #[serde(default)]
        replace_all: bool,
    },

    /// Replace text at specific line range
    #[serde(rename = "replace_lines")]
    ReplaceLines {
        start_line: usize,
        end_line: usize,
        new_text: String,
    },

    /// Insert text at specific line
    #[serde(rename = "insert_line")]
    InsertLine { line: usize, text: String },

    /// Delete lines
    #[serde(rename = "delete_lines")]
    DeleteLines { start_line: usize, end_line: usize },

    /// Regex replace
    #[serde(rename = "regex_replace")]
    RegexReplace {
        pattern: String,
        replacement: String,
    },
}

#[derive(Debug, Deserialize, Serialize)]
struct EditInput {
    /// Path to the file to edit. Accepts `file_path` as an alias - the
    /// field name sent by Claude Code's and qwen-code's edit tools.
    #[serde(alias = "file_path")]
    path: String,

    /// Edit operation to perform
    #[serde(flatten)]
    operation: EditOperation,

    /// Create backup before editing
    #[serde(default = "default_true")]
    create_backup: bool,
}

fn default_true() -> bool {
    true
}

/// Normalize model-provided input into the shape `EditInput` expects.
///
/// Every reference coding agent's edit tool (Claude Code, qwen-code) sends a
/// flat `{file_path, old_string, new_string, replace_all?}` payload with no
/// operation discriminator. `EditInput`'s internally-tagged `operation` enum
/// requires that discriminator to be present in the JSON to deserialize at
/// all, so without this step a model trained on either agent would fail to
/// call this tool. When `operation` is absent but `old_string`/`old_text` is
/// present, inject `"operation": "replace"` so the common case works
/// without the caller needing to know about Crustly's multi-operation
/// format.
fn normalize_input(mut input: Value) -> Value {
    if let Some(obj) = input.as_object_mut() {
        if !obj.contains_key("operation")
            && (obj.contains_key("old_string") || obj.contains_key("old_text"))
        {
            obj.insert(
                "operation".to_string(),
                Value::String("replace".to_string()),
            );
        }
    }
    input
}

#[async_trait]
impl Tool for EditTool {
    fn name(&self) -> &str {
        "edit_file"
    }

    fn description(&self) -> &str {
        "Edit a file intelligently using various operations: replace text, replace lines, insert lines, delete lines, or regex replace. \
         For a simple text replacement, `file_path`/`old_string`/`new_string` (with optional `replace_all`) may be sent with no \
         `operation` field - it defaults to 'replace'. `old_string` must match exactly once in the file unless `replace_all` is true. \
         You must read the file with read_file at least once in this session before editing it."
    }

    fn input_schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Path to the file to edit (alias: file_path)"
                },
                "file_path": {
                    "type": "string",
                    "description": "Alias of 'path'."
                },
                "operation": {
                    "type": "string",
                    "description": "Type of edit operation. Optional: defaults to 'replace' when old_string/old_text is present.",
                    "enum": ["replace", "replace_lines", "insert_line", "delete_lines", "regex_replace"]
                },
                "old_text": {
                    "type": "string",
                    "description": "Text to find and replace (for 'replace' operation). Alias: old_string."
                },
                "new_text": {
                    "type": "string",
                    "description": "Replacement text (for 'replace' and 'replace_lines' operations). Alias: new_string."
                },
                "old_string": {
                    "type": "string",
                    "description": "Alias of 'old_text', for the 'replace' operation."
                },
                "new_string": {
                    "type": "string",
                    "description": "Alias of 'new_text', for the 'replace' operation."
                },
                "replace_all": {
                    "type": "boolean",
                    "description": "For the 'replace' operation: replace every occurrence of old_text/old_string. Defaults to false, which requires old_text/old_string to match exactly once."
                },
                "start_line": {
                    "type": "integer",
                    "description": "Starting line number (0-indexed, for line operations)",
                    "minimum": 0
                },
                "end_line": {
                    "type": "integer",
                    "description": "Ending line number (0-indexed, inclusive, for line operations)",
                    "minimum": 0
                },
                "line": {
                    "type": "integer",
                    "description": "Line number to insert at (0-indexed, for 'insert_line')",
                    "minimum": 0
                },
                "text": {
                    "type": "string",
                    "description": "Text to insert (for 'insert_line')"
                },
                "pattern": {
                    "type": "string",
                    "description": "Regex pattern to match (for 'regex_replace')"
                },
                "replacement": {
                    "type": "string",
                    "description": "Replacement text (for 'regex_replace')"
                },
                "create_backup": {
                    "type": "boolean",
                    "description": "Create backup file before editing (default: true)",
                    "default": true
                }
            },
            "required": ["path"]
        })
    }

    fn capabilities(&self) -> Vec<ToolCapability> {
        vec![
            ToolCapability::ReadFiles,
            ToolCapability::WriteFiles,
            ToolCapability::SystemModification,
        ]
    }

    fn requires_approval(&self) -> bool {
        true // Editing files requires approval
    }

    fn validate_input(&self, input: &Value) -> Result<()> {
        let _: EditInput = serde_json::from_value(normalize_input(input.clone()))
            .map_err(|e| ToolError::InvalidInput(format!("Invalid input: {}", e)))?;
        Ok(())
    }

    async fn execute(&self, input: Value, context: &ToolExecutionContext) -> Result<ToolResult> {
        // Check if in read-only mode (Plan mode)
        if context.read_only_mode {
            return Ok(ToolResult::error(
                "Edit operations are not allowed in Plan mode. \
                 Please approve the plan (y on the Plan screen) to edit files."
                    .to_string(),
            ));
        }

        let input: EditInput = serde_json::from_value(normalize_input(input))?;

        // Enforce project boundary (T056)
        if let Err(reason) =
            crate::llm::tools::sandbox::check_path(&input.path, &context.working_directory)
        {
            return Ok(ToolResult::error(reason));
        }

        // Validate path: safety check, existence, and file type
        let path = match validate_file_path(&input.path, &context.working_directory) {
            Ok(p) => p,
            Err(msg) => return Ok(ToolResult::error(msg)),
        };

        // Prior-read enforcement (matches Claude Code's/qwen-code's edit
        // tools): reject blindly editing a file this session never read,
        // or one that changed on disk since it was last read.
        let metadata_before = fs::metadata(&path).await.map_err(ToolError::Io)?;
        match context
            .file_read_cache
            .check(&path, FileFingerprint::of(&metadata_before))
        {
            ReadGate::NeverRead => {
                return Ok(ToolResult::error(format!(
                    "You must read '{}' with read_file before editing it.",
                    path.display()
                )));
            }
            ReadGate::Stale => {
                return Ok(ToolResult::error(format!(
                    "'{}' has changed on disk since it was last read. Re-read it with \
                     read_file before editing.",
                    path.display()
                )));
            }
            ReadGate::Ok => {}
        }

        // Read file content
        let content = fs::read_to_string(&path).await.map_err(ToolError::Io)?;

        let (new_content, adjustment) = match apply(input.operation, &content)? {
            Ok(edited) => edited,
            Err(refusal) => return Ok(ToolResult::error(refusal)),
        };

        // Create backup if requested: only now, so an edit that is refused
        // above leaves no backup behind.
        if input.create_backup {
            let backup_path = path.with_extension(format!(
                "{}.backup",
                path.extension().and_then(|s| s.to_str()).unwrap_or("txt")
            ));
            fs::write(&backup_path, &content)
                .await
                .map_err(ToolError::Io)?;
        }

        // Write modified content
        fs::write(&path, &new_content)
            .await
            .map_err(ToolError::Io)?;

        // Seed the cache with the post-edit fingerprint so a follow-up edit
        // in the same session doesn't need an intervening re-read.
        let metadata_after = fs::metadata(&path).await.map_err(ToolError::Io)?;
        context
            .file_read_cache
            .record_edit(&path, FileFingerprint::of(&metadata_after));

        let lines_before = content.lines().count();
        let lines_after = new_content.lines().count();

        let mut message = format!(
            "Successfully edited {}. Lines: {} → {}",
            path.display(),
            lines_before,
            lines_after
        );
        if let Some(note) = adjustment {
            message.push('\n');
            message.push_str(&note);
        }
        let change = FileChange::between(&path, &content, &new_content);
        Ok(ToolResult::success(message).with_changes(vec![change]))
    }
}

/// The text of a file after an edit, and a note for the model when the edit
/// was adjusted; or why the edit is refused.
type Edited = std::result::Result<(String, Option<String>), String>;

/// Apply `operation` to `content`, the text of the file.
fn apply(operation: EditOperation, content: &str) -> Result<Edited> {
    let mut adjustment: Option<String> = None;
    let new_content = match operation {
        EditOperation::Replace {
            old_text,
            mut new_text,
            replace_all,
        } => {
            let occurrences = content.matches(&old_text).count();
            if occurrences == 0 {
                return Ok(Err(format!("Text not found in file: '{}'", old_text)));
            }
            if occurrences > 1 && !replace_all {
                return Ok(Err(format!(
                    "Text '{}' appears {} times in the file - the match must be unique. \
                         Include more surrounding context to narrow it to one occurrence, or \
                         set replace_all to true to replace every occurrence.",
                    old_text, occurrences
                )));
            }
            // new_string repeating the lines beside old_string: with one
            // match, the repeated lines are dropped from new_string, which
            // gives the file the model meant to write; with several, the
            // edit is refused, as the lines beside each match differ.
            if occurrences == 1 {
                let start = content.find(&old_text).unwrap_or_default();
                if let Some(repeat) = repeated_neighbour(content, start, &old_text, &new_text) {
                    new_text = repeat.trimmed(&new_text);
                    adjustment = Some(repeat.note());
                }
            } else {
                for (start, _) in content.match_indices(&old_text) {
                    if let Some(repeat) = repeated_neighbour(content, start, &old_text, &new_text) {
                        return Ok(Err(repeat.refusal()));
                    }
                }
            }
            content.replace(&old_text, &new_text)
        }

        EditOperation::ReplaceLines {
            start_line,
            end_line,
            new_text,
        } => {
            let lines: Vec<&str> = content.lines().collect();
            if start_line >= lines.len() || end_line >= lines.len() {
                return Ok(Err(format!(
                    "Line range {}-{} out of bounds (file has {} lines)",
                    start_line,
                    end_line,
                    lines.len()
                )));
            }
            if start_line > end_line {
                return Ok(Err("start_line must be <= end_line".to_string()));
            }

            let mut new_lines = Vec::new();
            new_lines.extend_from_slice(&lines[..start_line]);
            new_lines.push(&new_text);
            if end_line + 1 < lines.len() {
                new_lines.extend_from_slice(&lines[end_line + 1..]);
            }
            new_lines.join("\n")
        }

        EditOperation::InsertLine { line, text } => {
            let lines: Vec<&str> = content.lines().collect();
            if line > lines.len() {
                return Ok(Err(format!(
                    "Line {} out of bounds (file has {} lines)",
                    line,
                    lines.len()
                )));
            }

            let mut new_lines = Vec::new();
            new_lines.extend_from_slice(&lines[..line]);
            new_lines.push(&text);
            new_lines.extend_from_slice(&lines[line..]);
            new_lines.join("\n")
        }

        EditOperation::DeleteLines {
            start_line,
            end_line,
        } => {
            let lines: Vec<&str> = content.lines().collect();
            if start_line >= lines.len() || end_line >= lines.len() {
                return Ok(Err(format!(
                    "Line range {}-{} out of bounds (file has {} lines)",
                    start_line,
                    end_line,
                    lines.len()
                )));
            }
            if start_line > end_line {
                return Ok(Err("start_line must be <= end_line".to_string()));
            }

            let mut new_lines = Vec::new();
            new_lines.extend_from_slice(&lines[..start_line]);
            if end_line + 1 < lines.len() {
                new_lines.extend_from_slice(&lines[end_line + 1..]);
            }
            new_lines.join("\n")
        }

        EditOperation::RegexReplace {
            pattern,
            replacement,
        } => {
            let regex = regex::Regex::new(&pattern)
                .map_err(|e| ToolError::InvalidInput(format!("Invalid regex: {}", e)))?;

            if !regex.is_match(content) {
                return Ok(Err(format!("Pattern not found in file: '{}'", pattern)));
            }

            regex.replace_all(content, replacement.as_str()).to_string()
        }
    };
    Ok(Ok((new_content, adjustment)))
}

/// What `content` becomes with the edit `input` asks for; `None` when the
/// edit would be refused.
pub(crate) fn preview(input: &Value, content: &str) -> Option<String> {
    let input: EditInput = serde_json::from_value(normalize_input(input.clone())).ok()?;
    let (new_content, _) = apply(input.operation, content).ok()?.ok()?;
    Some(new_content)
}

/// A repeated line counts only with at least this many non-space characters,
/// so a repeated `}`, `end` or blank line is not mistaken for a duplication.
const MIN_REPEATED_CHARS: usize = 8;

/// At most this many repeated lines are quoted back to the model.
const MAX_QUOTED_LINES: usize = 12;

/// Text a `replace` would leave twice in the file. With one match it is
/// dropped from `new_text` (see [`RepeatedNeighbour::trimmed`]); with several
/// the edit is refused.
#[derive(Debug, PartialEq, Eq)]
struct RepeatedNeighbour {
    /// The text that would appear twice.
    text: String,
    /// Whether it follows the match (`new_text` ends with it) rather than
    /// preceding it (`new_text` starts with it).
    follows: bool,
}

impl RepeatedNeighbour {
    /// `new_text` without the repeated lines: the text the model meant to
    /// put in place of `old_text`.
    fn trimmed(&self, new_text: &str) -> String {
        if self.follows {
            new_text[..new_text.len() - self.text.len()].to_string()
        } else {
            new_text[self.text.len()..].to_string()
        }
    }

    /// Said with the result when the repeated lines were dropped.
    fn note(&self) -> String {
        let count = self.text.trim_matches('\n').lines().count();
        let (side, end) = if self.follows {
            ("follow", "ended")
        } else {
            ("precede", "started")
        };
        format!(
            "Note: new_string {end} with {count} line(s) that already {side} old_string in the \
             file; they were kept once instead of being added a second time. Read the file back \
             to check the result."
        )
    }

    /// The tool error for the model, when the lines cannot simply be dropped
    /// (`replace_all` over several matches): what would repeat, and how to
    /// fix the call.
    fn refusal(&self) -> String {
        let lines: Vec<&str> = self.text.trim_matches('\n').lines().collect();
        let mut quoted = lines
            .iter()
            .take(MAX_QUOTED_LINES)
            .copied()
            .collect::<Vec<_>>()
            .join("\n");
        if lines.len() > MAX_QUOTED_LINES {
            quoted.push_str(&format!(
                "\n... ({} more lines)",
                lines.len() - MAX_QUOTED_LINES
            ));
        }
        let (side, end, fix) = if self.follows {
            ("follow", "ends", "end")
        } else {
            ("precede", "starts", "start")
        };
        format!(
            "Edit refused, the file was not changed: it would leave these lines twice in the \
             file:\n{quoted}\nnew_string {end} with lines that already {side} old_string in the \
             file, because old_string covers only part of what new_string rewrites. Remove those \
             lines from the {fix} of new_string, or extend old_string to include them."
        )
    }
}

/// Whether replacing `old_text`, found at byte `start` of `content`, by
/// `new_text` would repeat a neighbouring line: the end of `new_text` equal
/// to the text right after the match, or its start equal to the text right
/// before it. Small models write a whole block into `new_string` while
/// `old_string` covers only the lines they meant to change (gemma4:e2b
/// rewrote `greet` and, with it, the `farewell` function below it, which
/// then appeared twice). Only overlaps made of whole lines are considered,
/// and only those holding a line with at least `MIN_REPEATED_CHARS`
/// non-space characters.
fn repeated_neighbour(
    content: &str,
    start: usize,
    old_text: &str,
    new_text: &str,
) -> Option<RepeatedNeighbour> {
    let before = &content[..start];
    let after = &content[start + old_text.len()..];
    let meaningful = |text: &str| {
        text.lines()
            .any(|line| line.chars().filter(|c| !c.is_whitespace()).count() >= MIN_REPEATED_CHARS)
    };

    // The longest head of `after`, ending at a line end, that `new_text`
    // ends with.
    let follows = after
        .char_indices()
        .map(|(i, c)| i + c.len_utf8())
        .take_while(|&k| k <= new_text.len())
        .filter(|&k| after[..k].ends_with('\n') || k == after.len() || after[k..].starts_with('\n'))
        .filter(|&k| new_text.ends_with(&after[..k]))
        .max()
        .map(|k| &after[..k]);
    if let Some(text) = follows.filter(|t| meaningful(t)) {
        return Some(RepeatedNeighbour {
            text: text.to_string(),
            follows: true,
        });
    }

    // The longest tail of `before`, starting at a line start, that
    // `new_text` starts with.
    let precedes = before
        .char_indices()
        .map(|(i, _)| i)
        .filter(|&i| before.len() - i <= new_text.len())
        .filter(|&i| i == 0 || before[..i].ends_with('\n'))
        .filter(|&i| new_text.starts_with(&before[i..]))
        .map(|i| &before[i..])
        .max_by_key(|text| text.len());
    precedes
        .filter(|t| meaningful(t))
        .map(|text| RepeatedNeighbour {
            text: text.to_string(),
            follows: false,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    const GREET: &str = "def greet(name):\n    return \"Hello \" + name\n\n\ndef farewell(name):\n    return \"Bye \" + name\n";

    /// The gemma4:e2b edit: old_string covers `greet`, new_string rewrites
    /// `greet` and repeats `farewell`, which already follows it.
    #[test]
    fn a_replacement_that_repeats_the_following_lines_is_caught() {
        let old = "def greet(name):\n    return \"Hello \" + name";
        let new = "def greet(name):\n    return f\"Hello, {name}!\"\n\n\ndef farewell(name):\n    return \"Bye \" + name\n";
        let start = GREET.find(old).unwrap();
        let repeat = repeated_neighbour(GREET, start, old, new).expect("caught");
        assert!(repeat.follows);
        assert!(repeat.text.contains("def farewell(name):"));
        assert_eq!(
            repeat.trimmed(new),
            "def greet(name):\n    return f\"Hello, {name}!\""
        );
        let message = repeat.refusal();
        assert!(message.contains("the file was not changed"), "{message}");
        assert!(message.contains("def farewell(name):"), "{message}");
        assert!(
            message.contains("Remove those lines from the end of new_string"),
            "{message}"
        );
    }

    #[test]
    fn a_replacement_that_repeats_the_preceding_lines_is_caught() {
        let old = "def farewell(name):\n    return \"Bye \" + name\n";
        let new = "def greet(name):\n    return \"Hello \" + name\n\n\ndef farewell(name):\n    return f\"Bye, {name}!\"\n";
        let start = GREET.find(old).unwrap();
        let repeat = repeated_neighbour(GREET, start, old, new).expect("caught");
        assert!(!repeat.follows);
        assert!(repeat.text.contains("def greet(name):"));
        assert_eq!(
            repeat.trimmed(new),
            "def farewell(name):\n    return f\"Bye, {name}!\"\n"
        );
        assert!(repeat.refusal().contains("from the start of new_string"));
    }

    #[test]
    fn ordinary_replacements_are_left_alone() {
        // The correct gemma4 edit.
        let old = "    return \"Hello \" + name";
        let start = GREET.find(old).unwrap();
        assert_eq!(
            repeated_neighbour(GREET, start, old, "    return f\"Hello, {name}!\""),
            None
        );
        // A repeated closing brace or blank line is not a duplication.
        let rust = "fn a() {\n    one();\n}\n}\n";
        let old = "    one();\n}\n";
        let start = rust.find(old).unwrap();
        assert_eq!(
            repeated_neighbour(rust, start, old, "    two();\n}\n}\n"),
            None
        );
        // new_string ending like the next line only part-way is not either.
        let text = "let total = sum(values);\nlet average = total / count;\n";
        let old = "let total = sum(values);\n";
        assert_eq!(
            repeated_neighbour(
                text,
                0,
                old,
                "let total = values.iter().sum();\nlet average"
            ),
            None
        );
    }
    use uuid::Uuid;

    fn context(temp_dir: &TempDir) -> ToolExecutionContext {
        ToolExecutionContext::new(Uuid::new_v4())
            .with_working_directory(temp_dir.path().to_path_buf())
    }

    /// A context whose file-read cache already has `relative_path` recorded
    /// against its current on-disk fingerprint, simulating "the model read
    /// this file earlier in the session." Most of edit_file's own tests
    /// exist to exercise the edit logic itself, not prior-read enforcement,
    /// so they use this rather than tripping over the gate incidentally.
    async fn seeded_context(temp_dir: &TempDir, relative_path: &str) -> ToolExecutionContext {
        let ctx = context(temp_dir);
        let full_path = temp_dir.path().join(relative_path);
        let metadata = fs::metadata(&full_path).await.unwrap();
        ctx.file_read_cache
            .record(&full_path, FileFingerprint::of(&metadata));
        ctx
    }

    #[tokio::test]
    async fn test_replace_with_explicit_operation_still_works() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.txt");
        fs::write(&file_path, "hello world").await.unwrap();

        let tool = EditTool;
        let input = serde_json::json!({
            "path": "test.txt",
            "operation": "replace",
            "old_text": "world",
            "new_text": "there",
            "create_backup": false
        });

        let result = tool
            .execute(input, &seeded_context(&temp_dir, "test.txt").await)
            .await
            .unwrap();
        assert!(result.success, "{:?}", result.error);
        assert_eq!(fs::read_to_string(&file_path).await.unwrap(), "hello there");
    }

    /// Regression: Claude Code's and qwen-code's edit tools send
    /// `file_path`/`old_string`/`new_string` with no `operation` field at
    /// all. Before the alias/normalization fix, this payload would fail to
    /// deserialize entirely (missing tag) - a model trained on either agent
    /// could not call this tool.
    #[tokio::test]
    async fn test_qwen_code_and_claude_code_style_payload_works_with_no_operation_field() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.txt");
        fs::write(&file_path, "hello world").await.unwrap();

        let tool = EditTool;
        let input = serde_json::json!({
            "file_path": "test.txt",
            "old_string": "world",
            "new_string": "there"
        });

        let result = tool
            .execute(input, &seeded_context(&temp_dir, "test.txt").await)
            .await
            .unwrap();
        assert!(result.success, "{:?}", result.error);
        assert_eq!(fs::read_to_string(&file_path).await.unwrap(), "hello there");
    }

    /// Regression: a non-unique `old_string` with `replace_all` unset (or
    /// explicitly false) must be rejected rather than silently rewriting
    /// every occurrence - the old default behavior could corrupt unrelated
    /// code that happened to share the matched text.
    #[tokio::test]
    async fn test_replace_rejects_non_unique_match_by_default() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.txt");
        fs::write(&file_path, "foo\nfoo\nfoo\n").await.unwrap();

        let tool = EditTool;
        let input = serde_json::json!({
            "file_path": "test.txt",
            "old_string": "foo",
            "new_string": "bar"
        });

        let result = tool
            .execute(input, &seeded_context(&temp_dir, "test.txt").await)
            .await
            .unwrap();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("3 times"));
        // File must be untouched.
        assert_eq!(
            fs::read_to_string(&file_path).await.unwrap(),
            "foo\nfoo\nfoo\n"
        );
    }

    #[tokio::test]
    async fn test_replace_all_true_replaces_every_occurrence() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.txt");
        fs::write(&file_path, "foo\nfoo\nfoo\n").await.unwrap();

        let tool = EditTool;
        let input = serde_json::json!({
            "file_path": "test.txt",
            "old_string": "foo",
            "new_string": "bar",
            "replace_all": true
        });

        let result = tool
            .execute(input, &seeded_context(&temp_dir, "test.txt").await)
            .await
            .unwrap();
        assert!(result.success, "{:?}", result.error);
        assert_eq!(
            fs::read_to_string(&file_path).await.unwrap(),
            "bar\nbar\nbar\n"
        );
    }

    #[tokio::test]
    async fn test_replace_missing_text_errors() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.txt");
        fs::write(&file_path, "hello world").await.unwrap();

        let tool = EditTool;
        let input = serde_json::json!({
            "file_path": "test.txt",
            "old_string": "not present",
            "new_string": "x"
        });

        let result = tool
            .execute(input, &seeded_context(&temp_dir, "test.txt").await)
            .await
            .unwrap();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("not found"));
    }

    /// Non-replace operations must still require an explicit `operation`
    /// field - normalization only injects the default for the replace
    /// shape, so a line-based edit without `operation` is a genuine error.
    #[tokio::test]
    async fn test_line_operation_without_operation_field_is_rejected() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.txt");
        fs::write(&file_path, "one\ntwo\nthree\n").await.unwrap();

        let tool = EditTool;
        let input = serde_json::json!({
            "file_path": "test.txt",
            "start_line": 0,
            "end_line": 0,
            "new_text": "ONE"
        });

        assert!(tool.validate_input(&input).is_err());
    }

    #[tokio::test]
    async fn test_replace_lines_still_works() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.txt");
        fs::write(&file_path, "one\ntwo\nthree\n").await.unwrap();

        let tool = EditTool;
        let input = serde_json::json!({
            "path": "test.txt",
            "operation": "replace_lines",
            "start_line": 1,
            "end_line": 1,
            "new_text": "TWO",
            "create_backup": false
        });

        let result = tool
            .execute(input, &seeded_context(&temp_dir, "test.txt").await)
            .await
            .unwrap();
        assert!(result.success, "{:?}", result.error);
        assert_eq!(
            fs::read_to_string(&file_path).await.unwrap(),
            "one\nTWO\nthree"
        );
    }

    #[test]
    fn test_validate_input_accepts_file_path_alias() {
        let tool = EditTool;
        let input = serde_json::json!({
            "file_path": "test.txt",
            "old_string": "a",
            "new_string": "b"
        });
        assert!(tool.validate_input(&input).is_ok());
    }

    /// Regression: matches Claude Code's/qwen-code's edit tools - a file
    /// this session has never read must not be blindly editable.
    #[tokio::test]
    async fn test_edit_rejects_a_file_never_read_this_session() {
        let temp_dir = TempDir::new().unwrap();
        fs::write(temp_dir.path().join("test.txt"), "hello world")
            .await
            .unwrap();

        let tool = EditTool;
        let input = serde_json::json!({
            "file_path": "test.txt",
            "old_string": "world",
            "new_string": "there"
        });

        let result = tool.execute(input, &context(&temp_dir)).await.unwrap();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("must read"));
    }

    /// Regression: a file read earlier, then changed on disk by something
    /// else (another process, a human, a build step) before the edit
    /// arrives, must not be silently overwritten with stale assumptions.
    #[tokio::test]
    async fn test_edit_rejects_a_file_changed_since_it_was_read() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.txt");
        fs::write(&file_path, "hello world").await.unwrap();

        let ctx = seeded_context(&temp_dir, "test.txt").await;

        // The file changes on disk after the recorded read.
        fs::write(&file_path, "hello world, extended")
            .await
            .unwrap();

        let tool = EditTool;
        let input = serde_json::json!({
            "file_path": "test.txt",
            "old_string": "world",
            "new_string": "there"
        });

        let result = tool.execute(input, &ctx).await.unwrap();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("changed on disk"));
        // Must not have touched the file.
        assert_eq!(
            fs::read_to_string(&file_path).await.unwrap(),
            "hello world, extended"
        );
    }

    /// End-to-end: an actual read_file call (not a hand-seeded cache)
    /// clears enforcement for a subsequent edit_file call sharing the same
    /// context - proving the two tools' cache usage actually interoperate.
    /// The duplicating edit gemma4:e2b sent, as it sent it (`new_text` with
    /// `old_string`): `farewell` is kept once, which is the file it meant to
    /// write, and the result says so.
    #[tokio::test]
    async fn an_edit_that_repeats_a_neighbour_keeps_it_once() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("greet.py");
        fs::write(&file_path, GREET).await.unwrap();

        let result = EditTool
            .execute(
                serde_json::json!({
                    "path": "greet.py",
                    "old_string": "def greet(name):\n    return \"Hello \" + name",
                    "new_text": "def greet(name):\n    return f\"Hello, {name}!\"\n\n\ndef farewell(name):\n    return \"Bye \" + name\n",
                    "create_backup": false
                }),
                &seeded_context(&temp_dir, "greet.py").await,
            )
            .await
            .unwrap();

        assert!(result.success, "{:?}", result.error);
        assert_eq!(
            fs::read_to_string(&file_path).await.unwrap(),
            "def greet(name):\n    return f\"Hello, {name}!\"\n\n\ndef farewell(name):\n    return \"Bye \" + name\n"
        );
        assert!(result.output.contains("kept once"), "{}", result.output);
    }

    /// With `replace_all` over several matches the repeated lines differ per
    /// match, so the edit is refused and the file left as it was, with no
    /// backup behind.
    #[tokio::test]
    async fn a_replace_all_that_would_repeat_a_neighbour_is_refused() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("pairs.py");
        let text = "x = 1\nprint_value(x)\n\nx = 1\nprint_value(x)\n";
        fs::write(&file_path, text).await.unwrap();

        let result = EditTool
            .execute(
                serde_json::json!({
                    "path": "pairs.py",
                    "old_string": "x = 1\n",
                    "new_string": "x = 2\nprint_value(x)\n",
                    "replace_all": true
                }),
                &seeded_context(&temp_dir, "pairs.py").await,
            )
            .await
            .unwrap();

        assert!(!result.success);
        let message = result.error.unwrap_or_default();
        assert!(message.contains("print_value(x)"), "{message}");
        assert_eq!(fs::read_to_string(&file_path).await.unwrap(), text);
        assert!(!temp_dir.path().join("pairs.py.backup").exists());
    }

    #[tokio::test]
    async fn test_read_file_then_edit_file_succeeds() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.txt");
        fs::write(&file_path, "hello world").await.unwrap();
        let ctx = context(&temp_dir);

        let read_result = crate::llm::tools::read::ReadTool
            .execute(serde_json::json!({ "path": "test.txt" }), &ctx)
            .await
            .unwrap();
        assert!(read_result.success);

        let edit_result = EditTool
            .execute(
                serde_json::json!({
                    "file_path": "test.txt",
                    "old_string": "world",
                    "new_string": "there"
                }),
                &ctx,
            )
            .await
            .unwrap();
        assert!(edit_result.success, "{:?}", edit_result.error);
        assert_eq!(fs::read_to_string(&file_path).await.unwrap(), "hello there");
    }

    /// A second edit in the same session, on the same file, must not need
    /// an intervening re-read - the first edit's own post-write record
    /// clears the gate for the next one (matches qwen-code's recordWrite
    /// note: the model authored those bytes, so it has "seen" them).
    #[tokio::test]
    async fn test_consecutive_edits_do_not_require_a_re_read_between_them() {
        let temp_dir = TempDir::new().unwrap();
        let file_path = temp_dir.path().join("test.txt");
        fs::write(&file_path, "one two three").await.unwrap();
        let ctx = seeded_context(&temp_dir, "test.txt").await;

        let first = EditTool
            .execute(
                serde_json::json!({
                    "file_path": "test.txt",
                    "old_string": "one",
                    "new_string": "ONE"
                }),
                &ctx,
            )
            .await
            .unwrap();
        assert!(first.success, "{:?}", first.error);

        // No re-read in between.
        let second = EditTool
            .execute(
                serde_json::json!({
                    "file_path": "test.txt",
                    "old_string": "two",
                    "new_string": "TWO"
                }),
                &ctx,
            )
            .await
            .unwrap();
        assert!(second.success, "{:?}", second.error);
        assert_eq!(
            fs::read_to_string(&file_path).await.unwrap(),
            "ONE TWO three"
        );
    }
}
