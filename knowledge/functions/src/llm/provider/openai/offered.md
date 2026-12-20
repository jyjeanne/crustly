---
type: Rust Function
title: offered
resource: src/llm/provider/openai.rs#L2211-L2217
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai/a_printed_call_is_recovered_from_the_stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/held_back_text_is_released_when_the_reply_fails
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/prose_is_not_held_back
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/json_that_is_not_an_offered_call_stays_text
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/a_native_call_is_never_doubled_by_recovery
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/a_printed_call_is_recovered_from_a_complete_reply
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn offered() -> Vec<Tool>`

# Called by

- [a_printed_call_is_recovered_from_the_stream](../../../../../functions/src/llm/provider/openai/a_printed_call_is_recovered_from_the_stream.md)
- [held_back_text_is_released_when_the_reply_fails](../../../../../functions/src/llm/provider/openai/held_back_text_is_released_when_the_reply_fails.md)
- [prose_is_not_held_back](../../../../../functions/src/llm/provider/openai/prose_is_not_held_back.md)
- [json_that_is_not_an_offered_call_stays_text](../../../../../functions/src/llm/provider/openai/json_that_is_not_an_offered_call_stays_text.md)
- [a_native_call_is_never_doubled_by_recovery](../../../../../functions/src/llm/provider/openai/a_native_call_is_never_doubled_by_recovery.md)
- [a_printed_call_is_recovered_from_a_complete_reply](../../../../../functions/src/llm/provider/openai/a_printed_call_is_recovered_from_a_complete_reply.md)