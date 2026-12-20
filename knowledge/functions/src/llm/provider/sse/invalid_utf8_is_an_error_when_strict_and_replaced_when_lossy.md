---
type: Rust Function
title: invalid_utf8_is_an_error_when_strict_and_replaced_when_lossy
resource: src/llm/provider/sse.rs#L244-L253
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
  - target: functions/src/llm/provider/sse/SseDecoder/lossy
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/sse/all
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn invalid_utf8_is_an_error_when_strict_and_replaced_when_lossy()`

# Calls

- [strict](../../../../../functions/src/llm/provider/sse/SseDecoder/strict.md)
- [lossy](../../../../../functions/src/llm/provider/sse/SseDecoder/lossy.md)
- [all](../../../../../functions/src/llm/provider/sse/all.md)