---
type: Rust Function
title: collapse_slashes
resource: src/llm/provider/openai_compatible.rs#L112-L121
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai_compatible/normalize_chat_endpoint
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn collapse_slashes(path: &str) -> String`

# Called by

- [normalize_chat_endpoint](../../../../../functions/src/llm/provider/openai_compatible/normalize_chat_endpoint.md)