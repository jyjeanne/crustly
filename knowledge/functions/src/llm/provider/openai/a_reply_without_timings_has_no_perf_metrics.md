---
type: Rust Function
title: a_reply_without_timings_has_no_perf_metrics
resource: src/llm/provider/openai.rs#L2458-L2469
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
  - target: functions/src/memory/MemoryStore/all
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn a_reply_without_timings_has_no_perf_metrics()`

# Calls

- [new](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/new.md)
- [on_bytes](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_bytes.md)
- [sse](../../../../../functions/src/llm/provider/openai/sse.md)
- [finish](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/finish.md)
- [all](../../../../../functions/src/memory/MemoryStore/all.md)