---
type: Rust Function
title: ac20_a_metrics_failure_never_reaches_inference
resource: tests/openai_compatible_test.rs#L1426-L1445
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
  - target: functions/tests/openai_compatible_test/Reply/json
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/completion_body
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/fetch
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/Server/chat_url
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/instance
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/complete
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn ac20_a_metrics_failure_never_reaches_inference()`

# Calls

- [serve](../../../functions/tests/openai_compatible_test/serve.md)
- [json](../../../functions/tests/openai_compatible_test/Reply/json.md)
- [completion_body](../../../functions/tests/openai_compatible_test/completion_body.md)
- [fetch](../../../functions/src/llm/provider/runtime_metrics/fetch.md)
- [chat_url](../../../functions/tests/openai_compatible_test/Server/chat_url.md)
- [instance](../../../functions/tests/openai_compatible_test/instance.md)
- [complete](../../../functions/src/llm/provider/openai/OpenAIProvider/provider/complete.md)
- [contains](../../../functions/src/memory/vector_index/VectorIndex/contains.md)