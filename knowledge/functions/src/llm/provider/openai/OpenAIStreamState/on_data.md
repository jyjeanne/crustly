---
type: Rust Method
title: on_data
resource: src/llm/provider/openai.rs#L1508-L1557
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai/OpenAIStreamState/on_chunk
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/on_data
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/error_message_from_body
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/sanitize_server_message
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIStreamState/on_items
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/on_data
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn on_data(&mut self, data: &str, events: &mut Vec<StreamEvent>)`

# Calls

- [on_chunk](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_chunk.md)
- [contains](../../../../../../functions/src/memory/vector_index/VectorIndex/contains.md)
- [on_data](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_data.md)
- [error_message_from_body](../../../../../../functions/src/llm/provider/openai_compatible/error_message_from_body.md)
- [sanitize_server_message](../../../../../../functions/src/llm/provider/openai_compatible/sanitize_server_message.md)

# Called by

- [on_items](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_items.md)
- [on_data](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_data.md)