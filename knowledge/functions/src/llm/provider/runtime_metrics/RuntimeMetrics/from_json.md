---
type: Rust Method
title: from_json
resource: src/llm/provider/runtime_metrics.rs#L76-L103
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/runtime_metrics/walk
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_samples
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/runtime_metrics/fetch
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/json_metrics_are_read_by_name_at_any_depth
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/missing_metrics_are_unknown_never_zero
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/the_two_forms_are_combined_first_one_wins
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/the_expert_hit_rate_is_never_labelled_a_cache_rate
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn from_json(value: &Value) -> Self`

# Calls

- [walk](../../../../../../functions/src/llm/provider/runtime_metrics/walk.md)
- [from_samples](../../../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_samples.md)

# Called by

- [fetch](../../../../../../functions/src/llm/provider/runtime_metrics/fetch.md)
- [json_metrics_are_read_by_name_at_any_depth](../../../../../../functions/src/llm/provider/runtime_metrics/json_metrics_are_read_by_name_at_any_depth.md)
- [missing_metrics_are_unknown_never_zero](../../../../../../functions/src/llm/provider/runtime_metrics/missing_metrics_are_unknown_never_zero.md)
- [the_two_forms_are_combined_first_one_wins](../../../../../../functions/src/llm/provider/runtime_metrics/the_two_forms_are_combined_first_one_wins.md)
- [the_expert_hit_rate_is_never_labelled_a_cache_rate](../../../../../../functions/src/llm/provider/runtime_metrics/the_expert_hit_rate_is_never_labelled_a_cache_rate.md)