---
type: Rust Function
title: done
resource: tests/openai_compatible_test.rs#L279-L281
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/tests/openai_compatible_test/ac06_keep_alives_reset_the_idle_timer_and_a_stall_times_out
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac05_streaming_reply_is_decoded_incrementally
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac05_first_text_arrives_before_completion
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/fr05_response_header_timeout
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
  - target: functions/tests/openai_compatible_test/ac11_dropping_the_stream_closes_the_connection
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn done() -> Step`

# Called by

- [ac06_keep_alives_reset_the_idle_timer_and_a_stall_times_out](../../../functions/tests/openai_compatible_test/ac06_keep_alives_reset_the_idle_timer_and_a_stall_times_out.md)
- [ac05_streaming_reply_is_decoded_incrementally](../../../functions/tests/openai_compatible_test/ac05_streaming_reply_is_decoded_incrementally.md)
- [ac05_first_text_arrives_before_completion](../../../functions/tests/openai_compatible_test/ac05_first_text_arrives_before_completion.md)
- [fr05_response_header_timeout](../../../functions/tests/openai_compatible_test/fr05_response_header_timeout.md)
- [protocol_errors_in_the_stream](../../../functions/tests/openai_compatible_test/protocol_errors_in_the_stream.md)
- [missing_content_type_is_accepted](../../../functions/tests/openai_compatible_test/missing_content_type_is_accepted.md)
- [ac07_tool_calls_are_assembled_from_fragments](../../../functions/tests/openai_compatible_test/ac07_tool_calls_are_assembled_from_fragments.md)
- [ac07_invalid_arguments_stay_invalid_and_missing_ids_are_filled](../../../functions/tests/openai_compatible_test/ac07_invalid_arguments_stay_invalid_and_missing_ids_are_filled.md)
- [ac07_duplicate_ids_and_nameless_calls_are_refused](../../../functions/tests/openai_compatible_test/ac07_duplicate_ids_and_nameless_calls_are_refused.md)
- [rejected_tool_calls_returned_as_text_stay_text](../../../functions/tests/openai_compatible_test/rejected_tool_calls_returned_as_text_stay_text.md)
- [ac11_dropping_the_stream_closes_the_connection](../../../functions/tests/openai_compatible_test/ac11_dropping_the_stream_closes_the_connection.md)