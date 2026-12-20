---
type: Rust Function
title: base_name
resource: src/llm/provider/runtime_metrics.rs#L42-L45
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/tui/events/EventHandler/next
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_samples
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn base_name(name: &str) -> &str`

# Calls

- [next](../../../../../functions/src/tui/events/EventHandler/next.md)

# Called by

- [from_samples](../../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_samples.md)