---
type: Rust Function
title: run_interrupted
resource: src/llm/agent/service.rs#L4771-L4813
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
  - target: functions/src/llm/tools/registry/ToolRegistry/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/tools/registry/ToolRegistry/register
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/agent/service/AgentService/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/agent/service/AgentService/with_tool_registry
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/AgentService/with_auto_approve_tools
    resolved_by: tree-sitter
    confidence: exact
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
  - target: functions/src/llm/agent/service/an_interrupted_reply_is_stored_incomplete_and_never_replayed
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/a_timeout_after_text_is_an_interruption
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn run_interrupted( error: fn() -> crate::llm::provider::ProviderError, ) -> ( Result<AgentResponse>, Vec<crate::db::models::Message>, usize, )`

# Calls

- [test_context](../../../../../functions/src/llm/agent/service/test_context.md)
- [session_for](../../../../../functions/src/llm/agent/service/session_for.md)
- [new](../../../../../functions/src/llm/tools/registry/ToolRegistry/new.md)
- [register](../../../../../functions/src/llm/tools/registry/ToolRegistry/register.md)
- [new](../../../../../functions/src/llm/agent/service/AgentService/new.md)
- [with_tool_registry](../../../../../functions/src/llm/agent/service/AgentService/with_tool_registry.md)
- [with_auto_approve_tools](../../../../../functions/src/llm/agent/service/AgentService/with_auto_approve_tools.md)
- [send_message_with_tools_and_mode_streaming](../../../../../functions/src/llm/agent/service/AgentService/send_message_with_tools_and_mode_streaming.md)
- [new](../../../../../functions/src/services/message/MessageService/new.md)
- [list_messages_for_session](../../../../../functions/src/services/message/MessageService/list_messages_for_session.md)

# Called by

- [an_interrupted_reply_is_stored_incomplete_and_never_replayed](../../../../../functions/src/llm/agent/service/an_interrupted_reply_is_stored_incomplete_and_never_replayed.md)
- [a_timeout_after_text_is_an_interruption](../../../../../functions/src/llm/agent/service/a_timeout_after_text_is_an_interruption.md)