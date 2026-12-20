---
type: Rust Method
title: next
resource: src/tui/events.rs#L253-L255
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/cli/pick_instance
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/cli/cmd_ollama
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/db/bundled_sqlite_supports_fts5_secure_delete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/project_memory/call_target
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/AgentService/send_message_with_tools_inner
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/tool_work_is_remembered_across_requests
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/tool_round/AgentService/execute_tool_round
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/capability/Fingerprint/from_props
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/deadline/idle_bytes
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gemini/GeminiProvider/from_gemini_response
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gemini/parse_gemini_sse
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/hardware_detect/parse_nvidia_smi_csv
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/hardware_detect/parse_rocm_smi_json
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/hardware_detect/parse_vulkaninfo_summary
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp_models/parse_hf_shorthand
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp_models/download_model
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/ollama/OllamaProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/ollama/streamed_tool_call_reaches_caller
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
  - target: functions/src/llm/provider/ollama_models/pull_model
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/from_openai_response
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/check_event_stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/text_arrives_before_the_response_is_complete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/qwen/QwenProvider/from_qwen_response
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/base_name
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_prometheus
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/bash/is_read_only_command
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/forget_memory/resolve
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/sandbox/strip_verbatim_prefix
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/sandbox/BashCommandAllowlist/permissionpolicy/evaluate
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/sandbox/find_active_shell_operator
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/save_memory/append_fact
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/skill/parse_skill_frontmatter_value
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/code_knowledge/parse_code_span
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/code_knowledge/is_identifier
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/code_knowledge/is_snake_case
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/code_knowledge/is_camel_case
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/code_knowledge/CodeKnowledge/closest
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/embed/Prefixes/for_model
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/project/normalize_root
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/services/plan/PlanService/get_most_recent_plan
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/services/session/SessionService/get_most_recent_session
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/app/first_line
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/app/App/next_event
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/app/App/forget_command
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/app/App/try_handle_slash_command
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/read_request
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/collect
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac05_first_text_arrives_before_completion
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac11_dropping_the_stream_closes_the_connection
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/stream_all
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs05_cancellation_frees_the_slot
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/streaming_test/test_streaming_basic
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/streaming_test/test_streaming_single_chunk
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/streaming_test/test_streaming_multiple_chunks
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/streaming_test/test_streaming_token_counting
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/streaming_test/test_streaming_stop_reason
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/streaming_test/test_streaming_error_handling
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/streaming_test/test_streaming_empty_response
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/streaming_test/test_streaming_content_accumulation
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub async fn next(&mut self) -> Option<TuiEvent>`

# Called by

- [pick_instance](../../../../../functions/src/cli/pick_instance.md)
- [cmd_ollama](../../../../../functions/src/cli/cmd_ollama.md)
- [bundled_sqlite_supports_fts5_secure_delete](../../../../../functions/src/db/bundled_sqlite_supports_fts5_secure_delete.md)
- [call_target](../../../../../functions/src/llm/agent/project_memory/call_target.md)
- [send_message_with_tools_inner](../../../../../functions/src/llm/agent/service/AgentService/send_message_with_tools_inner.md)
- [tool_work_is_remembered_across_requests](../../../../../functions/src/llm/agent/service/tool_work_is_remembered_across_requests.md)
- [execute_tool_round](../../../../../functions/src/llm/agent/service/tool_round/AgentService/execute_tool_round.md)
- [from_props](../../../../../functions/src/llm/provider/capability/Fingerprint/from_props.md)
- [idle_bytes](../../../../../functions/src/llm/provider/deadline/idle_bytes.md)
- [from_gemini_response](../../../../../functions/src/llm/provider/gemini/GeminiProvider/from_gemini_response.md)
- [parse_gemini_sse](../../../../../functions/src/llm/provider/gemini/parse_gemini_sse.md)
- [parse_nvidia_smi_csv](../../../../../functions/src/llm/provider/hardware_detect/parse_nvidia_smi_csv.md)
- [parse_rocm_smi_json](../../../../../functions/src/llm/provider/hardware_detect/parse_rocm_smi_json.md)
- [parse_vulkaninfo_summary](../../../../../functions/src/llm/provider/hardware_detect/parse_vulkaninfo_summary.md)
- [parse_hf_shorthand](../../../../../functions/src/llm/provider/llama_cpp_models/parse_hf_shorthand.md)
- [download_model](../../../../../functions/src/llm/provider/llama_cpp_models/download_model.md)
- [stream](../../../../../functions/src/llm/provider/ollama/OllamaProvider/provider/stream.md)
- [streamed_tool_call_reaches_caller](../../../../../functions/src/llm/provider/ollama/streamed_tool_call_reaches_caller.md)
- [text_arrives_before_the_response_is_complete](../../../../../functions/src/llm/provider/ollama/text_arrives_before_the_response_is_complete.md)
- [a_reply_cut_off_before_the_done_chunk_is_an_error](../../../../../functions/src/llm/provider/ollama/a_reply_cut_off_before_the_done_chunk_is_an_error.md)
- [ollama_stream_error_is_reported](../../../../../functions/src/llm/provider/ollama/ollama_stream_error_is_reported.md)
- [pull_model](../../../../../functions/src/llm/provider/ollama_models/pull_model.md)
- [from_openai_response](../../../../../functions/src/llm/provider/openai/OpenAIProvider/from_openai_response.md)
- [check_event_stream](../../../../../functions/src/llm/provider/openai/check_event_stream.md)
- [stream](../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/stream.md)
- [text_arrives_before_the_response_is_complete](../../../../../functions/src/llm/provider/openai/text_arrives_before_the_response_is_complete.md)
- [from_qwen_response](../../../../../functions/src/llm/provider/qwen/QwenProvider/from_qwen_response.md)
- [base_name](../../../../../functions/src/llm/provider/runtime_metrics/base_name.md)
- [from_prometheus](../../../../../functions/src/llm/provider/runtime_metrics/RuntimeMetrics/from_prometheus.md)
- [is_read_only_command](../../../../../functions/src/llm/tools/bash/is_read_only_command.md)
- [resolve](../../../../../functions/src/llm/tools/forget_memory/resolve.md)
- [strip_verbatim_prefix](../../../../../functions/src/llm/tools/sandbox/strip_verbatim_prefix.md)
- [evaluate](../../../../../functions/src/llm/tools/sandbox/BashCommandAllowlist/permissionpolicy/evaluate.md)
- [find_active_shell_operator](../../../../../functions/src/llm/tools/sandbox/find_active_shell_operator.md)
- [append_fact](../../../../../functions/src/llm/tools/save_memory/append_fact.md)
- [parse_skill_frontmatter_value](../../../../../functions/src/llm/tools/skill/parse_skill_frontmatter_value.md)
- [parse_code_span](../../../../../functions/src/memory/code_knowledge/parse_code_span.md)
- [is_identifier](../../../../../functions/src/memory/code_knowledge/is_identifier.md)
- [is_snake_case](../../../../../functions/src/memory/code_knowledge/is_snake_case.md)
- [is_camel_case](../../../../../functions/src/memory/code_knowledge/is_camel_case.md)
- [closest](../../../../../functions/src/memory/code_knowledge/CodeKnowledge/closest.md)
- [for_model](../../../../../functions/src/memory/embed/Prefixes/for_model.md)
- [normalize_root](../../../../../functions/src/memory/project/normalize_root.md)
- [get_most_recent_plan](../../../../../functions/src/services/plan/PlanService/get_most_recent_plan.md)
- [get_most_recent_session](../../../../../functions/src/services/session/SessionService/get_most_recent_session.md)
- [first_line](../../../../../functions/src/tui/app/first_line.md)
- [next_event](../../../../../functions/src/tui/app/App/next_event.md)
- [forget_command](../../../../../functions/src/tui/app/App/forget_command.md)
- [try_handle_slash_command](../../../../../functions/src/tui/app/App/try_handle_slash_command.md)
- [read_request](../../../../../functions/tests/openai_compatible_test/read_request.md)
- [collect](../../../../../functions/tests/openai_compatible_test/collect.md)
- [ac05_first_text_arrives_before_completion](../../../../../functions/tests/openai_compatible_test/ac05_first_text_arrives_before_completion.md)
- [ac11_dropping_the_stream_closes_the_connection](../../../../../functions/tests/openai_compatible_test/ac11_dropping_the_stream_closes_the_connection.md)
- [stream_all](../../../../../functions/tests/strata_real_test/stream_all.md)
- [rs05_cancellation_frees_the_slot](../../../../../functions/tests/strata_real_test/rs05_cancellation_frees_the_slot.md)
- [test_streaming_basic](../../../../../functions/tests/streaming_test/test_streaming_basic.md)
- [test_streaming_single_chunk](../../../../../functions/tests/streaming_test/test_streaming_single_chunk.md)
- [test_streaming_multiple_chunks](../../../../../functions/tests/streaming_test/test_streaming_multiple_chunks.md)
- [test_streaming_token_counting](../../../../../functions/tests/streaming_test/test_streaming_token_counting.md)
- [test_streaming_stop_reason](../../../../../functions/tests/streaming_test/test_streaming_stop_reason.md)
- [test_streaming_error_handling](../../../../../functions/tests/streaming_test/test_streaming_error_handling.md)
- [test_streaming_empty_response](../../../../../functions/tests/streaming_test/test_streaming_empty_response.md)
- [test_streaming_content_accumulation](../../../../../functions/tests/streaming_test/test_streaming_content_accumulation.md)