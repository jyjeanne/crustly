---
type: Rust Method
title: on_items
resource: src/llm/provider/openai.rs#L1491-L1506
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai/OpenAIStreamState/on_data
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIStreamState/on_bytes
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/finish_checked
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn on_items(&mut self, items: Vec<SseItem>, events: &mut Vec<StreamEvent>)`

# Calls

- [on_data](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_data.md)

# Called by

- [on_bytes](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_bytes.md)
- [finish_checked](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/finish_checked.md)