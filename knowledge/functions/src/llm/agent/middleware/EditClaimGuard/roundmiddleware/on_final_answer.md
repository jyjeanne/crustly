---
type: Rust Method
title: on_final_answer
resource: src/llm/agent/middleware.rs#L610-L623
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/middleware/claims_a_change
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn on_final_answer(&mut self, state: &RunState) -> Decision`

# Calls

- [claims_a_change](../../../../../../../functions/src/llm/agent/middleware/claims_a_change.md)