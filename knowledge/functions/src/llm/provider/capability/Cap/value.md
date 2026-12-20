---
type: Rust Method
title: value
resource: src/llm/provider/capability.rs#L37-L42
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/capability/Cap/label
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/capability/Capabilities/any_known
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/capability/unknown_is_neither_yes_nor_no
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn value(self) -> Option<bool>`

# Called by

- [label](../../../../../../functions/src/llm/provider/capability/Cap/label.md)
- [any_known](../../../../../../functions/src/llm/provider/capability/Capabilities/any_known.md)
- [unknown_is_neither_yes_nor_no](../../../../../../functions/src/llm/provider/capability/unknown_is_neither_yes_nor_no.md)