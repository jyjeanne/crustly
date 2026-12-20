---
type: Rust Function
title: an_interrupted_reply_is_stored_incomplete_and_never_replayed
resource: src/llm/agent/service.rs#L4819-L4845
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/service/run_interrupted
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/context/AgentContext/from_db_messages
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn an_interrupted_reply_is_stored_incomplete_and_never_replayed()`

# Calls

- [run_interrupted](../../../../../functions/src/llm/agent/service/run_interrupted.md)
- [from_db_messages](../../../../../functions/src/llm/agent/context/AgentContext/from_db_messages.md)