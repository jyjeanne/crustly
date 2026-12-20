---
type: Rust Method
title: memory_command
resource: src/tui/app.rs#L1820-L1864
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/tui/app/App/push_memory_note
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/project/identify
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/tui/app/App/try_handle_slash_command
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn memory_command(&mut self)`

# Calls

- [push_memory_note](../../../../../functions/src/tui/app/App/push_memory_note.md)
- [identify](../../../../../functions/src/memory/project/identify.md)
- [take](../../../../../functions/src/llm/agent/service/PartialReply/take.md)

# Called by

- [try_handle_slash_command](../../../../../functions/src/tui/app/App/try_handle_slash_command.md)