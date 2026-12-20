---
type: Rust Function
title: walk
resource: src/llm/provider/runtime_metrics.rs#L77-L99
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/runtime_metrics/walk
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/runtime_metrics/walk
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_json
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn walk(prefix: &str, value: &Value, out: &mut BTreeMap<String, f64>, depth: usize)`

# Calls

- [walk](../../../../../functions/src/llm/provider/runtime_metrics/walk.md)

# Called by

- [walk](../../../../../functions/src/llm/provider/runtime_metrics/walk.md)
- [from_json](../../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_json.md)