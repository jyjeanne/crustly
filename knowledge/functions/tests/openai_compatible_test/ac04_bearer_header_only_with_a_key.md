---
type: Rust Function
title: ac04_bearer_header_only_with_a_key
resource: tests/openai_compatible_test.rs#L357-L380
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
  - target: functions/tests/openai_compatible_test/completion
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/instance
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/complete
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/Server/last
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn ac04_bearer_header_only_with_a_key()`

# Calls

- [serve](../../../functions/tests/openai_compatible_test/serve.md)
- [json](../../../functions/tests/openai_compatible_test/Reply/json.md)
- [completion](../../../functions/tests/openai_compatible_test/completion.md)
- [instance](../../../functions/tests/openai_compatible_test/instance.md)
- [complete](../../../functions/src/llm/provider/openai/OpenAIProvider/provider/complete.md)
- [last](../../../functions/tests/openai_compatible_test/Server/last.md)
- [contains](../../../functions/src/memory/vector_index/VectorIndex/contains.md)