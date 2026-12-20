---
type: Rust Function
title: rs06_runtime_restart
resource: tests/strata_real_test.rs#L422-L465
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/tests/strata_real_test/Strata/request
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/error/ProviderError/category
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/Diagnosis/is_ok
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn rs06_runtime_restart()`

# Calls

- [request](../../../functions/tests/strata_real_test/Strata/request.md)
- [category](../../../functions/src/llm/provider/error/ProviderError/category.md)
- [is_ok](../../../functions/src/llm/provider/openai_compatible/Diagnosis/is_ok.md)