---
type: Rust Method
title: after_tools
resource: src/llm/agent/middleware.rs#L599-L608
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/middleware/is_file_edit
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn after_tools(&mut self, records: &[ToolCallRecord])`

# Calls

- [is_file_edit](../../../../../../../functions/src/llm/agent/middleware/is_file_edit.md)
- [contains](../../../../../../../functions/src/memory/vector_index/VectorIndex/contains.md)