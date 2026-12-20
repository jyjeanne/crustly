---
type: Rust Function
title: rs04_tool_round_trip
resource: tests/strata_real_test.rs#L317-L377
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/tests/strata_real_test/Strata/request
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/types/LLMRequest/with_tools
    resolved_by: tree-sitter
    confidence: exact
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
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn rs04_tool_round_trip()`

# Calls

- [request](../../../functions/tests/strata_real_test/Strata/request.md)
- [with_tools](../../../functions/src/llm/provider/types/LLMRequest/with_tools.md)
- [new](../../../functions/src/llm/provider/types/LLMRequest/new.md)
- [with_max_tokens](../../../functions/src/llm/provider/types/LLMRequest/with_max_tokens.md)
- [with_temperature](../../../functions/src/llm/provider/types/LLMRequest/with_temperature.md)
- [user](../../../functions/src/llm/provider/types/Message/user.md)
- [contains](../../../functions/src/memory/vector_index/VectorIndex/contains.md)