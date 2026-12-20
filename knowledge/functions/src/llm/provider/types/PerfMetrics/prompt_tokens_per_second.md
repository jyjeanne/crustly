---
type: Rust Method
title: prompt_tokens_per_second
resource: src/llm/provider/types.rs#L353-L357
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai_compatible/reply_timings_are_read_tolerantly
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/types/prefill_speed_needs_a_count_and_a_duration
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/render/render_perf_footer
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/render/render_model_info
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn prompt_tokens_per_second(&self) -> Option<f64>`

# Called by

- [reply_timings_are_read_tolerantly](../../../../../../functions/src/llm/provider/openai_compatible/reply_timings_are_read_tolerantly.md)
- [prefill_speed_needs_a_count_and_a_duration](../../../../../../functions/src/llm/provider/types/prefill_speed_needs_a_count_and_a_duration.md)
- [render_perf_footer](../../../../../../functions/src/tui/render/render_perf_footer.md)
- [render_model_info](../../../../../../functions/src/tui/render/render_model_info.md)