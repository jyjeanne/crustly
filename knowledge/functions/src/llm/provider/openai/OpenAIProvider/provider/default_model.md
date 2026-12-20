---
type: Rust Method
title: default_model
resource: src/llm/provider/openai.rs#L1062-L1066
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/supported_models
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`fn default_model(&self) -> &str`

# Called by

- [supported_models](../../../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/supported_models.md)