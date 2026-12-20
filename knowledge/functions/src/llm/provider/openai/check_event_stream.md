---
type: Rust Function
title: check_event_stream
resource: src/llm/provider/openai.rs#L814-L837
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/tui/events/EventHandler/next
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn check_event_stream(headers: &reqwest::header::HeaderMap) -> Result<()>`

# Calls

- [next](../../../../../functions/src/tui/events/EventHandler/next.md)

# Called by

- [stream](../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/stream.md)