---
type: Rust Method
title: with_tools
resource: src/llm/provider/types.rs#L197-L200
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/agent/prefix/request
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/AgentService/build_request
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/streamed_ollama_tool_call_survives_drain
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gemini/test_to_gemini_request_maps_system_and_tools
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/ollama/streamed_tool_call_reaches_caller
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac14_request_carries_no_strata_fields
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs04_tool_round_trip
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn with_tools(mut self, tools: Vec<Tool>) -> Self`

# Called by

- [request](../../../../../../functions/src/llm/agent/prefix/request.md)
- [build_request](../../../../../../functions/src/llm/agent/service/AgentService/build_request.md)
- [streamed_ollama_tool_call_survives_drain](../../../../../../functions/src/llm/agent/service/streamed_ollama_tool_call_survives_drain.md)
- [test_to_gemini_request_maps_system_and_tools](../../../../../../functions/src/llm/provider/gemini/test_to_gemini_request_maps_system_and_tools.md)
- [streamed_tool_call_reaches_caller](../../../../../../functions/src/llm/provider/ollama/streamed_tool_call_reaches_caller.md)
- [ac14_request_carries_no_strata_fields](../../../../../../functions/tests/openai_compatible_test/ac14_request_carries_no_strata_fields.md)
- [rs04_tool_round_trip](../../../../../../functions/tests/strata_real_test/rs04_tool_round_trip.md)