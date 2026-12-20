---
type: Rust Function
title: a_streamed_call_without_an_id_is_kept
resource: src/llm/provider/openai.rs#L2368-L2387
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
---

# Signature

`fn a_streamed_call_without_an_id_is_kept()`

# Calls

- [new](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/new.md)
- [on_bytes](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_bytes.md)
- [sse](../../../../../functions/src/llm/provider/openai/sse.md)
- [finish](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/finish.md)