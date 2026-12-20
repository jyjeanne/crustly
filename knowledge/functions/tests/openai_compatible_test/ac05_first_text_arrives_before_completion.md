---
type: Rust Function
title: ac05_first_text_arrives_before_completion
resource: tests/openai_compatible_test.rs#L635-L661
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
  - target: functions/tests/openai_compatible_test/instance
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/stream
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/tui/events/EventHandler/next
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

`async fn ac05_first_text_arrives_before_completion()`

# Calls

- [serve](../../../functions/tests/openai_compatible_test/serve.md)
- [sse](../../../functions/tests/openai_compatible_test/Reply/sse.md)
- [instance](../../../functions/tests/openai_compatible_test/instance.md)
- [stream](../../../functions/src/llm/provider/openai/OpenAIProvider/provider/stream.md)
- [next](../../../functions/src/tui/events/EventHandler/next.md)
- [finish_chunk](../../../functions/tests/openai_compatible_test/finish_chunk.md)
- [done](../../../functions/tests/openai_compatible_test/done.md)