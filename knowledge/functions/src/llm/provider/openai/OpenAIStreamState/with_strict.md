---
type: Rust Method
title: with_strict
resource: src/llm/provider/openai.rs#L1470-L1478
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
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/held_back_text_is_released_when_the_reply_fails
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn with_strict(mut self, strict: bool) -> Self`

# Calls

- [strict](../../../../../../functions/src/llm/provider/sse/SseDecoder/strict.md)
- [lossy](../../../../../../functions/src/llm/provider/sse/SseDecoder/lossy.md)

# Called by

- [stream](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/stream.md)
- [held_back_text_is_released_when_the_reply_fails](../../../../../../functions/src/llm/provider/openai/held_back_text_is_released_when_the_reply_fails.md)