---
type: Rust Module
title: openai_compatible_test
resource: tests/openai_compatible_test.rs#L1-L1500
generated:
  by: okf-rs/0.8.0
relationships:
  imports:
  - target: external/crustly-config-config
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crustly-llm-provider-openai-compatible-self-as-oc-authstate-doctortarget-health-hostcheck-httptimeouts-inferencestate-reachability
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crustly-llm-provider-create-named-provider-create-provider-contentblock-contentdelta-errorcategory-llmrequest-message-openaiprovider-provider-providererror-streamevent-tool
    resolved_by: tree-sitter
    confidence: exact
  - target: external/futures-streamext
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-sync-atomic-atomicbool-atomicusize-ordering
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-sync-arc-mutex
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-time-duration-instant
    resolved_by: tree-sitter
    confidence: exact
  - target: external/tokio-io-asyncreadext-asyncwriteext
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crustly-llm-provider-runtime-metrics
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crustly-llm-provider-capability-cap
    resolved_by: tree-sitter
    confidence: exact
  member_of:
  - target: packages/crustly
    resolved_by: tree-sitter
    confidence: exact
---

# Contains

- [Step](../../classes/tests/openai_compatible_test/Step.md)
- [Reply](../../classes/tests/openai_compatible_test/Reply.md)
- [json](../../functions/tests/openai_compatible_test/Reply/json.md)
- [sse](../../functions/tests/openai_compatible_test/Reply/sse.md)
- [header](../../functions/tests/openai_compatible_test/Reply/header.md)
- [Recorded](../../classes/tests/openai_compatible_test/Recorded.md)
- [Server](../../classes/tests/openai_compatible_test/Server.md)
- [chat_url](../../functions/tests/openai_compatible_test/Server/chat_url.md)
- [last](../../functions/tests/openai_compatible_test/Server/last.md)
- [hits](../../functions/tests/openai_compatible_test/Server/hits.md)
- [serve](../../functions/tests/openai_compatible_test/serve.md)
- [read_request](../../functions/tests/openai_compatible_test/read_request.md)
- [timeouts](../../functions/tests/openai_compatible_test/timeouts.md)
- [instance](../../functions/tests/openai_compatible_test/instance.md)
- [instance_with](../../functions/tests/openai_compatible_test/instance_with.md)
- [request](../../functions/tests/openai_compatible_test/request.md)
- [tool](../../functions/tests/openai_compatible_test/tool.md)
- [data](../../functions/tests/openai_compatible_test/data.md)
- [text_chunk](../../functions/tests/openai_compatible_test/text_chunk.md)
- [finish_chunk](../../functions/tests/openai_compatible_test/finish_chunk.md)
- [done](../../functions/tests/openai_compatible_test/done.md)
- [completion](../../functions/tests/openai_compatible_test/completion.md)
- [collect](../../functions/tests/openai_compatible_test/collect.md)
- [text_of](../../functions/tests/openai_compatible_test/text_of.md)
- [thinking_of](../../functions/tests/openai_compatible_test/thinking_of.md)
- [tool_uses](../../functions/tests/openai_compatible_test/tool_uses.md)
- [ac04_bearer_header_only_with_a_key](../../functions/tests/openai_compatible_test/ac04_bearer_header_only_with_a_key.md)
- [ac14_request_carries_no_strata_fields](../../functions/tests/openai_compatible_test/ac14_request_carries_no_strata_fields.md)
- [keys](../../functions/tests/openai_compatible_test/keys.md)
- [ut05_non_streaming_reply_with_unknown_fields](../../functions/tests/openai_compatible_test/ut05_non_streaming_reply_with_unknown_fields.md)
- [ac01_legacy_v1_base_url_reaches_chat_completions_with_its_key](../../functions/tests/openai_compatible_test/ac01_legacy_v1_base_url_reaches_chat_completions_with_its_key.md)
- [ac03_instance_does_not_displace_cloud_openai](../../functions/tests/openai_compatible_test/ac03_instance_does_not_displace_cloud_openai.md)
- [invalid_instance_configuration_is_refused](../../functions/tests/openai_compatible_test/invalid_instance_configuration_is_refused.md)
- [ac16_context_window_discovery_and_clamping](../../functions/tests/openai_compatible_test/ac16_context_window_discovery_and_clamping.md)
- [discovery_failure_leaves_the_configured_window](../../functions/tests/openai_compatible_test/discovery_failure_leaves_the_configured_window.md)
- [ac05_streaming_reply_is_decoded_incrementally](../../functions/tests/openai_compatible_test/ac05_streaming_reply_is_decoded_incrementally.md)
- [ac05_first_text_arrives_before_completion](../../functions/tests/openai_compatible_test/ac05_first_text_arrives_before_completion.md)
- [ac06_keep_alives_reset_the_idle_timer_and_a_stall_times_out](../../functions/tests/openai_compatible_test/ac06_keep_alives_reset_the_idle_timer_and_a_stall_times_out.md)
- [fr05_response_header_timeout](../../functions/tests/openai_compatible_test/fr05_response_header_timeout.md)
- [ac13_eof_without_completion_signal_is_incomplete](../../functions/tests/openai_compatible_test/ac13_eof_without_completion_signal_is_incomplete.md)
- [eof_after_finish_reason_is_complete](../../functions/tests/openai_compatible_test/eof_after_finish_reason_is_complete.md)
- [protocol_errors_in_the_stream](../../functions/tests/openai_compatible_test/protocol_errors_in_the_stream.md)
- [missing_content_type_is_accepted](../../functions/tests/openai_compatible_test/missing_content_type_is_accepted.md)
- [call_delta](../../functions/tests/openai_compatible_test/call_delta.md)
- [ac07_tool_calls_are_assembled_from_fragments](../../functions/tests/openai_compatible_test/ac07_tool_calls_are_assembled_from_fragments.md)
- [ac07_invalid_arguments_stay_invalid_and_missing_ids_are_filled](../../functions/tests/openai_compatible_test/ac07_invalid_arguments_stay_invalid_and_missing_ids_are_filled.md)
- [ac07_duplicate_ids_and_nameless_calls_are_refused](../../functions/tests/openai_compatible_test/ac07_duplicate_ids_and_nameless_calls_are_refused.md)
- [rejected_tool_calls_returned_as_text_stay_text](../../functions/tests/openai_compatible_test/rejected_tool_calls_returned_as_text_stay_text.md)
- [non_streaming_duplicate_tool_call_ids_are_refused](../../functions/tests/openai_compatible_test/non_streaming_duplicate_tool_call_ids_are_refused.md)
- [ac10_ac12_status_mapping_without_retry](../../functions/tests/openai_compatible_test/ac10_ac12_status_mapping_without_retry.md)
- [connection_refused_is_not_retried](../../functions/tests/openai_compatible_test/connection_refused_is_not_retried.md)
- [legacy_provider_still_retries_server_errors](../../functions/tests/openai_compatible_test/legacy_provider_still_retries_server_errors.md)
- [redirects_are_not_followed](../../functions/tests/openai_compatible_test/redirects_are_not_followed.md)
- [ac11_dropping_the_stream_closes_the_connection](../../functions/tests/openai_compatible_test/ac11_dropping_the_stream_closes_the_connection.md)
- [target](../../functions/tests/openai_compatible_test/target.md)
- [ac17_connection_diagnostic](../../functions/tests/openai_compatible_test/ac17_connection_diagnostic.md)
- [doctor_output_never_contains_the_key](../../functions/tests/openai_compatible_test/doctor_output_never_contains_the_key.md)
- [doctor_spares_a_sleeping_server_and_reports_a_fingerprint](../../functions/tests/openai_compatible_test/doctor_spares_a_sleeping_server_and_reports_a_fingerprint.md)
- [completion_body](../../functions/tests/openai_compatible_test/completion_body.md)
- [ut12_json_metrics_are_read_and_missing_ones_stay_unknown](../../functions/tests/openai_compatible_test/ut12_json_metrics_are_read_and_missing_ones_stay_unknown.md)
- [ut12_prometheus_metrics_are_read](../../functions/tests/openai_compatible_test/ut12_prometheus_metrics_are_read.md)
- [ac20_a_metrics_failure_never_reaches_inference](../../functions/tests/openai_compatible_test/ac20_a_metrics_failure_never_reaches_inference.md)
- [ut11_doctor_reports_template_capabilities_with_provenance](../../functions/tests/openai_compatible_test/ut11_doctor_reports_template_capabilities_with_provenance.md)

# Imports

- `crustly::config::Config`
- `crustly::llm::provider::openai_compatible::{
    self as oc, AuthState, DoctorTarget, Health, HostCheck, HttpTimeouts, InferenceState,
    Reachability,
}`
- `crustly::llm::provider::{
    create_named_provider, create_provider, ContentBlock, ContentDelta, ErrorCategory, LLMRequest,
    Message, OpenAIProvider, Provider, ProviderError, StreamEvent, Tool,
}`
- `futures::StreamExt`
- `std::sync::atomic::{AtomicBool, AtomicUsize, Ordering}`
- `std::sync::{Arc, Mutex}`
- `std::time::{Duration, Instant}`
- `tokio::io::{AsyncReadExt, AsyncWriteExt}`
- `crustly::llm::provider::runtime_metrics`
- `crustly::llm::provider::capability::Cap`

# Member of

- [crustly](../../packages/crustly.md)