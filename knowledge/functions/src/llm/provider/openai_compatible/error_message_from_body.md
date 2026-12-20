---
type: Rust Function
title: error_message_from_body
resource: src/llm/provider/openai_compatible.rs#L383-L397
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/handle_error
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/on_data
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/diagnose
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/inference_probe
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/error_bodies_of_several_shapes
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn error_message_from_body(body: &str) -> Option<String>`

# Called by

- [handle_error](../../../../../functions/src/llm/provider/openai/OpenAIProvider/handle_error.md)
- [on_data](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_data.md)
- [diagnose](../../../../../functions/src/llm/provider/openai_compatible/diagnose.md)
- [inference_probe](../../../../../functions/src/llm/provider/openai_compatible/inference_probe.md)
- [error_bodies_of_several_shapes](../../../../../functions/src/llm/provider/openai_compatible/error_bodies_of_several_shapes.md)