---
type: Rust Function
title: a_replace_all_that_would_repeat_a_neighbour_is_refused
resource: src/llm/tools/edit.rs#L949-L973
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/tools/edit/EditTool/tool/execute
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/memory/code_knowledge/CodeKnowledge/exists
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn a_replace_all_that_would_repeat_a_neighbour_is_refused()`

# Calls

- [execute](../../../../../functions/src/llm/tools/edit/EditTool/tool/execute.md)
- [exists](../../../../../functions/src/memory/code_knowledge/CodeKnowledge/exists.md)