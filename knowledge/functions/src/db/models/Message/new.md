---
type: Rust Method
title: new
resource: src/db/models.rs#L250-L265
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/db/models/test_message_new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/db/repository/message/test_message_crud
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/db/repository/message/test_message_list_by_session
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/services/message/MessageService/create_incomplete_message
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`pub fn new(session_id: Uuid, role: String, content: String, sequence: i32) -> Self`

# Called by

- [test_message_new](../../../../../functions/src/db/models/test_message_new.md)
- [test_message_crud](../../../../../functions/src/db/repository/message/test_message_crud.md)
- [test_message_list_by_session](../../../../../functions/src/db/repository/message/test_message_list_by_session.md)
- [create_incomplete_message](../../../../../functions/src/services/message/MessageService/create_incomplete_message.md)