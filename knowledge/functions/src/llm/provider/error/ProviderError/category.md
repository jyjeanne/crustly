---
type: Rust Method
title: category
resource: src/llm/provider/error.rs#L134-L173
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/error/ProviderError/is_context_overflow
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/error/categories_follow_status_and_kind
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/fr05_response_header_timeout
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac13_eof_without_completion_signal_is_incomplete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/protocol_errors_in_the_stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac07_duplicate_ids_and_nameless_calls_are_refused
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/non_streaming_duplicate_tool_call_ids_are_refused
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac10_ac12_status_mapping_without_retry
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/connection_refused_is_not_retried
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs06_runtime_restart
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs07_authentication
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs14_host_check_and_overflow_bodies
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn category(&self) -> ErrorCategory`

# Calls

- [is_context_overflow](../../../../../../functions/src/llm/provider/error/ProviderError/is_context_overflow.md)

# Called by

- [categories_follow_status_and_kind](../../../../../../functions/src/llm/provider/error/categories_follow_status_and_kind.md)
- [fr05_response_header_timeout](../../../../../../functions/tests/openai_compatible_test/fr05_response_header_timeout.md)
- [ac13_eof_without_completion_signal_is_incomplete](../../../../../../functions/tests/openai_compatible_test/ac13_eof_without_completion_signal_is_incomplete.md)
- [protocol_errors_in_the_stream](../../../../../../functions/tests/openai_compatible_test/protocol_errors_in_the_stream.md)
- [ac07_duplicate_ids_and_nameless_calls_are_refused](../../../../../../functions/tests/openai_compatible_test/ac07_duplicate_ids_and_nameless_calls_are_refused.md)
- [non_streaming_duplicate_tool_call_ids_are_refused](../../../../../../functions/tests/openai_compatible_test/non_streaming_duplicate_tool_call_ids_are_refused.md)
- [ac10_ac12_status_mapping_without_retry](../../../../../../functions/tests/openai_compatible_test/ac10_ac12_status_mapping_without_retry.md)
- [connection_refused_is_not_retried](../../../../../../functions/tests/openai_compatible_test/connection_refused_is_not_retried.md)
- [rs06_runtime_restart](../../../../../../functions/tests/strata_real_test/rs06_runtime_restart.md)
- [rs07_authentication](../../../../../../functions/tests/strata_real_test/rs07_authentication.md)
- [rs14_host_check_and_overflow_bodies](../../../../../../functions/tests/strata_real_test/rs14_host_check_and_overflow_bodies.md)