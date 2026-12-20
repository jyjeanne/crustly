---
type: Rust Function
title: rs11_keep_alive_format
resource: tests/strata_real_test.rs#L616-L656
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/tests/strata_real_test/Strata/raw
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/send
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/millis
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn rs11_keep_alive_format()`

# Calls

- [raw](../../../functions/tests/strata_real_test/Strata/raw.md)
- [send](../../../functions/src/llm/provider/openai/OpenAIProvider/send.md)
- [take](../../../functions/src/llm/agent/service/PartialReply/take.md)
- [millis](../../../functions/tests/strata_real_test/millis.md)