---
type: Rust Method
title: on_tool_calls
resource: src/llm/agent/middleware.rs#L590-L597
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/middleware/has_mutating_capability
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn on_tool_calls(&mut self, state: &RunState) -> Decision`

# Calls

- [has_mutating_capability](../../../../../../../functions/src/llm/agent/middleware/has_mutating_capability.md)