---
type: Rust Function
title: arrays_nested_past_the_depth_cap_are_rejected_without_recursing
resource: src/llm/provider/gguf_metadata.rs#L855-L861
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/gguf_metadata/write_temp_gguf
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/nested_array_kv
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gguf_metadata/read_gguf_metadata
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn arrays_nested_past_the_depth_cap_are_rejected_without_recursing()`

# Calls

- [write_temp_gguf](../../../../../functions/src/llm/provider/gguf_metadata/write_temp_gguf.md)
- [nested_array_kv](../../../../../functions/src/llm/provider/gguf_metadata/nested_array_kv.md)
- [read_gguf_metadata](../../../../../functions/src/llm/provider/gguf_metadata/read_gguf_metadata.md)