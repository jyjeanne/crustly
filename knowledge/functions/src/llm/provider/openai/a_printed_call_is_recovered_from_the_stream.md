---
type: Rust Function
title: a_printed_call_is_recovered_from_the_stream
resource: src/llm/provider/openai.rs#L2251-L2275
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
  - target: functions/src/llm/provider/openai/OpenAIStreamState/finish
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`fn a_printed_call_is_recovered_from_the_stream()`

# Calls

- [new](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/new.md)
- [with_recovery](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/with_recovery.md)
- [offered](../../../../../functions/src/llm/provider/openai/offered.md)
- [finish](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/finish.md)