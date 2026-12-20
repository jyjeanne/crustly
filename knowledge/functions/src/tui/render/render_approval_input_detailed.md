---
type: Rust Function
title: render_approval_input_detailed
resource: src/tui/render.rs#L1818-L1836
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/tui/render/render_approval
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn render_approval_input_detailed(request: &super::events::ToolApprovalRequest) -> Vec<Line<'_>>`

# Called by

- [render_approval](../../../../functions/src/tui/render/render_approval.md)