---
type: Rust Method
title: store_partial_text
resource: src/llm/agent/service.rs#L1614-L1631
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/types/extract_think_tags
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/services/message/MessageService/create_incomplete_message
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/agent/service/AgentService/send_message_with_tools_inner
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/AgentService/store_incomplete_reply
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn store_partial_text( message_service: &MessageService, session_id: Uuid, partial_text: &str, reason: &str, )`

# Calls

- [extract_think_tags](../../../../../../functions/src/llm/provider/types/extract_think_tags.md)
- [create_incomplete_message](../../../../../../functions/src/services/message/MessageService/create_incomplete_message.md)

# Called by

- [send_message_with_tools_inner](../../../../../../functions/src/llm/agent/service/AgentService/send_message_with_tools_inner.md)
- [store_incomplete_reply](../../../../../../functions/src/llm/agent/service/AgentService/store_incomplete_reply.md)