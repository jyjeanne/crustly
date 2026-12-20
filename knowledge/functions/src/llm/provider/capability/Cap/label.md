---
type: Rust Method
title: label
resource: src/llm/provider/capability.rs#L68-L81
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/capability/Cap/value
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/capability/Capabilities/summary
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`pub fn label(self) -> String`

# Calls

- [value](../../../../../../functions/src/llm/provider/capability/Cap/value.md)

# Called by

- [summary](../../../../../../functions/src/llm/provider/capability/Capabilities/summary.md)