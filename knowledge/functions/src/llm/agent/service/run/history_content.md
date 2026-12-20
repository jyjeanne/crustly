---
type: Rust Function
title: history_content
resource: src/llm/agent/service/run.rs#L613-L627
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/agent/service/run/AgentRun/run
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/run/AgentRun/finish
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn history_content(content: &[ContentBlock]) -> Vec<ContentBlock>`

# Called by

- [run](../../../../../../functions/src/llm/agent/service/run/AgentRun/run.md)
- [finish](../../../../../../functions/src/llm/agent/service/run/AgentRun/finish.md)