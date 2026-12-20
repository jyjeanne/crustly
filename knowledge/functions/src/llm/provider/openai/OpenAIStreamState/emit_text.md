---
type: Rust Method
title: emit_text
resource: src/llm/provider/openai.rs#L1432-L1441
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai/OpenAIStreamState/open_text_block
    resolved_by: tree-sitter-receiver
    confidence: semantic
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIStreamState/settle_withheld
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/on_chunk
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/failed
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn emit_text(&mut self, text: String, events: &mut Vec<StreamEvent>)`

# Calls

- [open_text_block](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/open_text_block.md)

# Called by

- [settle_withheld](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/settle_withheld.md)
- [on_chunk](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_chunk.md)
- [failed](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/failed.md)