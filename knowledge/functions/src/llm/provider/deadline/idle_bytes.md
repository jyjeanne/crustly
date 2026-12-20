---
type: Rust Function
title: idle_bytes
resource: src/llm/provider/deadline.rs#L43-L57
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/tui/events/EventHandler/next
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/anthropic/AnthropicProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/deadline/collect_body
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn idle_bytes( response: reqwest::Response, idle: Duration, ) -> impl Stream<Item = Result<Bytes>> + Send + 'static`

# Calls

- [next](../../../../../functions/src/tui/events/EventHandler/next.md)

# Called by

- [stream](../../../../../functions/src/llm/provider/anthropic/AnthropicProvider/provider/stream.md)
- [collect_body](../../../../../functions/src/llm/provider/deadline/collect_body.md)