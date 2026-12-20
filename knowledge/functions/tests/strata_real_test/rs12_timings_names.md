---
type: Rust Function
title: rs12_timings_names
resource: tests/strata_real_test.rs#L662-L702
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
  - target: functions/tests/openai_compatible_test/Reply/json
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/Strata/request
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/stream_all
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/timings_from_value
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn rs12_timings_names()`

# Calls

- [raw](../../../functions/tests/strata_real_test/Strata/raw.md)
- [send](../../../functions/src/llm/provider/openai/OpenAIProvider/send.md)
- [json](../../../functions/tests/openai_compatible_test/Reply/json.md)
- [request](../../../functions/tests/strata_real_test/Strata/request.md)
- [stream_all](../../../functions/tests/strata_real_test/stream_all.md)
- [timings_from_value](../../../functions/src/llm/provider/openai_compatible/timings_from_value.md)