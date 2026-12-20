---
type: Rust Method
title: send
resource: src/llm/provider/openai.rs#L258-L279
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/deadline/send_streaming
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/deadline/bounded
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/agent/service/route_text_delta
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/anthropic/AnthropicProvider/provider/complete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gemini/GeminiProvider/provider/complete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp/worker_loop
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp/dispatch_job
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp_models/download_model
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/ollama/text_arrives_before_the_response_is_complete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/ollama/a_reply_cut_off_before_the_done_chunk_is_an_error
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/ollama/ollama_stream_error_is_reported
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/complete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/text_arrives_before_the_response_is_complete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/get_json
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/diagnose
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/inference_probe
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/qwen/QwenProvider/provider/complete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/get_text
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/http/HttpClientTool/tool/execute
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/ssrf_guard/checked_redirect_policy_blocks_redirect_to_blocked_address
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/web_fetch/WebFetchTool/tool/execute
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
  - target: functions/src/memory/embed/mock_server
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/app/App/handle_event
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/app/App/handle_approval_key
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs10_done_and_eof
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs11_keep_alive_format
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs12_timings_names
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs13_tool_choice
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs14_host_check_and_overflow_bodies
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn send( &self, mut request: reqwest::RequestBuilder, streaming: bool, ) -> Result<reqwest::Response>`

# Calls

- [send_streaming](../../../../../../functions/src/llm/provider/deadline/send_streaming.md)
- [bounded](../../../../../../functions/src/llm/provider/deadline/bounded.md)

# Called by

- [route_text_delta](../../../../../../functions/src/llm/agent/service/route_text_delta.md)
- [complete](../../../../../../functions/src/llm/provider/anthropic/AnthropicProvider/provider/complete.md)
- [complete](../../../../../../functions/src/llm/provider/gemini/GeminiProvider/provider/complete.md)
- [worker_loop](../../../../../../functions/src/llm/provider/llama_cpp/worker_loop.md)
- [dispatch_job](../../../../../../functions/src/llm/provider/llama_cpp/dispatch_job.md)
- [download_model](../../../../../../functions/src/llm/provider/llama_cpp_models/download_model.md)
- [text_arrives_before_the_response_is_complete](../../../../../../functions/src/llm/provider/ollama/text_arrives_before_the_response_is_complete.md)
- [a_reply_cut_off_before_the_done_chunk_is_an_error](../../../../../../functions/src/llm/provider/ollama/a_reply_cut_off_before_the_done_chunk_is_an_error.md)
- [ollama_stream_error_is_reported](../../../../../../functions/src/llm/provider/ollama/ollama_stream_error_is_reported.md)
- [complete](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/complete.md)
- [stream](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/stream.md)
- [text_arrives_before_the_response_is_complete](../../../../../../functions/src/llm/provider/openai/text_arrives_before_the_response_is_complete.md)
- [get_json](../../../../../../functions/src/llm/provider/openai_compatible/get_json.md)
- [diagnose](../../../../../../functions/src/llm/provider/openai_compatible/diagnose.md)
- [inference_probe](../../../../../../functions/src/llm/provider/openai_compatible/inference_probe.md)
- [complete](../../../../../../functions/src/llm/provider/qwen/QwenProvider/provider/complete.md)
- [get_text](../../../../../../functions/src/llm/provider/runtime_metrics/get_text.md)
- [execute](../../../../../../functions/src/llm/tools/http/HttpClientTool/tool/execute.md)
- [checked_redirect_policy_blocks_redirect_to_blocked_address](../../../../../../functions/src/llm/tools/ssrf_guard/checked_redirect_policy_blocks_redirect_to_blocked_address.md)
- [execute](../../../../../../functions/src/llm/tools/web_fetch/WebFetchTool/tool/execute.md)
- [execute](../../../../../../functions/src/llm/tools/web_search/WebSearchTool/tool/execute.md)
- [embed](../../../../../../functions/src/memory/embed/OllamaEmbedder/embedder/embed.md)
- [embed](../../../../../../functions/src/memory/embed/OpenAiCompatibleEmbedder/embedder/embed.md)
- [mock_server](../../../../../../functions/src/memory/embed/mock_server.md)
- [handle_event](../../../../../../functions/src/tui/app/App/handle_event.md)
- [handle_approval_key](../../../../../../functions/src/tui/app/App/handle_approval_key.md)
- [rs10_done_and_eof](../../../../../../functions/tests/strata_real_test/rs10_done_and_eof.md)
- [rs11_keep_alive_format](../../../../../../functions/tests/strata_real_test/rs11_keep_alive_format.md)
- [rs12_timings_names](../../../../../../functions/tests/strata_real_test/rs12_timings_names.md)
- [rs13_tool_choice](../../../../../../functions/tests/strata_real_test/rs13_tool_choice.md)
- [rs14_host_check_and_overflow_bodies](../../../../../../functions/tests/strata_real_test/rs14_host_check_and_overflow_bodies.md)