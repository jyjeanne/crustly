---
type: Rust Method
title: recovers_printed_calls
resource: src/llm/provider/openai.rs#L214-L216
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/from_openai_response
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn recovers_printed_calls(&self) -> bool`

# Called by

- [from_openai_response](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/from_openai_response.md)
- [stream](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/stream.md)