---
type: Rust Function
title: several_events_in_one_chunk
resource: src/llm/provider/sse.rs#L162-L168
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

`fn several_events_in_one_chunk()`

# Calls

- [strict](../../../../../functions/src/llm/provider/sse/SseDecoder/strict.md)
- [all](../../../../../functions/src/llm/provider/sse/all.md)