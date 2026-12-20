---
type: Rust Function
title: exposure_warnings
resource: src/llm/provider/openai_compatible.rs#L204-L221
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/endpoint_is_loopback
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/endpoint_is_local
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/factory/create_openai_compatible
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/diagnose
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/exposure_warnings_follow_the_endpoint_and_the_key
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn exposure_warnings(url: &Url, has_key: bool) -> Vec<String>`

# Calls

- [endpoint_is_loopback](../../../../../functions/src/llm/provider/openai_compatible/endpoint_is_loopback.md)
- [endpoint_is_local](../../../../../functions/src/llm/provider/openai_compatible/endpoint_is_local.md)

# Called by

- [create_openai_compatible](../../../../../functions/src/llm/provider/factory/create_openai_compatible.md)
- [diagnose](../../../../../functions/src/llm/provider/openai_compatible/diagnose.md)
- [exposure_warnings_follow_the_endpoint_and_the_key](../../../../../functions/src/llm/provider/openai_compatible/exposure_warnings_follow_the_endpoint_and_the_key.md)