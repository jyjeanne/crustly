---
type: Rust Method
title: calculate_cost
resource: src/llm/provider/openai.rs#L1099-L1130
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai/OpenAIProvider/is_strict
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai/test_calculate_cost
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai/test_calculate_cost_current_models_are_not_free
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai/test_calculate_cost_unknown_model_returns_zero
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`fn calculate_cost(&self, model: &str, input_tokens: u32, output_tokens: u32) -> f64`

# Calls

- [is_strict](../../../../../../../functions/src/llm/provider/openai/OpenAIProvider/is_strict.md)

# Called by

- [test_calculate_cost](../../../../../../../functions/src/llm/provider/openai/test_calculate_cost.md)
- [test_calculate_cost_current_models_are_not_free](../../../../../../../functions/src/llm/provider/openai/test_calculate_cost_current_models_are_not_free.md)
- [test_calculate_cost_unknown_model_returns_zero](../../../../../../../functions/src/llm/provider/openai/test_calculate_cost_unknown_model_returns_zero.md)