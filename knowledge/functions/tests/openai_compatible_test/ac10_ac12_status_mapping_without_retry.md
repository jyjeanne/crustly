---
type: Rust Function
title: ac10_ac12_status_mapping_without_retry
resource: tests/openai_compatible_test.rs#L971-L1076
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
  - target: functions/tests/openai_compatible_test/Reply/header
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/instance
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/collect
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/complete
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/error/ProviderError/category
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/Server/hits
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn ac10_ac12_status_mapping_without_retry()`

# Calls

- [serve](../../../functions/tests/openai_compatible_test/serve.md)
- [json](../../../functions/tests/openai_compatible_test/Reply/json.md)
- [header](../../../functions/tests/openai_compatible_test/Reply/header.md)
- [instance](../../../functions/tests/openai_compatible_test/instance.md)
- [collect](../../../functions/tests/openai_compatible_test/collect.md)
- [complete](../../../functions/src/llm/provider/openai/OpenAIProvider/provider/complete.md)
- [category](../../../functions/src/llm/provider/error/ProviderError/category.md)
- [contains](../../../functions/src/memory/vector_index/VectorIndex/contains.md)
- [hits](../../../functions/tests/openai_compatible_test/Server/hits.md)