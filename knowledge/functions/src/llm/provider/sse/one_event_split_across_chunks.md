---
type: Rust Function
title: one_event_split_across_chunks
resource: src/llm/provider/sse.rs#L171-L177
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
  - target: functions/src/llm/provider/sse/SseDecoder/feed
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn one_event_split_across_chunks()`

# Calls

- [strict](../../../../../functions/src/llm/provider/sse/SseDecoder/strict.md)
- [feed](../../../../../functions/src/llm/provider/sse/SseDecoder/feed.md)