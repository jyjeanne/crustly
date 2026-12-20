---
type: Rust Function
title: key_for_base_url
resource: src/llm/provider/factory.rs#L624-L638
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/endpoint_is_loopback
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/factory/try_create_openai
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/a_cloud_key_is_not_sent_in_clear_text_to_another_machine
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn key_for_base_url(url: &str, has_key: bool, source: KeySource) -> BaseUrlKey`

# Calls

- [endpoint_is_loopback](../../../../../functions/src/llm/provider/openai_compatible/endpoint_is_loopback.md)

# Called by

- [try_create_openai](../../../../../functions/src/llm/provider/factory/try_create_openai.md)
- [a_cloud_key_is_not_sent_in_clear_text_to_another_machine](../../../../../functions/src/llm/provider/factory/a_cloud_key_is_not_sent_in_clear_text_to_another_machine.md)