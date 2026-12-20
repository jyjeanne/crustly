---
type: Rust Method
title: create_incomplete_message
resource: src/services/message.rs#L108-L120
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/db/repository/message/MessageRepository/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/services/ServiceContext/pool
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/db/models/Message/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/db/repository/message/MessageRepository/create
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/services/ServiceManager/context
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/agent/service/AgentService/store_partial_text
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub async fn create_incomplete_message( &self, session_id: Uuid, partial_text: String, ) -> Result<Message>`

# Calls

- [new](../../../../../functions/src/db/repository/message/MessageRepository/new.md)
- [pool](../../../../../functions/src/services/ServiceContext/pool.md)
- [new](../../../../../functions/src/db/models/Message/new.md)
- [create](../../../../../functions/src/db/repository/message/MessageRepository/create.md)
- [context](../../../../../functions/src/services/ServiceManager/context.md)

# Called by

- [store_partial_text](../../../../../functions/src/llm/agent/service/AgentService/store_partial_text.md)