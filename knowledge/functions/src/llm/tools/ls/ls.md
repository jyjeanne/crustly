---
type: Rust Function
title: ls
resource: src/llm/tools/ls.rs#L362-L366
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/tools/trait/ToolExecutionContext/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/tools/trait/ToolExecutionContext/with_working_directory
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/tools/ls/LsTool/tool/execute
    resolved_by: tree-sitter-receiver
    confidence: semantic
  called_by:
  - target: functions/src/llm/tools/ls/recursive_listing_stops_at_the_default_depth
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/ls/max_depth_is_followed_and_capped
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/ls/a_large_directory_is_cut_at_the_entry_limit
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/ls/the_entry_limit_counts_across_directories
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/ls/a_full_walk_does_not_also_suggest_raising_max_depth
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/ls/a_listing_within_the_limit_has_no_note
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn ls(dir: &TempDir, input: Value) -> ToolResult`

# Calls

- [new](../../../../../functions/src/llm/tools/trait/ToolExecutionContext/new.md)
- [with_working_directory](../../../../../functions/src/llm/tools/trait/ToolExecutionContext/with_working_directory.md)
- [execute](../../../../../functions/src/llm/tools/ls/LsTool/tool/execute.md)

# Called by

- [recursive_listing_stops_at_the_default_depth](../../../../../functions/src/llm/tools/ls/recursive_listing_stops_at_the_default_depth.md)
- [max_depth_is_followed_and_capped](../../../../../functions/src/llm/tools/ls/max_depth_is_followed_and_capped.md)
- [a_large_directory_is_cut_at_the_entry_limit](../../../../../functions/src/llm/tools/ls/a_large_directory_is_cut_at_the_entry_limit.md)
- [the_entry_limit_counts_across_directories](../../../../../functions/src/llm/tools/ls/the_entry_limit_counts_across_directories.md)
- [a_full_walk_does_not_also_suggest_raising_max_depth](../../../../../functions/src/llm/tools/ls/a_full_walk_does_not_also_suggest_raising_max_depth.md)
- [a_listing_within_the_limit_has_no_note](../../../../../functions/src/llm/tools/ls/a_listing_within_the_limit_has_no_note.md)