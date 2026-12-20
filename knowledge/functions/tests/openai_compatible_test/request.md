---
type: Rust Function
title: request
resource: tests/openai_compatible_test.rs#L251-L253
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
  - target: functions/src/llm/provider/types/Message/user
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn request() -> LLMRequest`

# Calls

- [new](../../../functions/src/llm/provider/types/LLMRequest/new.md)
- [with_max_tokens](../../../functions/src/llm/provider/types/LLMRequest/with_max_tokens.md)
- [user](../../../functions/src/llm/provider/types/Message/user.md)