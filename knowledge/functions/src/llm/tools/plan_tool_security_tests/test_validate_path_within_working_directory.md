---
type: Rust Function
title: test_validate_path_within_working_directory
resource: src/llm/tools/plan_tool_security_tests.rs#L12-L21
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/tools/plan_tool/validate_plan_file_path
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/Diagnosis/is_ok
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn test_validate_path_within_working_directory()`

# Calls

- [validate_plan_file_path](../../../../../functions/src/llm/tools/plan_tool/validate_plan_file_path.md)
- [is_ok](../../../../../functions/src/llm/provider/openai_compatible/Diagnosis/is_ok.md)