---
type: Rust Function
title: ac07_invalid_arguments_stay_invalid_and_missing_ids_are_filled
resource: tests/openai_compatible_test.rs#L879-L895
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
---

# Signature

`async fn ac07_invalid_arguments_stay_invalid_and_missing_ids_are_filled()`

# Calls

- [serve](../../../functions/tests/openai_compatible_test/serve.md)
- [sse](../../../functions/tests/openai_compatible_test/Reply/sse.md)
- [collect](../../../functions/tests/openai_compatible_test/collect.md)
- [instance](../../../functions/tests/openai_compatible_test/instance.md)
- [call_delta](../../../functions/tests/openai_compatible_test/call_delta.md)
- [finish_chunk](../../../functions/tests/openai_compatible_test/finish_chunk.md)
- [done](../../../functions/tests/openai_compatible_test/done.md)