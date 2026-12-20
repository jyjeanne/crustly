---
type: Rust Method
title: request
resource: tests/strata_real_test.rs#L120-L124
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/types/LLMRequest/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/types/LLMRequest/with_max_tokens
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/types/LLMRequest/with_temperature
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/types/Message/user
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/tools/http/HttpClientTool/tool/execute
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs03_inference
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs04_tool_round_trip
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs05_cancellation_frees_the_slot
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs06_runtime_restart
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs07_authentication
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs10_done_and_eof
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs12_timings_names
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn request(&self, prompt: &str, max_tokens: u32) -> LLMRequest`

# Calls

- [new](../../../../functions/src/llm/provider/types/LLMRequest/new.md)
- [with_max_tokens](../../../../functions/src/llm/provider/types/LLMRequest/with_max_tokens.md)
- [with_temperature](../../../../functions/src/llm/provider/types/LLMRequest/with_temperature.md)
- [user](../../../../functions/src/llm/provider/types/Message/user.md)

# Called by

- [execute](../../../../functions/src/llm/tools/http/HttpClientTool/tool/execute.md)
- [rs03_inference](../../../../functions/tests/strata_real_test/rs03_inference.md)
- [rs04_tool_round_trip](../../../../functions/tests/strata_real_test/rs04_tool_round_trip.md)
- [rs05_cancellation_frees_the_slot](../../../../functions/tests/strata_real_test/rs05_cancellation_frees_the_slot.md)
- [rs06_runtime_restart](../../../../functions/tests/strata_real_test/rs06_runtime_restart.md)
- [rs07_authentication](../../../../functions/tests/strata_real_test/rs07_authentication.md)
- [rs10_done_and_eof](../../../../functions/tests/strata_real_test/rs10_done_and_eof.md)
- [rs12_timings_names](../../../../functions/tests/strata_real_test/rs12_timings_names.md)