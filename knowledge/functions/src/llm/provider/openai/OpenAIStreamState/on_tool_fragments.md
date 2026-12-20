---
type: Rust Method
title: on_tool_fragments
resource: src/llm/provider/openai.rs#L1625-L1648
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIStreamState/on_chunk
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn on_tool_fragments(&mut self, delta: &OpenAIMessageDelta)`

# Called by

- [on_chunk](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_chunk.md)