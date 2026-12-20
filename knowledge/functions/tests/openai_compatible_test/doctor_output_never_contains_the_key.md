---
type: Rust Function
title: doctor_output_never_contains_the_key
resource: tests/openai_compatible_test.rs#L1284-L1318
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
  - target: functions/src/llm/provider/openai_compatible/diagnose
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/target
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/completion
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn doctor_output_never_contains_the_key()`

# Calls

- [serve](../../../functions/tests/openai_compatible_test/serve.md)
- [json](../../../functions/tests/openai_compatible_test/Reply/json.md)
- [diagnose](../../../functions/src/llm/provider/openai_compatible/diagnose.md)
- [target](../../../functions/tests/openai_compatible_test/target.md)
- [completion](../../../functions/tests/openai_compatible_test/completion.md)
- [contains](../../../functions/src/memory/vector_index/VectorIndex/contains.md)