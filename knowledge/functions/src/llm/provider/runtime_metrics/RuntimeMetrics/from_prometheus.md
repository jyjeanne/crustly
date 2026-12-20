---
type: Rust Method
title: from_prometheus
resource: src/llm/provider/runtime_metrics.rs#L108-L156
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/memory/MemoryStore/find
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/events/EventHandler/next
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_samples
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/runtime_metrics/fetch
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/prometheus_text_is_parsed_with_labels_comments_and_counters
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/impossible_prefix_counters_are_ignored
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/the_two_forms_are_combined_first_one_wins
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn from_prometheus(text: &str) -> Self`

# Calls

- [find](../../../../../../functions/src/memory/MemoryStore/find.md)
- [next](../../../../../../functions/src/tui/events/EventHandler/next.md)
- [from_samples](../../../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_samples.md)

# Called by

- [fetch](../../../../../../functions/src/llm/provider/runtime_metrics/fetch.md)
- [prometheus_text_is_parsed_with_labels_comments_and_counters](../../../../../../functions/src/llm/provider/runtime_metrics/prometheus_text_is_parsed_with_labels_comments_and_counters.md)
- [impossible_prefix_counters_are_ignored](../../../../../../functions/src/llm/provider/runtime_metrics/impossible_prefix_counters_are_ignored.md)
- [the_two_forms_are_combined_first_one_wins](../../../../../../functions/src/llm/provider/runtime_metrics/the_two_forms_are_combined_first_one_wins.md)