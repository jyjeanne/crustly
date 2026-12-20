---
type: Rust Function
title: render_plan_document
resource: src/tui/render.rs#L1537-L1627
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/tui/render/render_plan_task_lines
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/tui/render/render_plan
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn render_plan_document(plan: &crate::plan::PlanDocument, area_width: usize) -> Vec<Line<'_>>`

# Calls

- [render_plan_task_lines](../../../../functions/src/tui/render/render_plan_task_lines.md)

# Called by

- [render_plan](../../../../functions/src/tui/render/render_plan.md)