---
type: Rust Function
title: rs05_cancellation_frees_the_slot
resource: tests/strata_real_test.rs#L383-L416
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
  - target: functions/src/tui/events/EventHandler/next
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn rs05_cancellation_frees_the_slot()`

# Calls

- [request](../../../functions/tests/strata_real_test/Strata/request.md)
- [next](../../../functions/src/tui/events/EventHandler/next.md)