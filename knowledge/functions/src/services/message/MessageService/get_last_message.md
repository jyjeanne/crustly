---
type: Rust Method
title: get_last_message
resource: src/services/message.rs#L205-L208
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/services/message/MessageService/list_messages_for_session
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/Server/last
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub async fn get_last_message(&self, session_id: Uuid) -> Result<Option<Message>>`

# Calls

- [list_messages_for_session](../../../../../functions/src/services/message/MessageService/list_messages_for_session.md)
- [last](../../../../../functions/tests/openai_compatible_test/Server/last.md)