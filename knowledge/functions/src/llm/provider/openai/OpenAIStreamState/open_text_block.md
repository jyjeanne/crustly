---
type: Rust Method
title: open_text_block
resource: src/llm/provider/openai.rs#L1420-L1430
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIStreamState/emit_text
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`fn open_text_block(&mut self, events: &mut Vec<StreamEvent>)`

# Called by

- [emit_text](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/emit_text.md)