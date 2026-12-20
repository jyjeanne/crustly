---
type: Rust Method
title: time_to_first_token_ms
resource: src/llm/provider/types.rs#L362-L365
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/types/prefill_speed_needs_a_count_and_a_duration
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/render/render_model_info
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn time_to_first_token_ms(&self) -> Option<u64>`

# Called by

- [prefill_speed_needs_a_count_and_a_duration](../../../../../../functions/src/llm/provider/types/prefill_speed_needs_a_count_and_a_duration.md)
- [render_model_info](../../../../../../functions/src/tui/render/render_model_info.md)