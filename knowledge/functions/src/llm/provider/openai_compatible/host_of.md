---
type: Rust Function
title: host_of
resource: src/llm/provider/openai_compatible.rs#L177-L184
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai_compatible/endpoint_is_local
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/endpoint_is_loopback
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn host_of(url: &Url) -> Option<Host>`

# Called by

- [endpoint_is_local](../../../../../functions/src/llm/provider/openai_compatible/endpoint_is_local.md)
- [endpoint_is_loopback](../../../../../functions/src/llm/provider/openai_compatible/endpoint_is_loopback.md)