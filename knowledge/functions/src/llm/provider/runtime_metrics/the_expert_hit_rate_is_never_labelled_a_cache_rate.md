---
type: Rust Function
title: the_expert_hit_rate_is_never_labelled_a_cache_rate
resource: src/llm/provider/runtime_metrics.rs#L355-L361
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
  - target: functions/src/memory/MemoryStore/find
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn the_expert_hit_rate_is_never_labelled_a_cache_rate()`

# Calls

- [from_json](../../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_json.md)
- [find](../../../../../functions/src/memory/MemoryStore/find.md)
- [contains](../../../../../functions/src/memory/vector_index/VectorIndex/contains.md)