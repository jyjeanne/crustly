---
type: Rust Function
title: repeated_neighbour
resource: src/llm/tools/edit.rs#L531-L577
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/tools/edit/EditTool/tool/execute
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/edit/a_replacement_that_repeats_the_following_lines_is_caught
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/edit/a_replacement_that_repeats_the_preceding_lines_is_caught
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/edit/ordinary_replacements_are_left_alone
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn repeated_neighbour( content: &str, start: usize, old_text: &str, new_text: &str, ) -> Option<RepeatedNeighbour>`

# Called by

- [execute](../../../../../functions/src/llm/tools/edit/EditTool/tool/execute.md)
- [a_replacement_that_repeats_the_following_lines_is_caught](../../../../../functions/src/llm/tools/edit/a_replacement_that_repeats_the_following_lines_is_caught.md)
- [a_replacement_that_repeats_the_preceding_lines_is_caught](../../../../../functions/src/llm/tools/edit/a_replacement_that_repeats_the_preceding_lines_is_caught.md)
- [ordinary_replacements_are_left_alone](../../../../../functions/src/llm/tools/edit/ordinary_replacements_are_left_alone.md)