---
type: Rust Function
title: a_printed_call_is_recovered_from_a_complete_reply
resource: src/llm/provider/openai.rs#L2402-L2423
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai/OpenAIProvider/local
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai/OpenAIProvider/from_openai_response
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/reply
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/offered
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`fn a_printed_call_is_recovered_from_a_complete_reply()`

# Calls

- [local](../../../../../functions/src/llm/provider/openai/OpenAIProvider/local.md)
- [from_openai_response](../../../../../functions/src/llm/provider/openai/OpenAIProvider/from_openai_response.md)
- [reply](../../../../../functions/src/llm/provider/openai/reply.md)
- [offered](../../../../../functions/src/llm/provider/openai/offered.md)
- [new](../../../../../functions/src/llm/provider/openai/OpenAIProvider/new.md)