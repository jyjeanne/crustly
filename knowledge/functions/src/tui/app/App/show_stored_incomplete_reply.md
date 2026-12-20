---
type: Rust Method
title: show_stored_incomplete_reply
resource: src/tui/app.rs#L3171-L3188
visibility: private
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
  - target: functions/src/tui/app/DisplayMessage/from-message/from
    resolved_by: tree-sitter-receiver
    confidence: semantic
  called_by:
  - target: functions/src/tui/app/App/handle_event
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn show_stored_incomplete_reply(&mut self, session_id: Uuid)`

# Calls

- [list_messages_for_session](../../../../../functions/src/services/message/MessageService/list_messages_for_session.md)
- [last](../../../../../functions/tests/openai_compatible_test/Server/last.md)
- [from](../../../../../functions/src/tui/app/DisplayMessage/from-message/from.md)

# Called by

- [handle_event](../../../../../functions/src/tui/app/App/handle_event.md)