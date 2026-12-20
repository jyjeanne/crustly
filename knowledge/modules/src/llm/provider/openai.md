---
type: Rust Module
title: openai
resource: src/llm/provider/openai.rs#L1-L2470
generated:
  by: okf-rs/0.8.0
relationships:
  imports:
  - target: external/super-error-providererror-result
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super-openai-compatible-self-as-compat-error-message-from-body-error-type-from-body-is-host-check-rejection-sanitize-server-message-contextwindow-httptimeouts
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super-r-trait-provider-providerstream
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super-sse-ssedecoder-sseitem
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super-types
    resolved_by: tree-sitter
    confidence: exact
  - target: external/async-trait-async-trait
    resolved_by: tree-sitter
    confidence: exact
  - target: external/reqwest-client
    resolved_by: tree-sitter
    confidence: exact
  - target: external/serde-deserialize-serialize
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-sync-arc
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-time-duration
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super-retry-retry-with-backoff-retryconfig
    resolved_by: tree-sitter
    confidence: exact
  - target: external/futures-streamext-as
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crate-llm-provider-types-llmrequest-message
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crate-llm-provider-types-contentblock-llmrequest-message-role
    resolved_by: tree-sitter
    confidence: exact
  - target: external/crate-llm-provider-test-support-held-response-server
    resolved_by: tree-sitter
    confidence: exact
  - target: external/serde-json-json
    resolved_by: tree-sitter
    confidence: exact
  member_of:
  - target: packages/crustly
    resolved_by: tree-sitter
    confidence: exact
---

# Contains

- [tool_call_index_in_bounds](../../../../functions/src/llm/provider/openai/tool_call_index_in_bounds.md)
- [AuthStyle](../../../../classes/src/llm/provider/openai/AuthStyle.md)
- [CompatState](../../../../classes/src/llm/provider/openai/CompatState.md)
- [OpenAIProvider](../../../../classes/src/llm/provider/openai/OpenAIProvider.md)
- [new](../../../../functions/src/llm/provider/openai/OpenAIProvider/new.md)
- [local](../../../../functions/src/llm/provider/openai/OpenAIProvider/local.md)
- [with_base_url](../../../../functions/src/llm/provider/openai/OpenAIProvider/with_base_url.md)
- [compatible](../../../../functions/src/llm/provider/openai/OpenAIProvider/compatible.md)
- [recovers_printed_calls](../../../../functions/src/llm/provider/openai/OpenAIProvider/recovers_printed_calls.md)
- [is_strict](../../../../functions/src/llm/provider/openai/OpenAIProvider/is_strict.md)
- [spawn_context_discovery](../../../../functions/src/llm/provider/openai/OpenAIProvider/spawn_context_discovery.md)
- [api_key](../../../../functions/src/llm/provider/openai/OpenAIProvider/api_key.md)
- [send](../../../../functions/src/llm/provider/openai/OpenAIProvider/send.md)
- [with_default_model](../../../../functions/src/llm/provider/openai/OpenAIProvider/with_default_model.md)
- [with_api_key_header](../../../../functions/src/llm/provider/openai/OpenAIProvider/with_api_key_header.md)
- [headers](../../../../functions/src/llm/provider/openai/OpenAIProvider/headers.md)
- [to_openai_request](../../../../functions/src/llm/provider/openai/OpenAIProvider/to_openai_request.md)
- [from_openai_response](../../../../functions/src/llm/provider/openai/OpenAIProvider/from_openai_response.md)
- [handle_error](../../../../functions/src/llm/provider/openai/OpenAIProvider/handle_error.md)
- [explain_status](../../../../functions/src/llm/provider/openai/OpenAIProvider/explain_status.md)
- [read_json](../../../../functions/src/llm/provider/openai/OpenAIProvider/read_json.md)
- [parse_tool_arguments](../../../../functions/src/llm/provider/openai/parse_tool_arguments.md)
- [check_event_stream](../../../../functions/src/llm/provider/openai/check_event_stream.md)
- [complete](../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/complete.md)
- [stream](../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/stream.md)
- [supports_streaming](../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/supports_streaming.md)
- [supports_tools](../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/supports_tools.md)
- [supports_vision](../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/supports_vision.md)
- [name](../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/name.md)
- [is_local](../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/is_local.md)
- [default_model](../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/default_model.md)
- [supported_models](../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/supported_models.md)
- [context_window](../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/context_window.md)
- [calculate_cost](../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/calculate_cost.md)
- [OpenAIRequest](../../../../classes/src/llm/provider/openai/OpenAIRequest.md)
- [OpenAIStreamOptions](../../../../classes/src/llm/provider/openai/OpenAIStreamOptions.md)
- [OpenAIMessage](../../../../classes/src/llm/provider/openai/OpenAIMessage.md)
- [OpenAIToolCall](../../../../classes/src/llm/provider/openai/OpenAIToolCall.md)
- [OpenAIFunctionCall](../../../../classes/src/llm/provider/openai/OpenAIFunctionCall.md)
- [OpenAITool](../../../../classes/src/llm/provider/openai/OpenAITool.md)
- [OpenAIFunction](../../../../classes/src/llm/provider/openai/OpenAIFunction.md)
- [OpenAIResponse](../../../../classes/src/llm/provider/openai/OpenAIResponse.md)
- [OpenAIChoice](../../../../classes/src/llm/provider/openai/OpenAIChoice.md)
- [OpenAIUsage](../../../../classes/src/llm/provider/openai/OpenAIUsage.md)
- [OpenAIStreamChunk](../../../../classes/src/llm/provider/openai/OpenAIStreamChunk.md)
- [OpenAIStreamChoice](../../../../classes/src/llm/provider/openai/OpenAIStreamChoice.md)
- [OpenAIMessageDelta](../../../../classes/src/llm/provider/openai/OpenAIMessageDelta.md)
- [OpenAIToolCallDelta](../../../../classes/src/llm/provider/openai/OpenAIToolCallDelta.md)
- [OpenAIFunctionDelta](../../../../classes/src/llm/provider/openai/OpenAIFunctionDelta.md)
- [usage_with_timings](../../../../functions/src/llm/provider/openai/usage_with_timings.md)
- [ok_events](../../../../functions/src/llm/provider/openai/ok_events.md)
- [StreamedToolCall](../../../../classes/src/llm/provider/openai/StreamedToolCall.md)
- [is_empty](../../../../functions/src/llm/provider/openai/StreamedToolCall/is_empty.md)
- [OpenAIStreamState](../../../../classes/src/llm/provider/openai/OpenAIStreamState.md)
- [new](../../../../functions/src/llm/provider/openai/OpenAIStreamState/new.md)
- [with_recovery](../../../../functions/src/llm/provider/openai/OpenAIStreamState/with_recovery.md)
- [open_text_block](../../../../functions/src/llm/provider/openai/OpenAIStreamState/open_text_block.md)
- [emit_text](../../../../functions/src/llm/provider/openai/OpenAIStreamState/emit_text.md)
- [settle_withheld](../../../../functions/src/llm/provider/openai/OpenAIStreamState/settle_withheld.md)
- [with_strict](../../../../functions/src/llm/provider/openai/OpenAIStreamState/with_strict.md)
- [on_bytes](../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_bytes.md)
- [on_items](../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_items.md)
- [on_data](../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_data.md)
- [on_chunk](../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_chunk.md)
- [on_tool_fragments](../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_tool_fragments.md)
- [finish_checked](../../../../functions/src/llm/provider/openai/OpenAIStreamState/finish_checked.md)
- [failed](../../../../functions/src/llm/provider/openai/OpenAIStreamState/failed.md)
- [check_tool_calls](../../../../functions/src/llm/provider/openai/OpenAIStreamState/check_tool_calls.md)
- [closing_events](../../../../functions/src/llm/provider/openai/OpenAIStreamState/closing_events.md)
- [finish](../../../../functions/src/llm/provider/openai/OpenAIStreamState/finish.md)
- [test_openai_provider_creation](../../../../functions/src/llm/provider/openai/test_openai_provider_creation.md)
- [test_local_provider_creation](../../../../functions/src/llm/provider/openai/test_local_provider_creation.md)
- [with_api_key_header_sends_api_key_not_bearer](../../../../functions/src/llm/provider/openai/with_api_key_header_sends_api_key_not_bearer.md)
- [default_auth_style_still_sends_bearer](../../../../functions/src/llm/provider/openai/default_auth_style_still_sends_bearer.md)
- [test_supported_models](../../../../functions/src/llm/provider/openai/test_supported_models.md)
- [test_context_window](../../../../functions/src/llm/provider/openai/test_context_window.md)
- [test_supports_vision_detection](../../../../functions/src/llm/provider/openai/test_supports_vision_detection.md)
- [test_llm_request_new_fields](../../../../functions/src/llm/provider/openai/test_llm_request_new_fields.md)
- [test_new_fields_forwarded_to_openai_request](../../../../functions/src/llm/provider/openai/test_new_fields_forwarded_to_openai_request.md)
- [test_text_sent_with_tool_results_follows_them](../../../../functions/src/llm/provider/openai/test_text_sent_with_tool_results_follows_them.md)
- [test_calculate_cost](../../../../functions/src/llm/provider/openai/test_calculate_cost.md)
- [test_calculate_cost_current_models_are_not_free](../../../../functions/src/llm/provider/openai/test_calculate_cost_current_models_are_not_free.md)
- [test_calculate_cost_unknown_model_returns_zero](../../../../functions/src/llm/provider/openai/test_calculate_cost_unknown_model_returns_zero.md)
- [test_tool_call_index_in_bounds](../../../../functions/src/llm/provider/openai/test_tool_call_index_in_bounds.md)
- [sse](../../../../functions/src/llm/provider/openai/sse.md)
- [text_chunk](../../../../functions/src/llm/provider/openai/text_chunk.md)
- [texts](../../../../functions/src/llm/provider/openai/texts.md)
- [text_is_forwarded_once_its_line_is_complete](../../../../functions/src/llm/provider/openai/text_is_forwarded_once_its_line_is_complete.md)
- [fragmented_tool_call_is_assembled_when_done](../../../../functions/src/llm/provider/openai/fragmented_tool_call_is_assembled_when_done.md)
- [last_line_without_newline_is_parsed_at_the_end](../../../../functions/src/llm/provider/openai/last_line_without_newline_is_parsed_at_the_end.md)
- [empty_stream_still_starts_and_stops_the_message](../../../../functions/src/llm/provider/openai/empty_stream_still_starts_and_stops_the_message.md)
- [text_arrives_before_the_response_is_complete](../../../../functions/src/llm/provider/openai/text_arrives_before_the_response_is_complete.md)
- [offered](../../../../functions/src/llm/provider/openai/offered.md)
- [tool_uses](../../../../functions/src/llm/provider/openai/tool_uses.md)
- [stop_reason](../../../../functions/src/llm/provider/openai/stop_reason.md)
- [run_stream](../../../../functions/src/llm/provider/openai/run_stream.md)
- [a_printed_call_is_recovered_from_the_stream](../../../../functions/src/llm/provider/openai/a_printed_call_is_recovered_from_the_stream.md)
- [held_back_text_is_released_when_the_reply_fails](../../../../functions/src/llm/provider/openai/held_back_text_is_released_when_the_reply_fails.md)
- [prose_is_not_held_back](../../../../functions/src/llm/provider/openai/prose_is_not_held_back.md)
- [json_that_is_not_an_offered_call_stays_text](../../../../functions/src/llm/provider/openai/json_that_is_not_an_offered_call_stays_text.md)
- [recovery_is_off_without_offered_tools](../../../../functions/src/llm/provider/openai/recovery_is_off_without_offered_tools.md)
- [a_native_call_is_never_doubled_by_recovery](../../../../functions/src/llm/provider/openai/a_native_call_is_never_doubled_by_recovery.md)
- [a_streamed_call_without_an_id_is_kept](../../../../functions/src/llm/provider/openai/a_streamed_call_without_an_id_is_kept.md)
- [reply](../../../../functions/src/llm/provider/openai/reply.md)
- [a_printed_call_is_recovered_from_a_complete_reply](../../../../functions/src/llm/provider/openai/a_printed_call_is_recovered_from_a_complete_reply.md)
- [stream_timings_become_perf_metrics](../../../../functions/src/llm/provider/openai/stream_timings_become_perf_metrics.md)
- [a_reply_without_timings_has_no_perf_metrics](../../../../functions/src/llm/provider/openai/a_reply_without_timings_has_no_perf_metrics.md)

# Imports

- `super::error::{ProviderError, Result}`
- `super::openai_compatible::{
    self as compat, error_message_from_body, error_type_from_body, is_host_check_rejection,
    sanitize_server_message, ContextWindow, HttpTimeouts,
}`
- `super::r#trait::{Provider, ProviderStream}`
- `super::sse::{SseDecoder, SseItem}`
- `super::types::*`
- `async_trait::async_trait`
- `reqwest::Client`
- `serde::{Deserialize, Serialize}`
- `std::sync::Arc`
- `std::time::Duration`
- `super::retry::{retry_with_backoff, RetryConfig}`
- `futures::StreamExt as _`
- `super::*`
- `crate::llm::provider::types::{LLMRequest, Message}`
- `crate::llm::provider::types::{ContentBlock, LLMRequest, Message, Role}`
- `crate::llm::provider::test_support::held_response_server`
- `serde_json::json`

# Member of

- [crustly](../../../../packages/crustly.md)