---
type: Rust Function
title: a_cancelled_reply_keeps_its_partial_text_as_incomplete
resource: src/llm/agent/service.rs#L4987-L4996
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/service/run_cancelled
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/context/AgentContext/from_db_messages
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn a_cancelled_reply_keeps_its_partial_text_as_incomplete()`

# Calls

- [run_cancelled](../../../../../functions/src/llm/agent/service/run_cancelled.md)
- [from_db_messages](../../../../../functions/src/llm/agent/context/AgentContext/from_db_messages.md)