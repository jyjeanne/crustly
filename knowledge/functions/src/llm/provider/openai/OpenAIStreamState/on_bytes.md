---
type: Rust Method
title: on_bytes
resource: src/llm/provider/openai.rs#L1481-L1489
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/sse/SseDecoder/feed
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/on_items
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/text_is_forwarded_once_its_line_is_complete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/fragmented_tool_call_is_assembled_when_done
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/run_stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/held_back_text_is_released_when_the_reply_fails
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/prose_is_not_held_back
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/recovery_is_off_without_offered_tools
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/a_native_call_is_never_doubled_by_recovery
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/a_streamed_call_without_an_id_is_kept
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/stream_timings_become_perf_metrics
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/a_reply_without_timings_has_no_perf_metrics
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/last_line_without_newline_is_parsed_at_the_end
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn on_bytes(&mut self, bytes: &[u8]) -> Vec<StreamEvent>`

# Calls

- [feed](../../../../../../functions/src/llm/provider/sse/SseDecoder/feed.md)
- [on_items](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_items.md)

# Called by

- [stream](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/stream.md)
- [text_is_forwarded_once_its_line_is_complete](../../../../../../functions/src/llm/provider/openai/text_is_forwarded_once_its_line_is_complete.md)
- [fragmented_tool_call_is_assembled_when_done](../../../../../../functions/src/llm/provider/openai/fragmented_tool_call_is_assembled_when_done.md)
- [run_stream](../../../../../../functions/src/llm/provider/openai/run_stream.md)
- [held_back_text_is_released_when_the_reply_fails](../../../../../../functions/src/llm/provider/openai/held_back_text_is_released_when_the_reply_fails.md)
- [prose_is_not_held_back](../../../../../../functions/src/llm/provider/openai/prose_is_not_held_back.md)
- [recovery_is_off_without_offered_tools](../../../../../../functions/src/llm/provider/openai/recovery_is_off_without_offered_tools.md)
- [a_native_call_is_never_doubled_by_recovery](../../../../../../functions/src/llm/provider/openai/a_native_call_is_never_doubled_by_recovery.md)
- [a_streamed_call_without_an_id_is_kept](../../../../../../functions/src/llm/provider/openai/a_streamed_call_without_an_id_is_kept.md)
- [stream_timings_become_perf_metrics](../../../../../../functions/src/llm/provider/openai/stream_timings_become_perf_metrics.md)
- [a_reply_without_timings_has_no_perf_metrics](../../../../../../functions/src/llm/provider/openai/a_reply_without_timings_has_no_perf_metrics.md)
- [last_line_without_newline_is_parsed_at_the_end](../../../../../../functions/src/llm/provider/openai/last_line_without_newline_is_parsed_at_the_end.md)