---
type: Rust Function
title: an_active_stream_is_not_cut
resource: src/llm/provider/deadline.rs#L102-L112
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/deadline/drip
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/deadline/send_streaming
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/deadline/collect_body
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn an_active_stream_is_not_cut()`

# Calls

- [drip](../../../../../functions/src/llm/provider/deadline/drip.md)
- [send_streaming](../../../../../functions/src/llm/provider/deadline/send_streaming.md)
- [collect_body](../../../../../functions/src/llm/provider/deadline/collect_body.md)