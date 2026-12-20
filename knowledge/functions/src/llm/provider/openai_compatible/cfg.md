---
type: Rust Function
title: cfg
resource: src/llm/provider/openai_compatible.rs#L1124-L1136
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai_compatible/key_resolution_precedence
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn cfg(api_key: Option<&str>, env: Option<&str>) -> OpenAICompatibleConfig`

# Called by

- [key_resolution_precedence](../../../../../functions/src/llm/provider/openai_compatible/key_resolution_precedence.md)