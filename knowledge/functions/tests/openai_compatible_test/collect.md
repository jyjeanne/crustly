---
type: Rust Function
title: collect
resource: tests/openai_compatible_test.rs#L296-L312
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/stream
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/tui/events/EventHandler/next
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/tests/openai_compatible_test/ac05_streaming_reply_is_decoded_incrementally
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac06_keep_alives_reset_the_idle_timer_and_a_stall_times_out
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac13_eof_without_completion_signal_is_incomplete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/eof_after_finish_reason_is_complete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/protocol_errors_in_the_stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/missing_content_type_is_accepted
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac07_tool_calls_are_assembled_from_fragments
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac07_invalid_arguments_stay_invalid_and_missing_ids_are_filled
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac07_duplicate_ids_and_nameless_calls_are_refused
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/rejected_tool_calls_returned_as_text_stay_text
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac10_ac12_status_mapping_without_retry
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac11_dropping_the_stream_closes_the_connection
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn collect( provider: &OpenAIProvider, req: LLMRequest, ) -> (Vec<StreamEvent>, Option<ProviderError>)`

# Calls

- [stream](../../../functions/src/llm/provider/openai/OpenAIProvider/provider/stream.md)
- [next](../../../functions/src/tui/events/EventHandler/next.md)

# Called by

- [ac05_streaming_reply_is_decoded_incrementally](../../../functions/tests/openai_compatible_test/ac05_streaming_reply_is_decoded_incrementally.md)
- [ac06_keep_alives_reset_the_idle_timer_and_a_stall_times_out](../../../functions/tests/openai_compatible_test/ac06_keep_alives_reset_the_idle_timer_and_a_stall_times_out.md)
- [ac13_eof_without_completion_signal_is_incomplete](../../../functions/tests/openai_compatible_test/ac13_eof_without_completion_signal_is_incomplete.md)
- [eof_after_finish_reason_is_complete](../../../functions/tests/openai_compatible_test/eof_after_finish_reason_is_complete.md)
- [protocol_errors_in_the_stream](../../../functions/tests/openai_compatible_test/protocol_errors_in_the_stream.md)
- [missing_content_type_is_accepted](../../../functions/tests/openai_compatible_test/missing_content_type_is_accepted.md)
- [ac07_tool_calls_are_assembled_from_fragments](../../../functions/tests/openai_compatible_test/ac07_tool_calls_are_assembled_from_fragments.md)
- [ac07_invalid_arguments_stay_invalid_and_missing_ids_are_filled](../../../functions/tests/openai_compatible_test/ac07_invalid_arguments_stay_invalid_and_missing_ids_are_filled.md)
- [ac07_duplicate_ids_and_nameless_calls_are_refused](../../../functions/tests/openai_compatible_test/ac07_duplicate_ids_and_nameless_calls_are_refused.md)
- [rejected_tool_calls_returned_as_text_stay_text](../../../functions/tests/openai_compatible_test/rejected_tool_calls_returned_as_text_stay_text.md)
- [ac10_ac12_status_mapping_without_retry](../../../functions/tests/openai_compatible_test/ac10_ac12_status_mapping_without_retry.md)
- [ac11_dropping_the_stream_closes_the_connection](../../../functions/tests/openai_compatible_test/ac11_dropping_the_stream_closes_the_connection.md)