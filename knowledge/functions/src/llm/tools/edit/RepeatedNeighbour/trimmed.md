---
type: Rust Method
title: trimmed
resource: src/llm/tools/edit.rs#L468-L474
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
---

# Signature

`fn trimmed(&self, new_text: &str) -> String`

# Called by

- [execute](../../../../../../functions/src/llm/tools/edit/EditTool/tool/execute.md)
- [a_replacement_that_repeats_the_following_lines_is_caught](../../../../../../functions/src/llm/tools/edit/a_replacement_that_repeats_the_following_lines_is_caught.md)
- [a_replacement_that_repeats_the_preceding_lines_is_caught](../../../../../../functions/src/llm/tools/edit/a_replacement_that_repeats_the_preceding_lines_is_caught.md)