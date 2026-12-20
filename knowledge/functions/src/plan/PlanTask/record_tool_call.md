---
type: Rust Method
title: record_tool_call
resource: src/plan/mod.rs#L575-L579
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/tools/plan_tool/PlanTool/tool/execute
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn record_tool_call(&mut self, tool_call: ToolCall)`

# Called by

- [execute](../../../../functions/src/llm/tools/plan_tool/PlanTool/tool/execute.md)