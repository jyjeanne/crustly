---
type: Rust Method
title: refusal
resource: src/llm/tools/edit.rs#L494-L519
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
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

`fn refusal(&self) -> String`

# Calls

- [take](../../../../../../functions/src/llm/agent/service/PartialReply/take.md)

# Called by

- [execute](../../../../../../functions/src/llm/tools/edit/EditTool/tool/execute.md)
- [a_replacement_that_repeats_the_following_lines_is_caught](../../../../../../functions/src/llm/tools/edit/a_replacement_that_repeats_the_following_lines_is_caught.md)
- [a_replacement_that_repeats_the_preceding_lines_is_caught](../../../../../../functions/src/llm/tools/edit/a_replacement_that_repeats_the_preceding_lines_is_caught.md)