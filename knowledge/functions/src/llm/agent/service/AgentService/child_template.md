---
type: Rust Method
title: child_template
resource: src/llm/agent/service.rs#L1321-L1341
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/tools/cache/ToolResultCache/ttl
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/agent/service/AgentService/send_message_with_tools_inner
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/launcher_for
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn child_template(&self) -> subagents::ChildTemplate`

# Calls

- [ttl](../../../../../../functions/src/llm/tools/cache/ToolResultCache/ttl.md)

# Called by

- [send_message_with_tools_inner](../../../../../../functions/src/llm/agent/service/AgentService/send_message_with_tools_inner.md)
- [launcher_for](../../../../../../functions/src/llm/agent/service/launcher_for.md)