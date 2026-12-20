---
type: Rust Function
title: ip_is_local
resource: src/llm/provider/openai_compatible.rs#L186-L200
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/ip_is_local
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai_compatible/endpoint_is_local
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/ip_is_local
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn ip_is_local(ip: IpAddr) -> bool`

# Calls

- [ip_is_local](../../../../../functions/src/llm/provider/openai_compatible/ip_is_local.md)

# Called by

- [endpoint_is_local](../../../../../functions/src/llm/provider/openai_compatible/endpoint_is_local.md)
- [ip_is_local](../../../../../functions/src/llm/provider/openai_compatible/ip_is_local.md)