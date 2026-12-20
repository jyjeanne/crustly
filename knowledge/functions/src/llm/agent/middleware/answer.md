---
type: Rust Function
title: answer
resource: src/llm/agent/middleware.rs#L678-L687
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/agent/middleware/a_claimed_change_with_no_change_is_sent_back_once
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/middleware/a_claim_after_a_real_change_is_accepted
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/middleware/an_answer_that_claims_nothing_is_accepted
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn answer(text: &str) -> RunState<'_>`

# Called by

- [a_claimed_change_with_no_change_is_sent_back_once](../../../../../functions/src/llm/agent/middleware/a_claimed_change_with_no_change_is_sent_back_once.md)
- [a_claim_after_a_real_change_is_accepted](../../../../../functions/src/llm/agent/middleware/a_claim_after_a_real_change_is_accepted.md)
- [an_answer_that_claims_nothing_is_accepted](../../../../../functions/src/llm/agent/middleware/an_answer_that_claims_nothing_is_accepted.md)