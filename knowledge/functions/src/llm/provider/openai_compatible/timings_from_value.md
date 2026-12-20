---
type: Rust Function
title: timings_from_value
resource: src/llm/provider/openai_compatible.rs#L317-L345
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai_compatible/reply_timings_are_read_tolerantly
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs12_timings_names
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn timings_from_value(value: &Value) -> Option<ReplyTimings>`

# Called by

- [reply_timings_are_read_tolerantly](../../../../../functions/src/llm/provider/openai_compatible/reply_timings_are_read_tolerantly.md)
- [rs12_timings_names](../../../../../functions/tests/strata_real_test/rs12_timings_names.md)