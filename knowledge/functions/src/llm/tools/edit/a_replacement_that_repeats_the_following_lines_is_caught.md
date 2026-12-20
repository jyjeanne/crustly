---
type: Rust Function
title: a_replacement_that_repeats_the_following_lines_is_caught
resource: src/llm/tools/edit.rs#L589-L607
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
  - target: functions/src/llm/tools/edit/RepeatedNeighbour/refusal
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/edit/RepeatedNeighbour/trimmed
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn a_replacement_that_repeats_the_following_lines_is_caught()`

# Calls

- [find](../../../../../functions/src/memory/MemoryStore/find.md)
- [repeated_neighbour](../../../../../functions/src/llm/tools/edit/repeated_neighbour.md)
- [refusal](../../../../../functions/src/llm/tools/edit/RepeatedNeighbour/refusal.md)
- [trimmed](../../../../../functions/src/llm/tools/edit/RepeatedNeighbour/trimmed.md)