---
type: Rust Function
title: ac07_tool_calls_are_assembled_from_fragments
resource: tests/openai_compatible_test.rs#L832-L873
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
  - target: functions/tests/openai_compatible_test/call_delta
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
  - target: functions/tests/openai_compatible_test/finish_chunk
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/done
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn ac07_tool_calls_are_assembled_from_fragments()`

# Calls

- [serve](../../../functions/tests/openai_compatible_test/serve.md)
- [call_delta](../../../functions/tests/openai_compatible_test/call_delta.md)
- [sse](../../../functions/tests/openai_compatible_test/Reply/sse.md)
- [collect](../../../functions/tests/openai_compatible_test/collect.md)
- [instance](../../../functions/tests/openai_compatible_test/instance.md)
- [finish_chunk](../../../functions/tests/openai_compatible_test/finish_chunk.md)
- [done](../../../functions/tests/openai_compatible_test/done.md)