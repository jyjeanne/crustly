---
type: Rust Function
title: rs09_first_token_latency
resource: tests/strata_real_test.rs#L535-L570
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/types/LLMRequest/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/types/LLMRequest/with_system
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/types/LLMRequest/with_max_tokens
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/types/LLMRequest/with_temperature
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/stream_all
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/types/Message/user
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn rs09_first_token_latency()`

# Calls

- [new](../../../functions/src/llm/provider/types/LLMRequest/new.md)
- [with_system](../../../functions/src/llm/provider/types/LLMRequest/with_system.md)
- [with_max_tokens](../../../functions/src/llm/provider/types/LLMRequest/with_max_tokens.md)
- [with_temperature](../../../functions/src/llm/provider/types/LLMRequest/with_temperature.md)
- [stream_all](../../../functions/tests/strata_real_test/stream_all.md)
- [user](../../../functions/src/llm/provider/types/Message/user.md)