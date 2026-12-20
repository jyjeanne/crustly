---
type: Rust Module
title: ls
resource: src/llm/tools/ls.rs#L1-L475
generated:
  by: okf-rs/0.8.0
relationships:
  imports:
  - target: external/super-error-result-toolerror
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super-r-trait-tool-toolcapability-toolexecutioncontext-toolresult
    resolved_by: tree-sitter
    confidence: exact
  - target: external/async-trait-async-trait
    resolved_by: tree-sitter
    confidence: exact
  - target: external/serde-deserialize-serialize
    resolved_by: tree-sitter
    confidence: exact
  - target: external/serde-json-value
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-path-path-pathbuf
    resolved_by: tree-sitter
    confidence: exact
  - target: external/tokio-fs
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super
    resolved_by: tree-sitter
    confidence: exact
  - target: external/tempfile-tempdir
    resolved_by: tree-sitter
    confidence: exact
  - target: external/uuid-uuid
    resolved_by: tree-sitter
    confidence: exact
  member_of:
  - target: packages/crustly
    resolved_by: tree-sitter
    confidence: exact
---

# Contains

- [Walk](../../../../classes/src/llm/tools/ls/Walk.md)
- [LsTool](../../../../classes/src/llm/tools/ls/LsTool.md)
- [LsInput](../../../../classes/src/llm/tools/ls/LsInput.md)
- [depth_limit](../../../../functions/src/llm/tools/ls/LsInput/depth_limit.md)
- [name](../../../../functions/src/llm/tools/ls/LsTool/tool/name.md)
- [description](../../../../functions/src/llm/tools/ls/LsTool/tool/description.md)
- [input_schema](../../../../functions/src/llm/tools/ls/LsTool/tool/input_schema.md)
- [capabilities](../../../../functions/src/llm/tools/ls/LsTool/tool/capabilities.md)
- [requires_approval](../../../../functions/src/llm/tools/ls/LsTool/tool/requires_approval.md)
- [validate_input](../../../../functions/src/llm/tools/ls/LsTool/tool/validate_input.md)
- [execute](../../../../functions/src/llm/tools/ls/LsTool/tool/execute.md)
- [list_directory](../../../../functions/src/llm/tools/ls/LsTool/list_directory.md)
- [list_recursive](../../../../functions/src/llm/tools/ls/LsTool/list_recursive.md)
- [nested](../../../../functions/src/llm/tools/ls/nested.md)
- [ls](../../../../functions/src/llm/tools/ls/ls.md)
- [recursive_listing_stops_at_the_default_depth](../../../../functions/src/llm/tools/ls/recursive_listing_stops_at_the_default_depth.md)
- [max_depth_is_followed_and_capped](../../../../functions/src/llm/tools/ls/max_depth_is_followed_and_capped.md)
- [a_large_directory_is_cut_at_the_entry_limit](../../../../functions/src/llm/tools/ls/a_large_directory_is_cut_at_the_entry_limit.md)
- [the_entry_limit_counts_across_directories](../../../../functions/src/llm/tools/ls/the_entry_limit_counts_across_directories.md)
- [a_full_walk_does_not_also_suggest_raising_max_depth](../../../../functions/src/llm/tools/ls/a_full_walk_does_not_also_suggest_raising_max_depth.md)
- [a_listing_within_the_limit_has_no_note](../../../../functions/src/llm/tools/ls/a_listing_within_the_limit_has_no_note.md)

# Imports

- `super::error::{Result, ToolError}`
- `super::r#trait::{Tool, ToolCapability, ToolExecutionContext, ToolResult}`
- `async_trait::async_trait`
- `serde::{Deserialize, Serialize}`
- `serde_json::Value`
- `std::path::{Path, PathBuf}`
- `tokio::fs`
- `super::*`
- `tempfile::TempDir`
- `uuid::Uuid`

# Member of

- [crustly](../../../../packages/crustly.md)