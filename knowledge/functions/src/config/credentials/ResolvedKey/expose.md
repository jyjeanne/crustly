---
type: Rust Method
title: expose
resource: src/config/credentials.rs#L98-L100
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/config/credentials/source
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/values_are_trimmed
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/several_env_vars_are_tried_in_order
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/Config/resolve_provider_api_keys
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/key_resolution_precedence
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn expose(&self) -> &str`

# Called by

- [source](../../../../../functions/src/config/credentials/source.md)
- [values_are_trimmed](../../../../../functions/src/config/credentials/values_are_trimmed.md)
- [several_env_vars_are_tried_in_order](../../../../../functions/src/config/credentials/several_env_vars_are_tried_in_order.md)
- [resolve_provider_api_keys](../../../../../functions/src/config/Config/resolve_provider_api_keys.md)
- [key_resolution_precedence](../../../../../functions/src/llm/provider/openai_compatible/key_resolution_precedence.md)