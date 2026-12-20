---
type: Rust Method
title: depth_limit
resource: src/llm/tools/ls.rs#L64-L68
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/tools/ls/LsTool/list_recursive
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/ls/LsTool/tool/execute
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn depth_limit(&self) -> usize`

# Called by

- [list_recursive](../../../../../../functions/src/llm/tools/ls/LsTool/list_recursive.md)
- [execute](../../../../../../functions/src/llm/tools/ls/LsTool/tool/execute.md)