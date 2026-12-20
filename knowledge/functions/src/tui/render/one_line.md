---
type: Rust Function
title: one_line
resource: src/tui/render.rs#L1045-L1054
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/tui/render/render_memory
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn one_line(text: &str, width: usize) -> String`

# Calls

- [take](../../../../functions/src/llm/agent/service/PartialReply/take.md)

# Called by

- [render_memory](../../../../functions/src/tui/render/render_memory.md)