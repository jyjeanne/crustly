---
type: Rust Method
title: kind
resource: src/llm/agent/prefix.rs#L79-L88
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/agent/prefix/PrefixTracker/observe
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/sandbox/strip_verbatim_prefix
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/task/FileLock/acquire
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/transfer/import_from_notes
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/app/App/check_and_load_plan
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn kind(self) -> &'static str`

# Called by

- [observe](../../../../../../functions/src/llm/agent/prefix/PrefixTracker/observe.md)
- [strip_verbatim_prefix](../../../../../../functions/src/llm/tools/sandbox/strip_verbatim_prefix.md)
- [acquire](../../../../../../functions/src/llm/tools/task/FileLock/acquire.md)
- [import_from_notes](../../../../../../functions/src/memory/transfer/import_from_notes.md)
- [check_and_load_plan](../../../../../../functions/src/tui/app/App/check_and_load_plan.md)