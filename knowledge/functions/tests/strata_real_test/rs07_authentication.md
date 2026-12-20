---
type: Rust Function
title: rs07_authentication
resource: tests/strata_real_test.rs#L471-L507
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/diagnose
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/Strata/target
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/Strata/provider_with_key
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/Strata/request
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/error/ProviderError/category
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn rs07_authentication()`

# Calls

- [diagnose](../../../functions/src/llm/provider/openai_compatible/diagnose.md)
- [target](../../../functions/tests/strata_real_test/Strata/target.md)
- [provider_with_key](../../../functions/tests/strata_real_test/Strata/provider_with_key.md)
- [request](../../../functions/tests/strata_real_test/Strata/request.md)
- [category](../../../functions/src/llm/provider/error/ProviderError/category.md)