---
type: Rust Function
title: held_back_text_is_released_when_the_reply_fails
resource: src/llm/provider/openai.rs#L2280-L2297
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
  - target: functions/src/llm/provider/openai/OpenAIStreamState/with_strict
    resolved_by: tree-sitter
    confidence: exact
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
  - target: functions/src/llm/provider/openai/OpenAIStreamState/finish_checked
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn held_back_text_is_released_when_the_reply_fails()`

# Calls

- [new](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/new.md)
- [with_strict](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/with_strict.md)
- [with_recovery](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/with_recovery.md)
- [offered](../../../../../functions/src/llm/provider/openai/offered.md)
- [on_bytes](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_bytes.md)
- [sse](../../../../../functions/src/llm/provider/openai/sse.md)
- [finish_checked](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/finish_checked.md)