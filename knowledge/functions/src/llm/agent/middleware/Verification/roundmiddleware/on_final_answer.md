---
type: Rust Method
title: on_final_answer
resource: src/llm/agent/middleware.rs#L542-L556
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn on_final_answer(&mut self, _state: &RunState) -> Decision`

# Calls

- [take](../../../../../../../functions/src/llm/agent/service/PartialReply/take.md)