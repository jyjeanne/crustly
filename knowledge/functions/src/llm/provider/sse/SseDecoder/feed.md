---
type: Rust Method
title: feed
resource: src/llm/provider/sse.rs#L54-L73
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/sse/SseDecoder/on_line
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIStreamState/on_bytes
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/sse/all
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/sse/one_event_split_across_chunks
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn feed(&mut self, bytes: &[u8]) -> Vec<SseItem>`

# Calls

- [on_line](../../../../../../functions/src/llm/provider/sse/SseDecoder/on_line.md)

# Called by

- [on_bytes](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_bytes.md)
- [all](../../../../../../functions/src/llm/provider/sse/all.md)
- [one_event_split_across_chunks](../../../../../../functions/src/llm/provider/sse/one_event_split_across_chunks.md)