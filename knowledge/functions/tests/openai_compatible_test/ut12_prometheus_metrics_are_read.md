---
type: Rust Function
title: ut12_prometheus_metrics_are_read
resource: tests/openai_compatible_test.rs#L1404-L1423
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
  - target: functions/src/llm/provider/runtime_metrics/fetch
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/Server/chat_url
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn ut12_prometheus_metrics_are_read()`

# Calls

- [serve](../../../functions/tests/openai_compatible_test/serve.md)
- [fetch](../../../functions/src/llm/provider/runtime_metrics/fetch.md)
- [chat_url](../../../functions/tests/openai_compatible_test/Server/chat_url.md)