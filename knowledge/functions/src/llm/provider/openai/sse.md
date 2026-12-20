---
type: Rust Function
title: sse
resource: src/llm/provider/openai.rs#L2043-L2045
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai/text_is_forwarded_once_its_line_is_complete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/fragmented_tool_call_is_assembled_when_done
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/text_arrives_before_the_response_is_complete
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
---

# Signature

`fn sse(value: serde_json::Value) -> String`

# Called by

- [text_is_forwarded_once_its_line_is_complete](../../../../../functions/src/llm/provider/openai/text_is_forwarded_once_its_line_is_complete.md)
- [fragmented_tool_call_is_assembled_when_done](../../../../../functions/src/llm/provider/openai/fragmented_tool_call_is_assembled_when_done.md)
- [text_arrives_before_the_response_is_complete](../../../../../functions/src/llm/provider/openai/text_arrives_before_the_response_is_complete.md)
- [run_stream](../../../../../functions/src/llm/provider/openai/run_stream.md)
- [held_back_text_is_released_when_the_reply_fails](../../../../../functions/src/llm/provider/openai/held_back_text_is_released_when_the_reply_fails.md)
- [prose_is_not_held_back](../../../../../functions/src/llm/provider/openai/prose_is_not_held_back.md)
- [recovery_is_off_without_offered_tools](../../../../../functions/src/llm/provider/openai/recovery_is_off_without_offered_tools.md)
- [a_native_call_is_never_doubled_by_recovery](../../../../../functions/src/llm/provider/openai/a_native_call_is_never_doubled_by_recovery.md)
- [a_streamed_call_without_an_id_is_kept](../../../../../functions/src/llm/provider/openai/a_streamed_call_without_an_id_is_kept.md)
- [stream_timings_become_perf_metrics](../../../../../functions/src/llm/provider/openai/stream_timings_become_perf_metrics.md)
- [a_reply_without_timings_has_no_perf_metrics](../../../../../functions/src/llm/provider/openai/a_reply_without_timings_has_no_perf_metrics.md)