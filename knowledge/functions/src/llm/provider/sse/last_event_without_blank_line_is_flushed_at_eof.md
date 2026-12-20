---
type: Rust Function
title: last_event_without_blank_line_is_flushed_at_eof
resource: src/llm/provider/sse.rs#L232-L235
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/sse/SseDecoder/strict
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/sse/all
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn last_event_without_blank_line_is_flushed_at_eof()`

# Calls

- [strict](../../../../../functions/src/llm/provider/sse/SseDecoder/strict.md)
- [all](../../../../../functions/src/llm/provider/sse/all.md)