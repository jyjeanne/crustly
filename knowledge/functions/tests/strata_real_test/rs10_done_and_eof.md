---
type: Rust Function
title: rs10_done_and_eof
resource: tests/strata_real_test.rs#L576-L610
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
  - target: functions/src/llm/provider/gemini/GeminiPart/text
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/stream_all
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/Strata/request
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn rs10_done_and_eof()`

# Calls

- [raw](../../../functions/tests/strata_real_test/Strata/raw.md)
- [send](../../../functions/src/llm/provider/openai/OpenAIProvider/send.md)
- [text](../../../functions/src/llm/provider/gemini/GeminiPart/text.md)
- [stream_all](../../../functions/tests/strata_real_test/stream_all.md)
- [request](../../../functions/tests/strata_real_test/Strata/request.md)
- [take](../../../functions/src/llm/agent/service/PartialReply/take.md)