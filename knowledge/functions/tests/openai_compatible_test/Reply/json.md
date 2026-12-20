---
type: Rust Method
title: json
resource: tests/openai_compatible_test.rs#L44-L51
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/anthropic/AnthropicProvider/provider/complete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/anthropic/AnthropicProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gemini/GeminiProvider/provider/complete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gemini/GeminiProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp_models/fetch_hf_lfs_sha256
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/complete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/get_json
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/inference_probe
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/qwen/QwenProvider/provider/complete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/qwen/QwenProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/http/HttpClientTool/tool/execute
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/web_search/WebSearchTool/tool/execute
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/embed/OllamaEmbedder/embedder/embed
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/embed/OpenAiCompatibleEmbedder/embedder/embed
    resolved_by: tree-sitter
    confidence: exact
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
  - target: functions/tests/openai_compatible_test/ac20_a_metrics_failure_never_reaches_inference
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ut11_doctor_reports_template_capabilities_with_provenance
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/Strata/raw
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs12_timings_names
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs13_tool_choice
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn json(status: u16, body: serde_json::Value) -> Self`

# Called by

- [complete](../../../../functions/src/llm/provider/anthropic/AnthropicProvider/provider/complete.md)
- [stream](../../../../functions/src/llm/provider/anthropic/AnthropicProvider/provider/stream.md)
- [complete](../../../../functions/src/llm/provider/gemini/GeminiProvider/provider/complete.md)
- [stream](../../../../functions/src/llm/provider/gemini/GeminiProvider/provider/stream.md)
- [fetch_hf_lfs_sha256](../../../../functions/src/llm/provider/llama_cpp_models/fetch_hf_lfs_sha256.md)
- [complete](../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/complete.md)
- [stream](../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/stream.md)
- [get_json](../../../../functions/src/llm/provider/openai_compatible/get_json.md)
- [inference_probe](../../../../functions/src/llm/provider/openai_compatible/inference_probe.md)
- [complete](../../../../functions/src/llm/provider/qwen/QwenProvider/provider/complete.md)
- [stream](../../../../functions/src/llm/provider/qwen/QwenProvider/provider/stream.md)
- [execute](../../../../functions/src/llm/tools/http/HttpClientTool/tool/execute.md)
- [execute](../../../../functions/src/llm/tools/web_search/WebSearchTool/tool/execute.md)
- [embed](../../../../functions/src/memory/embed/OllamaEmbedder/embedder/embed.md)
- [embed](../../../../functions/src/memory/embed/OpenAiCompatibleEmbedder/embedder/embed.md)
- [ac04_bearer_header_only_with_a_key](../../../../functions/tests/openai_compatible_test/ac04_bearer_header_only_with_a_key.md)
- [ac14_request_carries_no_strata_fields](../../../../functions/tests/openai_compatible_test/ac14_request_carries_no_strata_fields.md)
- [ut05_non_streaming_reply_with_unknown_fields](../../../../functions/tests/openai_compatible_test/ut05_non_streaming_reply_with_unknown_fields.md)
- [ac01_legacy_v1_base_url_reaches_chat_completions_with_its_key](../../../../functions/tests/openai_compatible_test/ac01_legacy_v1_base_url_reaches_chat_completions_with_its_key.md)
- [ac16_context_window_discovery_and_clamping](../../../../functions/tests/openai_compatible_test/ac16_context_window_discovery_and_clamping.md)
- [discovery_failure_leaves_the_configured_window](../../../../functions/tests/openai_compatible_test/discovery_failure_leaves_the_configured_window.md)
- [non_streaming_duplicate_tool_call_ids_are_refused](../../../../functions/tests/openai_compatible_test/non_streaming_duplicate_tool_call_ids_are_refused.md)
- [ac10_ac12_status_mapping_without_retry](../../../../functions/tests/openai_compatible_test/ac10_ac12_status_mapping_without_retry.md)
- [legacy_provider_still_retries_server_errors](../../../../functions/tests/openai_compatible_test/legacy_provider_still_retries_server_errors.md)
- [redirects_are_not_followed](../../../../functions/tests/openai_compatible_test/redirects_are_not_followed.md)
- [ac17_connection_diagnostic](../../../../functions/tests/openai_compatible_test/ac17_connection_diagnostic.md)
- [doctor_output_never_contains_the_key](../../../../functions/tests/openai_compatible_test/doctor_output_never_contains_the_key.md)
- [doctor_spares_a_sleeping_server_and_reports_a_fingerprint](../../../../functions/tests/openai_compatible_test/doctor_spares_a_sleeping_server_and_reports_a_fingerprint.md)
- [ut12_json_metrics_are_read_and_missing_ones_stay_unknown](../../../../functions/tests/openai_compatible_test/ut12_json_metrics_are_read_and_missing_ones_stay_unknown.md)
- [ac20_a_metrics_failure_never_reaches_inference](../../../../functions/tests/openai_compatible_test/ac20_a_metrics_failure_never_reaches_inference.md)
- [ut11_doctor_reports_template_capabilities_with_provenance](../../../../functions/tests/openai_compatible_test/ut11_doctor_reports_template_capabilities_with_provenance.md)
- [raw](../../../../functions/tests/strata_real_test/Strata/raw.md)
- [rs12_timings_names](../../../../functions/tests/strata_real_test/rs12_timings_names.md)
- [rs13_tool_choice](../../../../functions/tests/strata_real_test/rs13_tool_choice.md)