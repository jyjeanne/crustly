---
type: Rust Function
title: ac03_instance_does_not_displace_cloud_openai
resource: tests/openai_compatible_test.rs#L471-L530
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
  - target: functions/src/llm/provider/factory/create_provider
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/create_named_provider
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/ProviderConfigs/override_default_model
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn ac03_instance_does_not_displace_cloud_openai()`

# Calls

- [validate](../../../functions/src/config/Config/validate.md)
- [create_provider](../../../functions/src/llm/provider/factory/create_provider.md)
- [create_named_provider](../../../functions/src/llm/provider/factory/create_named_provider.md)
- [override_default_model](../../../functions/src/config/ProviderConfigs/override_default_model.md)