---
type: Rust Function
title: connection_refused_is_not_retried
resource: tests/openai_compatible_test.rs#L1080-L1116
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai/OpenAIProvider/compatible
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/complete
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/error/ProviderError/category
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn connection_refused_is_not_retried()`

# Calls

- [compatible](../../../functions/src/llm/provider/openai/OpenAIProvider/compatible.md)
- [complete](../../../functions/src/llm/provider/openai/OpenAIProvider/provider/complete.md)
- [category](../../../functions/src/llm/provider/error/ProviderError/category.md)