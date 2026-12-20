---
type: Rust Function
title: missing_metrics_are_unknown_never_zero
resource: src/llm/provider/runtime_metrics.rs#L295-L302
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_json
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/RuntimeMetrics/is_empty
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn missing_metrics_are_unknown_never_zero()`

# Calls

- [from_json](../../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_json.md)
- [is_empty](../../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/is_empty.md)
- [contains](../../../../../functions/src/memory/vector_index/VectorIndex/contains.md)