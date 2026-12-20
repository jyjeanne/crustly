---
type: Rust Function
title: render_thinking_block
resource: src/tui/render.rs#L401-L437
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/tui/render/render_message_lines
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn render_thinking_block(msg: &super::app::DisplayMessage) -> Vec<Line<'static>>`

# Called by

- [render_message_lines](../../../../functions/src/tui/render/render_message_lines.md)