---
type: Rust Function
title: fr05_response_header_timeout
resource: tests/openai_compatible_test.rs#L700-L715
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/tests/openai_compatible_test/serve
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/Reply/sse
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/instance_with
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/complete
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/done
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/error/ProviderError/category
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn fr05_response_header_timeout()`

# Calls

- [serve](../../../functions/tests/openai_compatible_test/serve.md)
- [sse](../../../functions/tests/openai_compatible_test/Reply/sse.md)
- [instance_with](../../../functions/tests/openai_compatible_test/instance_with.md)
- [complete](../../../functions/src/llm/provider/openai/OpenAIProvider/provider/complete.md)
- [done](../../../functions/tests/openai_compatible_test/done.md)
- [category](../../../functions/src/llm/provider/error/ProviderError/category.md)