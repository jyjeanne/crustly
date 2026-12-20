---
type: Rust Function
title: run_cancelled
resource: src/llm/agent/service.rs#L4911-L4946
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/service/test_context
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/session_for
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/AgentService/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/agent/service/AgentService/send_message_with_tools_and_mode_streaming
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/services/message/MessageService/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/services/message/MessageService/list_messages_for_session
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/agent/service/a_cancelled_reply_keeps_its_partial_text_as_incomplete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/a_reply_cancelled_before_any_text_stores_nothing
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn run_cancelled( text: Vec<&'static str>, chunks: usize, ) -> (Result<AgentResponse>, Vec<crate::db::models::Message>)`

# Calls

- [test_context](../../../../../functions/src/llm/agent/service/test_context.md)
- [session_for](../../../../../functions/src/llm/agent/service/session_for.md)
- [new](../../../../../functions/src/llm/agent/service/AgentService/new.md)
- [send_message_with_tools_and_mode_streaming](../../../../../functions/src/llm/agent/service/AgentService/send_message_with_tools_and_mode_streaming.md)
- [new](../../../../../functions/src/services/message/MessageService/new.md)
- [list_messages_for_session](../../../../../functions/src/services/message/MessageService/list_messages_for_session.md)

# Called by

- [a_cancelled_reply_keeps_its_partial_text_as_incomplete](../../../../../functions/src/llm/agent/service/a_cancelled_reply_keeps_its_partial_text_as_incomplete.md)
- [a_reply_cancelled_before_any_text_stores_nothing](../../../../../functions/src/llm/agent/service/a_reply_cancelled_before_any_text_stores_nothing.md)