//! List Directory Tool
//!
//! List contents of directories for exploration.

use super::error::{Result, ToolError};
use super::r#trait::{Tool, ToolCapability, ToolExecutionContext, ToolResult};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use tokio::fs;

/// Levels below `path` a recursive listing descends by default.
const DEFAULT_MAX_DEPTH: usize = 3;
/// Most levels a recursive listing may descend, whatever `max_depth` asks.
/// Without a limit, `recursive` on a project with `node_modules` or
/// `target` returns a listing far larger than any context window.
const MAX_DEPTH_LIMIT: usize = 10;

/// Most entries one listing returns. A single directory can hold thousands
/// of files (a build cache, a dataset), and each line costs context.
const MAX_ENTRIES: usize = 500;

/// What a recursive walk has done so far, across directories.
#[derive(Default)]
struct Walk {
    /// Entries written to the output.
    listed: usize,
    /// Directories left unexpanded at the depth limit.
    cut_off: usize,
    /// The walk stopped at `MAX_ENTRIES`.
    full: bool,
}

/// List directory tool
pub struct LsTool;

#[derive(Debug, Deserialize, Serialize)]
struct LsInput {
    /// Path to list (defaults to current working directory)
    #[serde(default)]
    path: Option<String>,

    /// Show hidden files (starting with .)
    #[serde(default)]
    show_hidden: bool,

    /// Show detailed information (size, modified time)
    #[serde(default)]
    detailed: bool,

    /// Recursive listing
    #[serde(default)]
    recursive: bool,

    /// Levels of subdirectories a recursive listing descends (default 3,
    /// at most 10).
    #[serde(default)]
    max_depth: Option<usize>,
}

impl LsInput {
    /// The depth limit in effect: 1 lists only `path`'s own entries.
    fn depth_limit(&self) -> usize {
        self.max_depth
            .unwrap_or(DEFAULT_MAX_DEPTH)
            .clamp(1, MAX_DEPTH_LIMIT)
    }
}

#[async_trait]
impl Tool for LsTool {
    fn name(&self) -> &str {
        "ls"
    }

    fn description(&self) -> &str {
        "List contents of a directory. Shows files and subdirectories with optional details. \
         Returns at most 500 entries; list a subdirectory for more."
    }

    fn input_schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "Directory path to list (defaults to current working directory)"
                },
                "show_hidden": {
                    "type": "boolean",
                    "description": "Include hidden files (starting with .)",
                    "default": false
                },
                "detailed": {
                    "type": "boolean",
                    "description": "Show detailed information (size, modified time)",
                    "default": false
                },
                "recursive": {
                    "type": "boolean",
                    "description": "List subdirectories recursively",
                    "default": false
                },
                "max_depth": {
                    "type": "integer",
                    "description": "With recursive: levels to descend (default 3, at most 10)",
                    "minimum": 1,
                    "maximum": 10
                }
            }
        })
    }

    fn capabilities(&self) -> Vec<ToolCapability> {
        vec![ToolCapability::ReadFiles]
    }

    fn is_read_only(&self, _input: &Value) -> bool {
        true
    }

    fn requires_approval(&self) -> bool {
        false // Listing directories is safe
    }

    fn validate_input(&self, input: &Value) -> Result<()> {
        let _: LsInput = serde_json::from_value(input.clone())
            .map_err(|e| ToolError::InvalidInput(format!("Invalid input: {}", e)))?;
        Ok(())
    }

    async fn execute(&self, input: Value, context: &ToolExecutionContext) -> Result<ToolResult> {
        let input: LsInput = serde_json::from_value(input)?;

        // Enforce project boundary on explicit path (T056)
        if let Some(ref p) = input.path {
            if let Err(reason) =
                crate::llm::tools::sandbox::check_path(p, &context.working_directory)
            {
                return Ok(ToolResult::error(reason));
            }
        }

        // Resolve path
        let path = if let Some(ref p) = input.path {
            if PathBuf::from(p).is_absolute() {
                PathBuf::from(p)
            } else {
                context.working_directory.join(p)
            }
        } else {
            context.working_directory.clone()
        };

        // Check if path exists
        if !path.exists() {
            return Ok(ToolResult::error(format!(
                "Path does not exist: {}",
                path.display()
            )));
        }

        // Check if it's a directory
        if !path.is_dir() {
            return Ok(ToolResult::error(format!(
                "Path is not a directory: {}",
                path.display()
            )));
        }

        let mut output = String::new();

        if input.recursive {
            let mut walk = Walk::default();
            Self::list_recursive(&path, &input, &mut output, 0, &mut walk).await?;
            if walk.full {
                output.push_str(&format!(
                    "\n(listing stopped after {MAX_ENTRIES} entries; list a subdirectory \
                     or lower max_depth)\n"
                ));
            }
            // Raising max_depth cannot help a walk already stopped at the
            // entry limit: the "…" marks still show which directories were
            // not expanded, but advice to raise it would contradict the
            // advice above.
            if walk.cut_off > 0 && !walk.full {
                let what = if walk.cut_off == 1 {
                    "1 directory".to_string()
                } else {
                    format!("{} directories", walk.cut_off)
                };
                output.push_str(&format!(
                    "\n({what} below depth {} not listed; list one of them \
                     or raise max_depth, at most {MAX_DEPTH_LIMIT})\n",
                    input.depth_limit()
                ));
            }
        } else {
            self.list_directory(&path, &input, &mut output).await?;
        }

        Ok(ToolResult::success(output))
    }
}

impl LsTool {
    async fn list_directory(
        &self,
        path: &Path,
        input: &LsInput,
        output: &mut String,
    ) -> Result<()> {
        let mut read_dir = fs::read_dir(path).await.map_err(ToolError::Io)?;

        let mut entries = Vec::new();
        while let Some(entry) = read_dir.next_entry().await.map_err(ToolError::Io)? {
            entries.push(entry);
        }

        // Sort entries
        entries.sort_by_key(|entry| entry.file_name().into_string().unwrap_or_default());

        let mut dirs = Vec::new();
        let mut files = Vec::new();

        for entry in entries {
            let file_name = entry.file_name().into_string().unwrap_or_default();

            // Skip hidden files if not requested
            if !input.show_hidden && file_name.starts_with('.') {
                continue;
            }

            let metadata = entry.metadata().await.map_err(ToolError::Io)?;
            let is_dir = metadata.is_dir();

            let entry_info = if input.detailed {
                let size = metadata.len();
                let modified = metadata
                    .modified()
                    .ok()
                    .and_then(|t| {
                        t.duration_since(std::time::UNIX_EPOCH)
                            .ok()
                            .map(|d| d.as_secs())
                    })
                    .unwrap_or(0);

                let modified_time = chrono::DateTime::from_timestamp(modified as i64, 0)
                    .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
                    .unwrap_or_else(|| "unknown".to_string());

                if is_dir {
                    format!("{:>10}  {}  {}/", "<DIR>", modified_time, file_name)
                } else {
                    format!("{:>10}  {}  {}", size, modified_time, file_name)
                }
            } else if is_dir {
                format!("{}/", file_name)
            } else {
                file_name.clone()
            };

            if is_dir {
                dirs.push(entry_info);
            } else {
                files.push(entry_info);
            }
        }

        // Output directories first, then files
        let total = dirs.len() + files.len();
        for line in dirs.into_iter().chain(files).take(MAX_ENTRIES) {
            output.push_str(&line);
            output.push('\n');
        }
        if total > MAX_ENTRIES {
            output.push_str(&format!(
                "\n({} more entries not listed, {total} in all; list a subdirectory)\n",
                total - MAX_ENTRIES
            ));
        }

        Ok(())
    }

    fn list_recursive<'a>(
        path: &'a PathBuf,
        input: &'a LsInput,
        output: &'a mut String,
        depth: usize,
        walk: &'a mut Walk,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + 'a>> {
        Box::pin(async move {
            let indent = "  ".repeat(depth);

            if depth > 0 {
                output.push_str(&format!("{}{}:\n", indent, path.display()));
            }

            let mut read_dir = fs::read_dir(path).await.map_err(ToolError::Io)?;

            let mut entries = Vec::new();
            while let Some(entry) = read_dir.next_entry().await.map_err(ToolError::Io)? {
                entries.push(entry);
            }

            entries.sort_by_key(|entry| entry.file_name().into_string().unwrap_or_default());

            for entry in entries {
                if walk.full {
                    break;
                }
                let file_name = entry.file_name().into_string().unwrap_or_default();

                if !input.show_hidden && file_name.starts_with('.') {
                    continue;
                }
                if walk.listed >= MAX_ENTRIES {
                    walk.full = true;
                    break;
                }
                walk.listed += 1;

                let metadata = entry.metadata().await.map_err(ToolError::Io)?;
                let is_dir = metadata.is_dir();

                if is_dir {
                    if depth + 1 >= input.depth_limit() {
                        output.push_str(&format!("{}{}/ …\n", indent, file_name));
                        walk.cut_off += 1;
                        continue;
                    }
                    output.push_str(&format!("{}{}/\n", indent, file_name));
                    let subdir = entry.path();
                    Self::list_recursive(&subdir, input, output, depth + 1, walk).await?;
                } else {
                    output.push_str(&format!("{}{}\n", indent, file_name));
                }
            }

            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;
    use uuid::Uuid;

    /// `levels` nested directories `d1/d2/...`, each holding one file.
    fn nested(levels: usize) -> TempDir {
        let dir = TempDir::new().unwrap();
        let mut path = dir.path().to_path_buf();
        for level in 1..=levels {
            path = path.join(format!("d{level}"));
            std::fs::create_dir(&path).unwrap();
            std::fs::write(path.join(format!("f{level}.txt")), "x").unwrap();
        }
        dir
    }

    async fn ls(dir: &TempDir, input: Value) -> ToolResult {
        let context = ToolExecutionContext::new(Uuid::new_v4())
            .with_working_directory(dir.path().to_path_buf());
        LsTool.execute(input, &context).await.unwrap()
    }

    #[tokio::test]
    async fn recursive_listing_stops_at_the_default_depth() {
        let dir = nested(5);
        let result = ls(&dir, serde_json::json!({ "recursive": true })).await;
        assert!(result.success);
        assert!(result.output.contains("f2.txt"));
        assert!(result.output.contains("d3/ …"), "{}", result.output);
        assert!(!result.output.contains("f3.txt"), "{}", result.output);
        assert!(result
            .output
            .contains("1 directory below depth 3 not listed"));
    }

    #[tokio::test]
    async fn max_depth_is_followed_and_capped() {
        let dir = nested(12);
        let one = ls(
            &dir,
            serde_json::json!({ "recursive": true, "max_depth": 1 }),
        )
        .await;
        assert!(one.output.contains("d1/ …"), "{}", one.output);
        assert!(!one.output.contains("f1.txt"));

        let deep = ls(
            &dir,
            serde_json::json!({ "recursive": true, "max_depth": 50 }),
        )
        .await;
        assert!(deep.output.contains("f9.txt"), "{}", deep.output);
        assert!(
            !deep.output.contains("f10.txt"),
            "capped at {MAX_DEPTH_LIMIT}"
        );
        assert!(deep.output.contains("d10/ …"));
    }

    #[tokio::test]
    async fn a_large_directory_is_cut_at_the_entry_limit() {
        let dir = TempDir::new().unwrap();
        for i in 0..MAX_ENTRIES + 20 {
            std::fs::write(dir.path().join(format!("f{i:04}.txt")), "x").unwrap();
        }
        let flat = ls(&dir, serde_json::json!({})).await;
        assert_eq!(flat.output.matches(".txt").count(), MAX_ENTRIES);
        assert!(
            flat.output.contains(&format!(
                "20 more entries not listed, {} in all",
                MAX_ENTRIES + 20
            )),
            "{}",
            flat.output
        );

        let walked = ls(&dir, serde_json::json!({ "recursive": true })).await;
        assert_eq!(walked.output.matches(".txt").count(), MAX_ENTRIES);
        assert!(walked.output.contains("listing stopped after 500 entries"));
    }

    #[tokio::test]
    async fn the_entry_limit_counts_across_directories() {
        let dir = TempDir::new().unwrap();
        for d in 0..3 {
            let sub = dir.path().join(format!("d{d}"));
            std::fs::create_dir(&sub).unwrap();
            for i in 0..200 {
                std::fs::write(sub.join(format!("f{i:03}.txt")), "x").unwrap();
            }
        }
        let result = ls(&dir, serde_json::json!({ "recursive": true })).await;
        // Three directory lines count too: 3 + 497 files.
        assert_eq!(result.output.matches(".txt").count(), MAX_ENTRIES - 3);
        assert!(result.output.contains("listing stopped after"));
    }

    #[tokio::test]
    async fn a_full_walk_does_not_also_suggest_raising_max_depth() {
        let dir = TempDir::new().unwrap();
        for d in 0..3 {
            let sub = dir.path().join(format!("d{d}"));
            std::fs::create_dir(&sub).unwrap();
            for i in 0..200 {
                std::fs::create_dir(sub.join(format!("s{i:03}"))).unwrap();
            }
        }
        let result = ls(
            &dir,
            serde_json::json!({ "recursive": true, "max_depth": 2 }),
        )
        .await;
        assert!(result.output.contains("listing stopped after"));
        assert!(result.output.contains("s000/ …"), "{}", result.output);
        assert!(
            !result.output.contains("raise max_depth"),
            "{}",
            result.output
        );
    }

    #[tokio::test]
    async fn a_listing_within_the_limit_has_no_note() {
        let dir = nested(2);
        let result = ls(&dir, serde_json::json!({ "recursive": true })).await;
        assert!(result.output.contains("f2.txt"));
        assert!(!result.output.contains("not listed"), "{}", result.output);
        assert!(!result.output.contains("stopped"), "{}", result.output);
    }
}
