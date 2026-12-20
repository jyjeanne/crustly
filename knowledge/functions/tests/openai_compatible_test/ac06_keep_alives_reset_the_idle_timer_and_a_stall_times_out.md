---
type: Rust Function
title: ac06_keep_alives_reset_the_idle_timer_and_a_stall_times_out
resource: tests/openai_compatible_test.rs#L666-L696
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
  - target: functions/tests/openai_compatible_test/finish_chunk
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/done
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/Reply/sse
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/collect
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/instance_with
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn ac06_keep_alives_reset_the_idle_timer_and_a_stall_times_out()`

# Calls

- [serve](../../../functions/tests/openai_compatible_test/serve.md)
- [finish_chunk](../../../functions/tests/openai_compatible_test/finish_chunk.md)
- [done](../../../functions/tests/openai_compatible_test/done.md)
- [sse](../../../functions/tests/openai_compatible_test/Reply/sse.md)
- [collect](../../../functions/tests/openai_compatible_test/collect.md)
- [instance_with](../../../functions/tests/openai_compatible_test/instance_with.md)