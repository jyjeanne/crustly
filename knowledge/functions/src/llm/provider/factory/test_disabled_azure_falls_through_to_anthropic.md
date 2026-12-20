---
type: Rust Function
title: test_disabled_azure_falls_through_to_anthropic
resource: src/llm/provider/factory.rs#L1014-L1037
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

`fn test_disabled_azure_falls_through_to_anthropic()`

# Calls

- [create_provider](../../../../../functions/src/llm/provider/factory/create_provider.md)
- [is_ok](../../../../../functions/src/llm/provider/openai_compatible/Diagnosis/is_ok.md)