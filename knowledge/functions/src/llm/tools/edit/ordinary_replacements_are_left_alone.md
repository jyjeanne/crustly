---
type: Rust Function
title: ordinary_replacements_are_left_alone
resource: src/llm/tools/edit.rs#L625-L653
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/memory/MemoryStore/find
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/edit/repeated_neighbour
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn ordinary_replacements_are_left_alone()`

# Calls

- [find](../../../../../functions/src/memory/MemoryStore/find.md)
- [repeated_neighbour](../../../../../functions/src/llm/tools/edit/repeated_neighbour.md)