---
type: Rust Method
title: finish_checked
resource: src/llm/provider/openai.rs#L1652-L1686
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/sse/SseDecoder/finish
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai/OpenAIStreamState/on_items
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/failed
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/check_tool_calls
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/closing_events
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/finish
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/held_back_text_is_released_when_the_reply_fails
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn finish_checked(mut self) -> Vec<Result<StreamEvent>>`

# Calls

- [finish](../../../../../../functions/src/llm/provider/sse/SseDecoder/finish.md)
- [on_items](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_items.md)
- [take](../../../../../../functions/src/llm/agent/service/PartialReply/take.md)
- [failed](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/failed.md)
- [check_tool_calls](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/check_tool_calls.md)
- [closing_events](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/closing_events.md)

# Called by

- [stream](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/stream.md)
- [finish](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/finish.md)
- [held_back_text_is_released_when_the_reply_fails](../../../../../../functions/src/llm/provider/openai/held_back_text_is_released_when_the_reply_fails.md)