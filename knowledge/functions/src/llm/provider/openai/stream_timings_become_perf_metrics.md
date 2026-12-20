---
type: Rust Function
title: stream_timings_become_perf_metrics
resource: src/llm/provider/openai.rs#L2428-L2454
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai/OpenAIStreamState/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai/OpenAIStreamState/on_bytes
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/sse
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/finish
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/types/PerfMetrics/tokens_per_second
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn stream_timings_become_perf_metrics()`

# Calls

- [new](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/new.md)
- [on_bytes](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_bytes.md)
- [sse](../../../../../functions/src/llm/provider/openai/sse.md)
- [finish](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/finish.md)
- [tokens_per_second](../../../../../functions/src/llm/provider/types/PerfMetrics/tokens_per_second.md)