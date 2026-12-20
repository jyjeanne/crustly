---
type: Rust Method
title: api_key
resource: src/llm/provider/openai.rs#L250-L252
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/spawn_context_discovery
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/handle_error
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn api_key(&self) -> Option<&str>`

# Called by

- [spawn_context_discovery](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/spawn_context_discovery.md)
- [handle_error](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/handle_error.md)