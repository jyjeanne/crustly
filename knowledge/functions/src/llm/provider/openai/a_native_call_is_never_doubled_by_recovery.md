---
type: Rust Function
title: a_native_call_is_never_doubled_by_recovery
resource: src/llm/provider/openai.rs#L2343-L2363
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
  - target: functions/src/llm/provider/openai/OpenAIStreamState/with_recovery
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/offered
    resolved_by: tree-sitter
    confidence: exact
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

`fn a_native_call_is_never_doubled_by_recovery()`

# Calls

- [new](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/new.md)
- [with_recovery](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/with_recovery.md)
- [offered](../../../../../functions/src/llm/provider/openai/offered.md)
- [on_bytes](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_bytes.md)
- [sse](../../../../../functions/src/llm/provider/openai/sse.md)
- [finish](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/finish.md)