---
type: Rust Function
title: instance
resource: tests/openai_compatible_test.rs#L230-L232
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/tests/openai_compatible_test/instance_with
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/tests/openai_compatible_test/ac04_bearer_header_only_with_a_key
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac14_request_carries_no_strata_fields
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ut05_non_streaming_reply_with_unknown_fields
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac05_streaming_reply_is_decoded_incrementally
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac05_first_text_arrives_before_completion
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
  - target: functions/tests/openai_compatible_test/non_streaming_duplicate_tool_call_ids_are_refused
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac10_ac12_status_mapping_without_retry
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac11_dropping_the_stream_closes_the_connection
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac20_a_metrics_failure_never_reaches_inference
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/redirects_are_not_followed
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn instance(server: &Server, key: Option<&str>) -> OpenAIProvider`

# Calls

- [instance_with](../../../functions/tests/openai_compatible_test/instance_with.md)

# Called by

- [ac04_bearer_header_only_with_a_key](../../../functions/tests/openai_compatible_test/ac04_bearer_header_only_with_a_key.md)
- [ac14_request_carries_no_strata_fields](../../../functions/tests/openai_compatible_test/ac14_request_carries_no_strata_fields.md)
- [ut05_non_streaming_reply_with_unknown_fields](../../../functions/tests/openai_compatible_test/ut05_non_streaming_reply_with_unknown_fields.md)
- [ac05_streaming_reply_is_decoded_incrementally](../../../functions/tests/openai_compatible_test/ac05_streaming_reply_is_decoded_incrementally.md)
- [ac05_first_text_arrives_before_completion](../../../functions/tests/openai_compatible_test/ac05_first_text_arrives_before_completion.md)
- [ac13_eof_without_completion_signal_is_incomplete](../../../functions/tests/openai_compatible_test/ac13_eof_without_completion_signal_is_incomplete.md)
- [eof_after_finish_reason_is_complete](../../../functions/tests/openai_compatible_test/eof_after_finish_reason_is_complete.md)
- [protocol_errors_in_the_stream](../../../functions/tests/openai_compatible_test/protocol_errors_in_the_stream.md)
- [missing_content_type_is_accepted](../../../functions/tests/openai_compatible_test/missing_content_type_is_accepted.md)
- [ac07_tool_calls_are_assembled_from_fragments](../../../functions/tests/openai_compatible_test/ac07_tool_calls_are_assembled_from_fragments.md)
- [ac07_invalid_arguments_stay_invalid_and_missing_ids_are_filled](../../../functions/tests/openai_compatible_test/ac07_invalid_arguments_stay_invalid_and_missing_ids_are_filled.md)
- [ac07_duplicate_ids_and_nameless_calls_are_refused](../../../functions/tests/openai_compatible_test/ac07_duplicate_ids_and_nameless_calls_are_refused.md)
- [rejected_tool_calls_returned_as_text_stay_text](../../../functions/tests/openai_compatible_test/rejected_tool_calls_returned_as_text_stay_text.md)
- [non_streaming_duplicate_tool_call_ids_are_refused](../../../functions/tests/openai_compatible_test/non_streaming_duplicate_tool_call_ids_are_refused.md)
- [ac10_ac12_status_mapping_without_retry](../../../functions/tests/openai_compatible_test/ac10_ac12_status_mapping_without_retry.md)
- [ac11_dropping_the_stream_closes_the_connection](../../../functions/tests/openai_compatible_test/ac11_dropping_the_stream_closes_the_connection.md)
- [ac20_a_metrics_failure_never_reaches_inference](../../../functions/tests/openai_compatible_test/ac20_a_metrics_failure_never_reaches_inference.md)
- [redirects_are_not_followed](../../../functions/tests/openai_compatible_test/redirects_are_not_followed.md)