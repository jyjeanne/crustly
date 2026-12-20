---
type: Rust Function
title: ut12_json_metrics_are_read_and_missing_ones_stay_unknown
resource: tests/openai_compatible_test.rs#L1374-L1401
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
  - target: functions/src/llm/provider/runtime_metrics/fetch
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/Server/chat_url
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn ut12_json_metrics_are_read_and_missing_ones_stay_unknown()`

# Calls

- [serve](../../../functions/tests/openai_compatible_test/serve.md)
- [json](../../../functions/tests/openai_compatible_test/Reply/json.md)
- [fetch](../../../functions/src/llm/provider/runtime_metrics/fetch.md)
- [chat_url](../../../functions/tests/openai_compatible_test/Server/chat_url.md)
- [contains](../../../functions/src/memory/vector_index/VectorIndex/contains.md)