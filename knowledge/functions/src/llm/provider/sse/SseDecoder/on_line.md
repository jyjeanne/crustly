---
type: Rust Method
title: on_line
resource: src/llm/provider/sse.rs#L95-L132
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/sse/SseDecoder/feed
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/sse/SseDecoder/finish
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn on_line(&mut self, raw: &[u8], items: &mut Vec<SseItem>) -> bool`

# Called by

- [feed](../../../../../../functions/src/llm/provider/sse/SseDecoder/feed.md)
- [finish](../../../../../../functions/src/llm/provider/sse/SseDecoder/finish.md)