---
type: Rust Function
title: rs08_host_check_per_topology
resource: tests/strata_real_test.rs#L513-L529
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
  - target: functions/src/llm/provider/openai_compatible/endpoint_is_loopback
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn rs08_host_check_per_topology()`

# Calls

- [diagnose](../../../functions/src/llm/provider/openai_compatible/diagnose.md)
- [target](../../../functions/tests/strata_real_test/Strata/target.md)
- [endpoint_is_loopback](../../../functions/src/llm/provider/openai_compatible/endpoint_is_loopback.md)