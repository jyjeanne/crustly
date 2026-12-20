---
type: Rust Function
title: invalid_instance_configuration_is_refused
resource: tests/openai_compatible_test.rs#L533-L549
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/Config/validate
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/factory/create_named_provider
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn invalid_instance_configuration_is_refused()`

# Calls

- [validate](../../../functions/src/config/Config/validate.md)
- [create_named_provider](../../../functions/src/llm/provider/factory/create_named_provider.md)