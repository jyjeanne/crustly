---
type: Rust Method
title: is_strict
resource: src/llm/provider/openai.rs#L219-L221
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/to_openai_request
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/from_openai_response
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/handle_error
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/complete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/supported_models
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/calculate_cost
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn is_strict(&self) -> bool`

# Called by

- [to_openai_request](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/to_openai_request.md)
- [from_openai_response](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/from_openai_response.md)
- [handle_error](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/handle_error.md)
- [complete](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/complete.md)
- [stream](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/stream.md)
- [supported_models](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/supported_models.md)
- [calculate_cost](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/calculate_cost.md)