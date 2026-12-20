---
type: Rust Method
title: supports_vision
resource: src/llm/provider/openai.rs#L1039-L1044
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/model_hints/is_vision_model
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn supports_vision(&self) -> bool`

# Calls

- [is_vision_model](../../../../../../../functions/src/llm/provider/model_hints/is_vision_model.md)