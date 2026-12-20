---
type: Rust Function
title: a_claim_after_a_real_change_is_accepted
resource: src/llm/agent/middleware.rs#L733-L766
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/middleware/EditClaimGuard/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/agent/middleware/state
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/middleware/answer
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn a_claim_after_a_real_change_is_accepted()`

# Calls

- [new](../../../../../functions/src/llm/agent/middleware/EditClaimGuard/new.md)
- [state](../../../../../functions/src/llm/agent/middleware/state.md)
- [answer](../../../../../functions/src/llm/agent/middleware/answer.md)