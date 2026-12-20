---
type: Rust Method
title: store_incomplete_reply
resource: src/llm/agent/service.rs#L1597-L1610
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/service/AgentService/store_partial_text
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/agent/service/AgentService/send_message_with_tools_inner
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn store_incomplete_reply( message_service: &MessageService, session_id: Uuid, error: &AgentError, )`

# Calls

- [store_partial_text](../../../../../../functions/src/llm/agent/service/AgentService/store_partial_text.md)

# Called by

- [send_message_with_tools_inner](../../../../../../functions/src/llm/agent/service/AgentService/send_message_with_tools_inner.md)