---
type: Rust Method
title: complete
resource: src/llm/provider/openai.rs#L841-L912
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai/OpenAIProvider/to_openai_request
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/is_strict
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/retry/retry_with_backoff
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/send
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/headers
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/Reply/json
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/ollama_models/PullProgress/is_success
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/handle_error
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai/OpenAIProvider/read_json
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/from_openai_response
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/azure/AzureOpenAIProvider/provider/complete
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/ac04_bearer_header_only_with_a_key
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/ac14_request_carries_no_strata_fields
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/ut05_non_streaming_reply_with_unknown_fields
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/discovery_failure_leaves_the_configured_window
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/fr05_response_header_timeout
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/non_streaming_duplicate_tool_call_ids_are_refused
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/ac10_ac12_status_mapping_without_retry
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/connection_refused_is_not_retried
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/ac20_a_metrics_failure_never_reaches_inference
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/legacy_provider_still_retries_server_errors
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/redirects_are_not_followed
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`async fn complete(&self, request: LLMRequest) -> Result<LLMResponse>`

# Calls

- [to_openai_request](../../../../../../../functions/src/llm/provider/openai/OpenAIProvider/to_openai_request.md)
- [is_strict](../../../../../../../functions/src/llm/provider/openai/OpenAIProvider/is_strict.md)
- [retry_with_backoff](../../../../../../../functions/src/llm/provider/retry/retry_with_backoff.md)
- [send](../../../../../../../functions/src/llm/provider/openai/OpenAIProvider/send.md)
- [headers](../../../../../../../functions/src/llm/provider/openai/OpenAIProvider/headers.md)
- [json](../../../../../../../functions/tests/openai_compatible_test/Reply/json.md)
- [is_success](../../../../../../../functions/src/llm/provider/ollama_models/PullProgress/is_success.md)
- [handle_error](../../../../../../../functions/src/llm/provider/openai/OpenAIProvider/handle_error.md)
- [read_json](../../../../../../../functions/src/llm/provider/openai/OpenAIProvider/read_json.md)
- [from_openai_response](../../../../../../../functions/src/llm/provider/openai/OpenAIProvider/from_openai_response.md)

# Called by

- [complete](../../../../../../../functions/src/llm/provider/azure/AzureOpenAIProvider/provider/complete.md)
- [ac04_bearer_header_only_with_a_key](../../../../../../../functions/tests/openai_compatible_test/ac04_bearer_header_only_with_a_key.md)
- [ac14_request_carries_no_strata_fields](../../../../../../../functions/tests/openai_compatible_test/ac14_request_carries_no_strata_fields.md)
- [ut05_non_streaming_reply_with_unknown_fields](../../../../../../../functions/tests/openai_compatible_test/ut05_non_streaming_reply_with_unknown_fields.md)
- [discovery_failure_leaves_the_configured_window](../../../../../../../functions/tests/openai_compatible_test/discovery_failure_leaves_the_configured_window.md)
- [fr05_response_header_timeout](../../../../../../../functions/tests/openai_compatible_test/fr05_response_header_timeout.md)
- [non_streaming_duplicate_tool_call_ids_are_refused](../../../../../../../functions/tests/openai_compatible_test/non_streaming_duplicate_tool_call_ids_are_refused.md)
- [ac10_ac12_status_mapping_without_retry](../../../../../../../functions/tests/openai_compatible_test/ac10_ac12_status_mapping_without_retry.md)
- [connection_refused_is_not_retried](../../../../../../../functions/tests/openai_compatible_test/connection_refused_is_not_retried.md)
- [ac20_a_metrics_failure_never_reaches_inference](../../../../../../../functions/tests/openai_compatible_test/ac20_a_metrics_failure_never_reaches_inference.md)
- [legacy_provider_still_retries_server_errors](../../../../../../../functions/tests/openai_compatible_test/legacy_provider_still_retries_server_errors.md)
- [redirects_are_not_followed](../../../../../../../functions/tests/openai_compatible_test/redirects_are_not_followed.md)