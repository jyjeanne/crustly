---
type: Rust Function
title: prefill_speed_needs_a_count_and_a_duration
resource: src/llm/provider/types.rs#L587-L604
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/types/PerfMetrics/prompt_tokens_per_second
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/types/PerfMetrics/time_to_first_token_ms
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn prefill_speed_needs_a_count_and_a_duration()`

# Calls

- [prompt_tokens_per_second](../../../../../functions/src/llm/provider/types/PerfMetrics/prompt_tokens_per_second.md)
- [time_to_first_token_ms](../../../../../functions/src/llm/provider/types/PerfMetrics/time_to_first_token_ms.md)