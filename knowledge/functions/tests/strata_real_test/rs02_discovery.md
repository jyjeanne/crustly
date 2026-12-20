---
type: Rust Function
title: rs02_discovery
resource: tests/strata_real_test.rs#L244-L264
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
  - target: functions/src/llm/provider/runtime_metrics/fetch
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/Diagnosis/to_json
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn rs02_discovery()`

# Calls

- [diagnose](../../../functions/src/llm/provider/openai_compatible/diagnose.md)
- [target](../../../functions/tests/strata_real_test/Strata/target.md)
- [fetch](../../../functions/src/llm/provider/runtime_metrics/fetch.md)
- [to_json](../../../functions/src/llm/provider/openai_compatible/Diagnosis/to_json.md)