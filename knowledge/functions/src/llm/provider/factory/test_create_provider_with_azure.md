---
type: Rust Function
title: test_create_provider_with_azure
resource: src/llm/provider/factory.rs#L999-L1026
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/factory/create_provider
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/Diagnosis/is_ok
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn test_create_provider_with_azure()`

# Calls

- [create_provider](../../../../../functions/src/llm/provider/factory/create_provider.md)
- [is_ok](../../../../../functions/src/llm/provider/openai_compatible/Diagnosis/is_ok.md)