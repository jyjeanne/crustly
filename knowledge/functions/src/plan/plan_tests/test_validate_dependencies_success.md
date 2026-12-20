---
type: Rust Function
title: test_validate_dependencies_success
resource: src/plan/plan_tests.rs#L280-L294
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/plan/plan_tests/create_test_task
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/plan/PlanDocument/add_task
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/plan/PlanDocument/validate_dependencies
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/Diagnosis/is_ok
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn test_validate_dependencies_success()`

# Calls

- [create_test_task](../../../../functions/src/plan/plan_tests/create_test_task.md)
- [add_task](../../../../functions/src/plan/PlanDocument/add_task.md)
- [validate_dependencies](../../../../functions/src/plan/PlanDocument/validate_dependencies.md)
- [is_ok](../../../../functions/src/llm/provider/openai_compatible/Diagnosis/is_ok.md)