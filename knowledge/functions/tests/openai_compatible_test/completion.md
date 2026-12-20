---
type: Rust Function
title: completion
resource: tests/openai_compatible_test.rs#L283-L293
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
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
  - target: functions/tests/openai_compatible_test/discovery_failure_leaves_the_configured_window
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/non_streaming_duplicate_tool_call_ids_are_refused
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/redirects_are_not_followed
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac17_connection_diagnostic
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/doctor_output_never_contains_the_key
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn completion(content: serde_json::Value) -> serde_json::Value`

# Called by

- [ac04_bearer_header_only_with_a_key](../../../functions/tests/openai_compatible_test/ac04_bearer_header_only_with_a_key.md)
- [ac14_request_carries_no_strata_fields](../../../functions/tests/openai_compatible_test/ac14_request_carries_no_strata_fields.md)
- [ut05_non_streaming_reply_with_unknown_fields](../../../functions/tests/openai_compatible_test/ut05_non_streaming_reply_with_unknown_fields.md)
- [ac01_legacy_v1_base_url_reaches_chat_completions_with_its_key](../../../functions/tests/openai_compatible_test/ac01_legacy_v1_base_url_reaches_chat_completions_with_its_key.md)
- [discovery_failure_leaves_the_configured_window](../../../functions/tests/openai_compatible_test/discovery_failure_leaves_the_configured_window.md)
- [non_streaming_duplicate_tool_call_ids_are_refused](../../../functions/tests/openai_compatible_test/non_streaming_duplicate_tool_call_ids_are_refused.md)
- [redirects_are_not_followed](../../../functions/tests/openai_compatible_test/redirects_are_not_followed.md)
- [ac17_connection_diagnostic](../../../functions/tests/openai_compatible_test/ac17_connection_diagnostic.md)
- [doctor_output_never_contains_the_key](../../../functions/tests/openai_compatible_test/doctor_output_never_contains_the_key.md)