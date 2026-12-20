---
type: Rust Function
title: default_api_key_env
resource: src/llm/provider/openai_compatible.rs#L257-L259
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai_compatible/key_spec
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/key_resolution_precedence
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn default_api_key_env(name: &str) -> String`

# Called by

- [key_spec](../../../../../functions/src/llm/provider/openai_compatible/key_spec.md)
- [key_resolution_precedence](../../../../../functions/src/llm/provider/openai_compatible/key_resolution_precedence.md)