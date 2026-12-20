---
type: Rust Module
title: runtime_metrics
resource: src/llm/provider/runtime_metrics.rs#L1-L362
generated:
  by: okf-rs/0.8.0
relationships:
  imports:
  - target: external/reqwest-url
    resolved_by: tree-sitter
    confidence: exact
  - target: external/serde-serialize
    resolved_by: tree-sitter
    confidence: exact
  - target: external/serde-json-value
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-collections-btreemap
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-time-duration
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super
    resolved_by: tree-sitter
    confidence: exact
  - target: external/serde-json-json
    resolved_by: tree-sitter
    confidence: exact
  member_of:
  - target: packages/crustly
    resolved_by: tree-sitter
    confidence: exact
---

# Contains

- [RuntimeMetrics](../../../../classes/src/llm/provider/runtime_metrics/RuntimeMetrics.md)
- [base_name](../../../../functions/src/llm/provider/runtime_metrics/base_name.md)
- [from_samples](../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_samples.md)
- [from_json](../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_json.md)
- [walk](../../../../functions/src/llm/provider/runtime_metrics/walk.md)
- [from_prometheus](../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_prometheus.md)
- [or](../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/or.md)
- [is_empty](../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/is_empty.md)
- [number](../../../../functions/src/llm/provider/runtime_metrics/number.md)
- [size](../../../../functions/src/llm/provider/runtime_metrics/size.md)
- [fmt](../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/std-fmt-display/fmt.md)
- [MetricsUnavailable](../../../../classes/src/llm/provider/runtime_metrics/MetricsUnavailable.md)
- [fmt](../../../../functions/src/llm/provider/runtime_metrics/MetricsUnavailable/std-fmt-display/fmt.md)
- [get_text](../../../../functions/src/llm/provider/runtime_metrics/get_text.md)
- [fetch](../../../../functions/src/llm/provider/runtime_metrics/fetch.md)
- [json_metrics_are_read_by_name_at_any_depth](../../../../functions/src/llm/provider/runtime_metrics/json_metrics_are_read_by_name_at_any_depth.md)
- [missing_metrics_are_unknown_never_zero](../../../../functions/src/llm/provider/runtime_metrics/missing_metrics_are_unknown_never_zero.md)
- [prometheus_text_is_parsed_with_labels_comments_and_counters](../../../../functions/src/llm/provider/runtime_metrics/prometheus_text_is_parsed_with_labels_comments_and_counters.md)
- [impossible_prefix_counters_are_ignored](../../../../functions/src/llm/provider/runtime_metrics/impossible_prefix_counters_are_ignored.md)
- [the_two_forms_are_combined_first_one_wins](../../../../functions/src/llm/provider/runtime_metrics/the_two_forms_are_combined_first_one_wins.md)
- [the_expert_hit_rate_is_never_labelled_a_cache_rate](../../../../functions/src/llm/provider/runtime_metrics/the_expert_hit_rate_is_never_labelled_a_cache_rate.md)

# Imports

- `reqwest::Url`
- `serde::Serialize`
- `serde_json::Value`
- `std::collections::BTreeMap`
- `std::time::Duration`
- `super::*`
- `serde_json::json`

# Member of

- [crustly](../../../../packages/crustly.md)