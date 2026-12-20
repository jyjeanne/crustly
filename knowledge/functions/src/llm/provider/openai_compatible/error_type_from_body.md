---
type: Rust Function
title: error_type_from_body
resource: src/llm/provider/openai_compatible.rs#L400-L407
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/handle_error
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/error_bodies_of_several_shapes
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn error_type_from_body(body: &str) -> Option<String>`

# Called by

- [handle_error](../../../../../functions/src/llm/provider/openai/OpenAIProvider/handle_error.md)
- [error_bodies_of_several_shapes](../../../../../functions/src/llm/provider/openai_compatible/error_bodies_of_several_shapes.md)