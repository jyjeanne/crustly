---
type: Rust Function
title: render_approval_preview
resource: src/tui/render.rs#L1798-L1814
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

`fn render_approval_preview(request: &super::events::ToolApprovalRequest) -> Vec<Line<'_>>`

# Called by

- [render_approval](../../../../functions/src/tui/render/render_approval.md)