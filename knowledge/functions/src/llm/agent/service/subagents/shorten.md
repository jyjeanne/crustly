---
type: Rust Function
title: shorten
resource: src/llm/agent/service/subagents.rs#L364-L370
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/agent/service/subagents/execute
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn shorten(answer: &str) -> String`

# Calls

- [take](../../../../../../functions/src/llm/agent/service/PartialReply/take.md)

# Called by

- [execute](../../../../../../functions/src/llm/agent/service/subagents/execute.md)