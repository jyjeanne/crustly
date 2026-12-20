---
type: Rust Function
title: test_validate_description_at_limit
resource: src/llm/tools/plan_tool_security_tests.rs#L169-L173
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/tools/plan_tool/validate_string
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/Diagnosis/is_ok
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn test_validate_description_at_limit()`

# Calls

- [validate_string](../../../../../functions/src/llm/tools/plan_tool/validate_string.md)
- [is_ok](../../../../../functions/src/llm/provider/openai_compatible/Diagnosis/is_ok.md)