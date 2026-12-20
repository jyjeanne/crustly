---
type: Rust Method
title: supported_models
resource: src/llm/provider/openai.rs#L1068-L1079
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai/OpenAIProvider/is_strict
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/default_model
    resolved_by: tree-sitter-receiver
    confidence: semantic
  called_by:
  - target: functions/src/llm/provider/openai/test_supported_models
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`fn supported_models(&self) -> Vec<String>`

# Calls

- [is_strict](../../../../../../../functions/src/llm/provider/openai/OpenAIProvider/is_strict.md)
- [default_model](../../../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/default_model.md)

# Called by

- [test_supported_models](../../../../../../../functions/src/llm/provider/openai/test_supported_models.md)