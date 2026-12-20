---
type: Rust Function
title: serve
resource: tests/openai_compatible_test.rs#L103-L174
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/credentials/Captured/std-io-write/flush
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_agentic_test/Workspace/read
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
  - target: functions/tests/openai_compatible_test/ac01_legacy_v1_base_url_reaches_chat_completions_with_its_key
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac16_context_window_discovery_and_clamping
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/discovery_failure_leaves_the_configured_window
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac05_streaming_reply_is_decoded_incrementally
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac05_first_text_arrives_before_completion
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac06_keep_alives_reset_the_idle_timer_and_a_stall_times_out
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/fr05_response_header_timeout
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
  - target: functions/tests/openai_compatible_test/legacy_provider_still_retries_server_errors
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/redirects_are_not_followed
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac11_dropping_the_stream_closes_the_connection
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac17_connection_diagnostic
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/doctor_output_never_contains_the_key
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/doctor_spares_a_sleeping_server_and_reports_a_fingerprint
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ut12_json_metrics_are_read_and_missing_ones_stay_unknown
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ut12_prometheus_metrics_are_read
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac20_a_metrics_failure_never_reaches_inference
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ut11_doctor_reports_template_capabilities_with_provenance
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn serve(handler: impl Fn(&str) -> Reply + Send + Sync + 'static) -> Server`

# Calls

- [flush](../../../functions/src/config/credentials/Captured/std-io-write/flush.md)
- [read](../../../functions/tests/strata_agentic_test/Workspace/read.md)

# Called by

- [ac04_bearer_header_only_with_a_key](../../../functions/tests/openai_compatible_test/ac04_bearer_header_only_with_a_key.md)
- [ac14_request_carries_no_strata_fields](../../../functions/tests/openai_compatible_test/ac14_request_carries_no_strata_fields.md)
- [ut05_non_streaming_reply_with_unknown_fields](../../../functions/tests/openai_compatible_test/ut05_non_streaming_reply_with_unknown_fields.md)
- [ac01_legacy_v1_base_url_reaches_chat_completions_with_its_key](../../../functions/tests/openai_compatible_test/ac01_legacy_v1_base_url_reaches_chat_completions_with_its_key.md)
- [ac16_context_window_discovery_and_clamping](../../../functions/tests/openai_compatible_test/ac16_context_window_discovery_and_clamping.md)
- [discovery_failure_leaves_the_configured_window](../../../functions/tests/openai_compatible_test/discovery_failure_leaves_the_configured_window.md)
- [ac05_streaming_reply_is_decoded_incrementally](../../../functions/tests/openai_compatible_test/ac05_streaming_reply_is_decoded_incrementally.md)
- [ac05_first_text_arrives_before_completion](../../../functions/tests/openai_compatible_test/ac05_first_text_arrives_before_completion.md)
- [ac06_keep_alives_reset_the_idle_timer_and_a_stall_times_out](../../../functions/tests/openai_compatible_test/ac06_keep_alives_reset_the_idle_timer_and_a_stall_times_out.md)
- [fr05_response_header_timeout](../../../functions/tests/openai_compatible_test/fr05_response_header_timeout.md)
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
- [legacy_provider_still_retries_server_errors](../../../functions/tests/openai_compatible_test/legacy_provider_still_retries_server_errors.md)
- [redirects_are_not_followed](../../../functions/tests/openai_compatible_test/redirects_are_not_followed.md)
- [ac11_dropping_the_stream_closes_the_connection](../../../functions/tests/openai_compatible_test/ac11_dropping_the_stream_closes_the_connection.md)
- [ac17_connection_diagnostic](../../../functions/tests/openai_compatible_test/ac17_connection_diagnostic.md)
- [doctor_output_never_contains_the_key](../../../functions/tests/openai_compatible_test/doctor_output_never_contains_the_key.md)
- [doctor_spares_a_sleeping_server_and_reports_a_fingerprint](../../../functions/tests/openai_compatible_test/doctor_spares_a_sleeping_server_and_reports_a_fingerprint.md)
- [ut12_json_metrics_are_read_and_missing_ones_stay_unknown](../../../functions/tests/openai_compatible_test/ut12_json_metrics_are_read_and_missing_ones_stay_unknown.md)
- [ut12_prometheus_metrics_are_read](../../../functions/tests/openai_compatible_test/ut12_prometheus_metrics_are_read.md)
- [ac20_a_metrics_failure_never_reaches_inference](../../../functions/tests/openai_compatible_test/ac20_a_metrics_failure_never_reaches_inference.md)
- [ut11_doctor_reports_template_capabilities_with_provenance](../../../functions/tests/openai_compatible_test/ut11_doctor_reports_template_capabilities_with_provenance.md)