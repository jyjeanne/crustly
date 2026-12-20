---
type: Rust Method
title: from_samples
resource: src/llm/provider/runtime_metrics.rs#L48-L71
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/memory/MemoryStore/find
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/base_name
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_json
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_prometheus
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn from_samples(all: BTreeMap<String, f64>) -> Self`

# Calls

- [find](../../../../../../functions/src/memory/MemoryStore/find.md)
- [contains](../../../../../../functions/src/memory/vector_index/VectorIndex/contains.md)
- [base_name](../../../../../../functions/src/llm/provider/runtime_metrics/base_name.md)

# Called by

- [from_json](../../../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_json.md)
- [from_prometheus](../../../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_prometheus.md)