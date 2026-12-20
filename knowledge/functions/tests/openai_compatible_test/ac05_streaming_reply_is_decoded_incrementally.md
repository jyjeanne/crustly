---
type: Rust Function
title: ac05_streaming_reply_is_decoded_incrementally
resource: tests/openai_compatible_test.rs#L607-L631
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/memory/MemoryStore/find
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/serve
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/Reply/sse
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/Reply/header
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/collect
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/instance
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/Server/last
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/finish_chunk
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/done
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/thinking_of
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn ac05_streaming_reply_is_decoded_incrementally()`

# Calls

- [find](../../../functions/src/memory/MemoryStore/find.md)
- [serve](../../../functions/tests/openai_compatible_test/serve.md)
- [sse](../../../functions/tests/openai_compatible_test/Reply/sse.md)
- [header](../../../functions/tests/openai_compatible_test/Reply/header.md)
- [collect](../../../functions/tests/openai_compatible_test/collect.md)
- [instance](../../../functions/tests/openai_compatible_test/instance.md)
- [last](../../../functions/tests/openai_compatible_test/Server/last.md)
- [finish_chunk](../../../functions/tests/openai_compatible_test/finish_chunk.md)
- [done](../../../functions/tests/openai_compatible_test/done.md)
- [thinking_of](../../../functions/tests/openai_compatible_test/thinking_of.md)