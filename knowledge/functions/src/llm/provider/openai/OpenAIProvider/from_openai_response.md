---
type: Rust Method
title: from_openai_response
resource: src/llm/provider/openai.rs#L525-L683
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai/OpenAIProvider/is_strict
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/events/EventHandler/next
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/types/extract_think_tags
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/recovers_printed_calls
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/tool_call_recovery/tool_call_from_content
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/parse_tool_arguments
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/usage_with_timings
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/complete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/a_printed_call_is_recovered_from_a_complete_reply
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn from_openai_response( &self, response: OpenAIResponse, offered: &[Tool], ) -> Result<LLMResponse>`

# Calls

- [is_strict](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/is_strict.md)
- [next](../../../../../../functions/src/tui/events/EventHandler/next.md)
- [extract_think_tags](../../../../../../functions/src/llm/provider/types/extract_think_tags.md)
- [recovers_printed_calls](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/recovers_printed_calls.md)
- [tool_call_from_content](../../../../../../functions/src/llm/provider/tool_call_recovery/tool_call_from_content.md)
- [parse_tool_arguments](../../../../../../functions/src/llm/provider/openai/parse_tool_arguments.md)
- [usage_with_timings](../../../../../../functions/src/llm/provider/openai/usage_with_timings.md)

# Called by

- [complete](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/complete.md)
- [a_printed_call_is_recovered_from_a_complete_reply](../../../../../../functions/src/llm/provider/openai/a_printed_call_is_recovered_from_a_complete_reply.md)