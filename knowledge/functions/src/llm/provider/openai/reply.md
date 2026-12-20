---
type: Rust Function
title: reply
resource: src/llm/provider/openai.rs#L2389-L2397
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai/a_printed_call_is_recovered_from_a_complete_reply
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn reply(content: &str) -> OpenAIResponse`

# Called by

- [a_printed_call_is_recovered_from_a_complete_reply](../../../../../functions/src/llm/provider/openai/a_printed_call_is_recovered_from_a_complete_reply.md)