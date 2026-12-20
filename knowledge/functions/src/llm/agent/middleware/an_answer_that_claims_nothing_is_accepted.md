---
type: Rust Function
title: an_answer_that_claims_nothing_is_accepted
resource: src/llm/agent/middleware.rs#L769-L775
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
  - target: functions/src/llm/agent/middleware/answer
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn an_answer_that_claims_nothing_is_accepted()`

# Calls

- [new](../../../../../functions/src/llm/agent/middleware/EditClaimGuard/new.md)
- [answer](../../../../../functions/src/llm/agent/middleware/answer.md)