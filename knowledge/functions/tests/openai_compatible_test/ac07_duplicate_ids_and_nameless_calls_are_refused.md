---
type: Rust Function
title: ac07_duplicate_ids_and_nameless_calls_are_refused
resource: tests/openai_compatible_test.rs#L898-L923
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
  - target: functions/tests/openai_compatible_test/collect
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/instance
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/call_delta
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/finish_chunk
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/done
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/error/ProviderError/category
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn ac07_duplicate_ids_and_nameless_calls_are_refused()`

# Calls

- [serve](../../../functions/tests/openai_compatible_test/serve.md)
- [sse](../../../functions/tests/openai_compatible_test/Reply/sse.md)
- [collect](../../../functions/tests/openai_compatible_test/collect.md)
- [instance](../../../functions/tests/openai_compatible_test/instance.md)
- [call_delta](../../../functions/tests/openai_compatible_test/call_delta.md)
- [finish_chunk](../../../functions/tests/openai_compatible_test/finish_chunk.md)
- [done](../../../functions/tests/openai_compatible_test/done.md)
- [category](../../../functions/src/llm/provider/error/ProviderError/category.md)