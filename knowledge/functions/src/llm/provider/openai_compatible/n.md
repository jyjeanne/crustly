---
type: Rust Function
title: n
resource: src/llm/provider/openai_compatible.rs#L1011-L1013
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/normalize_chat_endpoint
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai_compatible/endpoint_forms_resolve_to_one_url
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/invalid_endpoints_are_refused
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn n(input: &str) -> Result<String, EndpointError>`

# Calls

- [normalize_chat_endpoint](../../../../../functions/src/llm/provider/openai_compatible/normalize_chat_endpoint.md)

# Called by

- [endpoint_forms_resolve_to_one_url](../../../../../functions/src/llm/provider/openai_compatible/endpoint_forms_resolve_to_one_url.md)
- [invalid_endpoints_are_refused](../../../../../functions/src/llm/provider/openai_compatible/invalid_endpoints_are_refused.md)