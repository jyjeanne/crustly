---
type: Rust Method
title: take
resource: src/llm/agent/service.rs#L456-L461
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/cli/cmd_ollama
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/middleware/tool_call_signature
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/middleware/Verification/roundmiddleware/on_final_answer
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/project_memory/summarize_tool_calls
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/project_memory/call_target
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/project_memory/first_line
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/drain_stream_to_response
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/AgentService/send_message_with_tools_inner
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/subagents/SubAgentManager/report
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/subagents/shorten
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/capability/Fingerprint/from_props
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp/worker_loop
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp/run_complete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/llama_cpp/run_stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/ollama/OllamaStreamState/on_chunk
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/ollama/OllamaStreamState/finish
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/settle_withheld
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/on_chunk
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/finish_checked
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/failed
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/closing_events
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/sanitize_server_message
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/server_version_from_props
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/qwen/QwenProvider/handle_error
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/sse/SseDecoder/finish
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/doc_parser/DocParserTool/strip_html_tags
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/edit/RepeatedNeighbour/refusal
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/grep/GrepTool/search_file
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/ls/LsTool/list_directory
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/registry/preview_input
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/registry/ToolRegistry/execute
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/mcp/client/MCPClient/connect
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/mcp/client/send_request_skips_a_notification_and_matches_the_response_for_its_own_id
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/mcp/client/send_request_errors_when_the_server_process_is_gone
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/mcp/client/mcp_tool_always_requires_approval_regardless_of_empty_capabilities
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/anchors/MemoryStore/anchor_hits
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/code_knowledge/CodeKnowledge/resolve_text
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/extract/transcript
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/MemoryStore/search
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/MemoryStore/take_notices
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/app/App/handle_event
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/app/App/memory_command
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/markdown/MarkdownRenderer/flush_current_line
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/markdown/MarkdownRenderer/end_heading
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/markdown/last_code_block
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/render/render_memory
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/render/one_line
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/render/render_approval_input_summary
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/render/render_file_picker
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_agentic_test/run_suite
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs11_keep_alive_format
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs14_host_check_and_overflow_bodies
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs03_inference
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs10_done_and_eof
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub(crate) fn take(&self) -> String`

# Called by

- [cmd_ollama](../../../../../../functions/src/cli/cmd_ollama.md)
- [tool_call_signature](../../../../../../functions/src/llm/agent/middleware/tool_call_signature.md)
- [on_final_answer](../../../../../../functions/src/llm/agent/middleware/Verification/roundmiddleware/on_final_answer.md)
- [summarize_tool_calls](../../../../../../functions/src/llm/agent/project_memory/summarize_tool_calls.md)
- [call_target](../../../../../../functions/src/llm/agent/project_memory/call_target.md)
- [first_line](../../../../../../functions/src/llm/agent/project_memory/first_line.md)
- [drain_stream_to_response](../../../../../../functions/src/llm/agent/service/drain_stream_to_response.md)
- [send_message_with_tools_inner](../../../../../../functions/src/llm/agent/service/AgentService/send_message_with_tools_inner.md)
- [report](../../../../../../functions/src/llm/agent/service/subagents/SubAgentManager/report.md)
- [shorten](../../../../../../functions/src/llm/agent/service/subagents/shorten.md)
- [from_props](../../../../../../functions/src/llm/provider/capability/Fingerprint/from_props.md)
- [worker_loop](../../../../../../functions/src/llm/provider/llama_cpp/worker_loop.md)
- [run_complete](../../../../../../functions/src/llm/provider/llama_cpp/run_complete.md)
- [run_stream](../../../../../../functions/src/llm/provider/llama_cpp/run_stream.md)
- [on_chunk](../../../../../../functions/src/llm/provider/ollama/OllamaStreamState/on_chunk.md)
- [finish](../../../../../../functions/src/llm/provider/ollama/OllamaStreamState/finish.md)
- [stream](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/stream.md)
- [settle_withheld](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/settle_withheld.md)
- [on_chunk](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_chunk.md)
- [finish_checked](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/finish_checked.md)
- [failed](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/failed.md)
- [closing_events](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/closing_events.md)
- [sanitize_server_message](../../../../../../functions/src/llm/provider/openai_compatible/sanitize_server_message.md)
- [server_version_from_props](../../../../../../functions/src/llm/provider/openai_compatible/server_version_from_props.md)
- [handle_error](../../../../../../functions/src/llm/provider/qwen/QwenProvider/handle_error.md)
- [finish](../../../../../../functions/src/llm/provider/sse/SseDecoder/finish.md)
- [strip_html_tags](../../../../../../functions/src/llm/tools/doc_parser/DocParserTool/strip_html_tags.md)
- [refusal](../../../../../../functions/src/llm/tools/edit/RepeatedNeighbour/refusal.md)
- [search_file](../../../../../../functions/src/llm/tools/grep/GrepTool/search_file.md)
- [list_directory](../../../../../../functions/src/llm/tools/ls/LsTool/list_directory.md)
- [preview_input](../../../../../../functions/src/llm/tools/registry/preview_input.md)
- [execute](../../../../../../functions/src/llm/tools/registry/ToolRegistry/execute.md)
- [connect](../../../../../../functions/src/mcp/client/MCPClient/connect.md)
- [send_request_skips_a_notification_and_matches_the_response_for_its_own_id](../../../../../../functions/src/mcp/client/send_request_skips_a_notification_and_matches_the_response_for_its_own_id.md)
- [send_request_errors_when_the_server_process_is_gone](../../../../../../functions/src/mcp/client/send_request_errors_when_the_server_process_is_gone.md)
- [mcp_tool_always_requires_approval_regardless_of_empty_capabilities](../../../../../../functions/src/mcp/client/mcp_tool_always_requires_approval_regardless_of_empty_capabilities.md)
- [anchor_hits](../../../../../../functions/src/memory/anchors/MemoryStore/anchor_hits.md)
- [resolve_text](../../../../../../functions/src/memory/code_knowledge/CodeKnowledge/resolve_text.md)
- [transcript](../../../../../../functions/src/memory/extract/transcript.md)
- [search](../../../../../../functions/src/memory/MemoryStore/search.md)
- [take_notices](../../../../../../functions/src/memory/MemoryStore/take_notices.md)
- [handle_event](../../../../../../functions/src/tui/app/App/handle_event.md)
- [memory_command](../../../../../../functions/src/tui/app/App/memory_command.md)
- [flush_current_line](../../../../../../functions/src/tui/markdown/MarkdownRenderer/flush_current_line.md)
- [end_heading](../../../../../../functions/src/tui/markdown/MarkdownRenderer/end_heading.md)
- [last_code_block](../../../../../../functions/src/tui/markdown/last_code_block.md)
- [render_memory](../../../../../../functions/src/tui/render/render_memory.md)
- [one_line](../../../../../../functions/src/tui/render/one_line.md)
- [render_approval_input_summary](../../../../../../functions/src/tui/render/render_approval_input_summary.md)
- [render_file_picker](../../../../../../functions/src/tui/render/render_file_picker.md)
- [run_suite](../../../../../../functions/tests/strata_agentic_test/run_suite.md)
- [rs11_keep_alive_format](../../../../../../functions/tests/strata_real_test/rs11_keep_alive_format.md)
- [rs14_host_check_and_overflow_bodies](../../../../../../functions/tests/strata_real_test/rs14_host_check_and_overflow_bodies.md)
- [rs03_inference](../../../../../../functions/tests/strata_real_test/rs03_inference.md)
- [rs10_done_and_eof](../../../../../../functions/tests/strata_real_test/rs10_done_and_eof.md)