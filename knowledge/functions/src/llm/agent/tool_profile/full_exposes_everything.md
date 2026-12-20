---
type: Rust Function
title: full_exposes_everything
resource: src/llm/agent/tool_profile.rs#L212-L217
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/tool_profile/ToolSelection/full
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/tool_profile/ToolSelection/exposes
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/tool_profile/ToolSelection/label
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`fn full_exposes_everything()`

# Calls

- [full](../../../../../functions/src/llm/agent/tool_profile/ToolSelection/full.md)
- [exposes](../../../../../functions/src/llm/agent/tool_profile/ToolSelection/exposes.md)
- [label](../../../../../functions/src/llm/agent/tool_profile/ToolSelection/label.md)