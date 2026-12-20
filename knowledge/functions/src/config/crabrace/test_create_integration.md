---
type: Rust Function
title: test_create_integration
resource: src/config/crabrace.rs#L128-L132
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/crabrace/CrabraceConfig/default/default
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/config/crabrace/CrabraceIntegration/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai_compatible/Diagnosis/is_ok
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn test_create_integration()`

# Calls

- [default](../../../../functions/src/config/crabrace/CrabraceConfig/default/default.md)
- [new](../../../../functions/src/config/crabrace/CrabraceIntegration/new.md)
- [is_ok](../../../../functions/src/llm/provider/openai_compatible/Diagnosis/is_ok.md)