---
type: Rust Function
title: test_config_validation
resource: src/config/mod.rs#L2280-L2283
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/Config/default/default
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/config/Config/validate
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai_compatible/Diagnosis/is_ok
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn test_config_validation()`

# Calls

- [default](../../../functions/src/config/Config/default/default.md)
- [validate](../../../functions/src/config/Config/validate.md)
- [is_ok](../../../functions/src/llm/provider/openai_compatible/Diagnosis/is_ok.md)