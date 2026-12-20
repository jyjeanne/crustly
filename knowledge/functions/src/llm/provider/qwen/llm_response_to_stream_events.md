---
type: Rust Function
title: llm_response_to_stream_events
resource: src/llm/provider/qwen.rs#L1651-L1724
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/qwen/QwenProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/qwen/stream_events_from_buffered_content
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn llm_response_to_stream_events(response: LLMResponse) -> Vec<StreamEvent>`

# Called by

- [stream](../../../../../functions/src/llm/provider/qwen/QwenProvider/provider/stream.md)
- [stream_events_from_buffered_content](../../../../../functions/src/llm/provider/qwen/stream_events_from_buffered_content.md)