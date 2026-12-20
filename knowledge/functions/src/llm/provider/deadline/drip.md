---
type: Rust Function
title: drip
resource: src/llm/provider/deadline.rs#L76-L97
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/tests/strata_agentic_test/Workspace/read
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/deadline/an_active_stream_is_not_cut
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/deadline/a_silent_stream_times_out
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn drip(chunks: usize, gap: Duration) -> String`

# Calls

- [read](../../../../../functions/tests/strata_agentic_test/Workspace/read.md)

# Called by

- [an_active_stream_is_not_cut](../../../../../functions/src/llm/provider/deadline/an_active_stream_is_not_cut.md)
- [a_silent_stream_times_out](../../../../../functions/src/llm/provider/deadline/a_silent_stream_times_out.md)