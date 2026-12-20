---
type: Rust Method
title: push
resource: src/llm/agent/service/tool_round.rs#L38-L41
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/agent/service/tool_round/ToolRound/refuse
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/agent/service/tool_round/AgentService/execute_tool_round
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`fn push(&mut self, (block, record): (ContentBlock, ToolCallRecord))`

# Called by

- [refuse](../../../../../../../functions/src/llm/agent/service/tool_round/ToolRound/refuse.md)
- [execute_tool_round](../../../../../../../functions/src/llm/agent/service/tool_round/AgentService/execute_tool_round.md)