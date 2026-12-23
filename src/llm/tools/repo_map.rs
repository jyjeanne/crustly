//! Ranked outline of the repository (docs/project-intelligence.md §8.7).
//!
//! Read-only, so it needs no approval and works in Plan mode. Not a core
//! tool: small windows do not pay for its schema.

use super::error::{Result, ToolError};
use super::r#trait::{Tool, ToolCapability, ToolExecutionContext, ToolResult};
use crate::project::inventory::InventoryOptions;
use crate::project::map::{self, MapRequest, MapService};
use crate::project::{root, StopSignal};
use async_trait::async_trait;
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;

/// Building the first index of a large repository takes a while; later
/// calls only read what changed.
const TIME_LIMIT: Duration = Duration::from_secs(60);
const MIN_TOKENS: u32 = 256;

const EDITED: f64 = 1.0;
const READ: f64 = 0.4;

pub struct RepoMapTool {
    options: InventoryOptions,
    include_tests: bool,
}

impl RepoMapTool {
    pub fn new(options: InventoryOptions, include_tests: bool) -> Self {
        Self {
            options,
            include_tests,
        }
    }
}

#[derive(Debug, Default, Deserialize)]
struct RepoMapInput {
    #[serde(default)]
    focus: Vec<String>,
    #[serde(default)]
    max_tokens: Option<u32>,
}

#[async_trait]
impl Tool for RepoMapTool {
    fn name(&self) -> &str {
        "repo_map"
    }

    fn description(&self) -> &str {
        "Ranked outline of the most relevant types and functions, optionally around given files \
         or symbols. Use before grep when you do not know where something is."
    }

    fn input_schema(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "focus": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "Paths or symbol names"
                },
                "max_tokens": { "type": "integer" }
            }
        })
    }

    fn capabilities(&self) -> Vec<ToolCapability> {
        Vec::new()
    }

    fn is_read_only(&self, _input: &Value) -> bool {
        true
    }

    fn requires_approval(&self) -> bool {
        false
    }

    fn validate_input(&self, input: &Value) -> Result<()> {
        serde_json::from_value::<RepoMapInput>(input.clone())
            .map(|_| ())
            .map_err(|e| ToolError::InvalidInput(format!("Invalid input: {e}")))
    }

    async fn execute(&self, input: Value, context: &ToolExecutionContext) -> Result<ToolResult> {
        let input: RepoMapInput = serde_json::from_value(input)?;
        let here = &context.working_directory;
        let root = match root::find_root(here, None) {
            Ok(root) => root,
            Err(_) if root::is_too_broad(here) => {
                return Ok(ToolResult::error(
                    "No map: the working directory is not a project".to_string(),
                ));
            }
            // No repository: the working directory is all there is to map.
            Err(_) => here.clone(),
        };
        let mut focus = Vec::new();
        for item in &input.focus {
            match map::focus_item(&root, here, item) {
                Ok(item) => focus.push(item),
                Err(reason) => return Ok(ToolResult::error(reason)),
            }
        }
        // Without a focus from the model, what the session worked on is one.
        let session = context
            .file_read_cache
            .paths()
            .into_iter()
            .filter_map(|(path, edited)| {
                let path = std::fs::canonicalize(here.join(path)).ok()?;
                let relative = path.strip_prefix(&root).ok()?;
                let relative: Vec<_> = relative
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect();
                Some((relative.join("/"), if edited { EDITED } else { READ }))
            })
            .collect();
        let window = context.context_window.unwrap_or(65_536);
        let budget = match input.max_tokens {
            Some(asked) => asked.clamp(MIN_TOKENS, map::MAX_BUDGET.min(window / 8).max(MIN_TOKENS)),
            None => map::focus_budget(window),
        };
        let request = MapRequest {
            budget,
            focus,
            session,
            include_tests: self.include_tests,
            ..Default::default()
        };
        let mut stop = StopSignal::within(TIME_LIMIT);
        stop.cancel = context.cancel.child_token();
        let output = match MapService::shared(&root, &self.options)
            .map(&request, &stop)
            .await
        {
            Ok(output) => output,
            Err(err) => return Ok(ToolResult::error(format!("No map: {err}"))),
        };
        let mut text = output.text;
        if std::fs::canonicalize(here).is_ok_and(|here| here != root) {
            text.push_str(&format!(
                "\nPaths are relative to {}, not to the working directory.",
                root.display()
            ));
        }
        if !output.truncated.is_empty() {
            text.push_str(&format!(
                "\nIncomplete, limits reached: {}.",
                output.truncated.join(", ")
            ));
        }
        Ok(ToolResult::success(text))
    }
}

#[cfg(all(test, feature = "repo-map"))]
mod tests {
    use super::*;
    use crate::llm::tools::FileFingerprint;
    use serde_json::json;

    fn project() -> (tempfile::TempDir, ToolExecutionContext, RepoMapTool) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("src/deep")).unwrap();
        std::fs::create_dir(root.join(".git")).unwrap();
        std::fs::write(
            root.join("src/store.rs"),
            "pub struct Store;\nimpl Store { pub fn open_store() -> Self { Store } }\n",
        )
        .unwrap();
        std::fs::write(
            root.join("src/deep/app.rs"),
            "use crate::store::Store;\npub fn launch() { Store::open_store(); assemble(); }\nfn assemble() {}\n",
        )
        .unwrap();
        let context = ToolExecutionContext::new(uuid::Uuid::new_v4())
            .with_working_directory(root.to_path_buf());
        let tool = RepoMapTool::new(InventoryOptions::default(), false);
        (dir, context, tool)
    }

    #[tokio::test]
    async fn it_outlines_reports_unknown_names_and_refuses_outside_paths() {
        let (_dir, context, tool) = project();
        let all = tool.execute(json!({}), &context).await.unwrap();
        assert!(all.success && all.output.contains("fn open_store() -> Self"));

        let unknown = tool
            .execute(json!({ "focus": ["open_stor"] }), &context)
            .await
            .unwrap();
        assert!(unknown
            .output
            .contains("Not found: open_stor. Closest: open_store"));
        assert!(unknown.output.contains("general ranking"));

        for outside in ["../../etc/passwd", "/etc/passwd"] {
            let refused = tool
                .execute(json!({ "focus": [outside] }), &context)
                .await
                .unwrap();
            assert!(!refused.success, "{outside}");
        }
    }

    #[tokio::test]
    async fn edits_are_seen_and_the_session_is_a_focus() {
        let (dir, context, tool) = project();
        tool.execute(json!({}), &context).await.unwrap();
        let path = dir.path().join("src/store.rs");
        std::fs::write(&path, "pub struct Renamed;\n").unwrap();
        let metadata = std::fs::metadata(&path).unwrap();
        context
            .file_read_cache
            .record_edit(&path, FileFingerprint::of(&metadata));
        let after = tool.execute(json!({}), &context).await.unwrap().output;
        assert!(after.contains("struct Renamed") && !after.contains("open_store() ->"));
    }

    #[tokio::test]
    async fn the_home_directory_is_not_indexed() {
        let (_dir, context, tool) = project();
        // On Windows, `/` is a drive that may not be the one of the home.
        for broad in [dirs::home_dir().unwrap(), "/".into()] {
            let context = context.clone().with_working_directory(broad.clone());
            let result = tool.execute(json!({}), &context).await.unwrap();
            assert!(!result.success, "{}", broad.display());
        }
    }

    #[tokio::test]
    async fn a_subdirectory_maps_the_whole_repository() {
        let (dir, context, tool) = project();
        let context = context.with_working_directory(dir.path().join("src/deep"));
        let output = tool
            .execute(json!({ "focus": ["app.rs"] }), &context)
            .await
            .unwrap()
            .output;
        assert!(output.contains("src/store.rs") && output.contains("not to the working directory"));
    }
}
