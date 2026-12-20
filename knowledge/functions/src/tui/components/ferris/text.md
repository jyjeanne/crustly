---
type: Rust Function
title: text
resource: src/tui/components/ferris.rs#L103-L105
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/capability/Fingerprint/from_props
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/components/ferris/walking_lines_fill_the_lane_exactly
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_agentic_test/Scripted/answer
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn text(line: &Line<'_>) -> String`

# Called by

- [from_props](../../../../../functions/src/llm/provider/capability/Fingerprint/from_props.md)
- [walking_lines_fill_the_lane_exactly](../../../../../functions/src/tui/components/ferris/walking_lines_fill_the_lane_exactly.md)
- [answer](../../../../../functions/tests/strata_agentic_test/Scripted/answer.md)