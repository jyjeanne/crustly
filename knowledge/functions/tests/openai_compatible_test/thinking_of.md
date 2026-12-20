---
type: Rust Function
title: thinking_of
resource: tests/openai_compatible_test.rs#L327-L338
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/tests/openai_compatible_test/ac05_streaming_reply_is_decoded_incrementally
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn thinking_of(events: &[StreamEvent]) -> String`

# Called by

- [ac05_streaming_reply_is_decoded_incrementally](../../../functions/tests/openai_compatible_test/ac05_streaming_reply_is_decoded_incrementally.md)