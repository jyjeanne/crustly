---
type: Rust Function
title: render_plan_task_lines
resource: src/tui/render.rs#L1498-L1533
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/plan/PlanTask/complexity_stars
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/tui/render/render_plan_document
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn render_plan_task_lines(task: &crate::plan::PlanTask, idx: usize) -> Vec<Line<'_>>`

# Calls

- [complexity_stars](../../../../functions/src/plan/PlanTask/complexity_stars.md)

# Called by

- [render_plan_document](../../../../functions/src/tui/render/render_plan_document.md)