---
type: Rust Function
title: nested_array_kv
resource: src/llm/provider/gguf_metadata.rs#L834-L846
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/gguf_metadata/header
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/gguf_metadata/nested_arrays_up_to_the_depth_cap_are_skipped
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/arrays_nested_past_the_depth_cap_are_rejected_without_recursing
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn nested_array_kv(levels: u32) -> Vec<u8>`

# Calls

- [header](../../../../../functions/src/llm/provider/gguf_metadata/header.md)

# Called by

- [nested_arrays_up_to_the_depth_cap_are_skipped](../../../../../functions/src/llm/provider/gguf_metadata/nested_arrays_up_to_the_depth_cap_are_skipped.md)
- [arrays_nested_past_the_depth_cap_are_rejected_without_recursing](../../../../../functions/src/llm/provider/gguf_metadata/arrays_nested_past_the_depth_cap_are_rejected_without_recursing.md)