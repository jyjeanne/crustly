---
type: Rust Function
title: loaded_model_from_models
resource: src/llm/provider/openai_compatible.rs#L515-L544
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai_compatible/discover_context_window
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/diagnose
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/model_metadata_parsing
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn loaded_model_from_models(models: &Value) -> LoadedModel`

# Called by

- [discover_context_window](../../../../../functions/src/llm/provider/openai_compatible/discover_context_window.md)
- [diagnose](../../../../../functions/src/llm/provider/openai_compatible/diagnose.md)
- [model_metadata_parsing](../../../../../functions/src/llm/provider/openai_compatible/model_metadata_parsing.md)