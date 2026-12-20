---
type: Rust Function
title: the_two_forms_are_combined_first_one_wins
resource: src/llm/provider/runtime_metrics.rs#L346-L352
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
  - target: functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_prometheus
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/RuntimeMetrics/or
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn the_two_forms_are_combined_first_one_wins()`

# Calls

- [from_json](../../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_json.md)
- [from_prometheus](../../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_prometheus.md)
- [or](../../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/or.md)