---
type: Rust Function
title: rs03_inference
resource: tests/strata_real_test.rs#L270-L312
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/tests/strata_real_test/Strata/request
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/stream_all
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn rs03_inference()`

# Calls

- [request](../../../functions/tests/strata_real_test/Strata/request.md)
- [stream_all](../../../functions/tests/strata_real_test/stream_all.md)
- [take](../../../functions/src/llm/agent/service/PartialReply/take.md)