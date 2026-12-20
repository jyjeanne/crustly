---
type: Rust Function
title: shift_tab_works_from_any_mode_not_just_chat
resource: src/tui/app.rs#L4883-L4892
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/tui/app/App/handle_key_event
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/app/App/auto_mode
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn shift_tab_works_from_any_mode_not_just_chat()`

# Calls

- [handle_key_event](../../../../functions/src/tui/app/App/handle_key_event.md)
- [auto_mode](../../../../functions/src/tui/app/App/auto_mode.md)