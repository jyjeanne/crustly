---
type: Rust Function
title: reply_timings_are_read_tolerantly
resource: src/llm/provider/openai_compatible.rs#L1293-L1327
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/timings_from_value
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/types/PerfMetrics/prompt_tokens_per_second
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/types/PerfMetrics/tokens_per_second
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn reply_timings_are_read_tolerantly()`

# Calls

- [timings_from_value](../../../../../functions/src/llm/provider/openai_compatible/timings_from_value.md)
- [prompt_tokens_per_second](../../../../../functions/src/llm/provider/types/PerfMetrics/prompt_tokens_per_second.md)
- [tokens_per_second](../../../../../functions/src/llm/provider/types/PerfMetrics/tokens_per_second.md)