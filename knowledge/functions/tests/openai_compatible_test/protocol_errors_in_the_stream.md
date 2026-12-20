---
type: Rust Function
title: protocol_errors_in_the_stream
resource: tests/openai_compatible_test.rs#L751-L798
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
  - target: functions/tests/openai_compatible_test/collect
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/instance
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/Reply/sse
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

`async fn protocol_errors_in_the_stream()`

# Calls

- [serve](../../../functions/tests/openai_compatible_test/serve.md)
- [collect](../../../functions/tests/openai_compatible_test/collect.md)
- [instance](../../../functions/tests/openai_compatible_test/instance.md)
- [sse](../../../functions/tests/openai_compatible_test/Reply/sse.md)
- [done](../../../functions/tests/openai_compatible_test/done.md)
- [category](../../../functions/src/llm/provider/error/ProviderError/category.md)