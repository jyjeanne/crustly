---
type: Rust Function
title: stream_all
resource: tests/strata_real_test.rs#L166-L195
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/stream
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/tui/events/EventHandler/next
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/tests/strata_real_test/rs03_inference
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs09_first_token_latency
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs10_done_and_eof
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs12_timings_names
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn stream_all(provider: &OpenAIProvider, request: LLMRequest) -> Streamed`

# Calls

- [stream](../../../functions/src/llm/provider/openai/OpenAIProvider/provider/stream.md)
- [next](../../../functions/src/tui/events/EventHandler/next.md)

# Called by

- [rs03_inference](../../../functions/tests/strata_real_test/rs03_inference.md)
- [rs09_first_token_latency](../../../functions/tests/strata_real_test/rs09_first_token_latency.md)
- [rs10_done_and_eof](../../../functions/tests/strata_real_test/rs10_done_and_eof.md)
- [rs12_timings_names](../../../functions/tests/strata_real_test/rs12_timings_names.md)