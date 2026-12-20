---
type: Rust Function
title: debug_log_files_are_findable_by_the_readers
resource: src/logging.rs#L346-L376
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/service/subagents/ChildTemplate/build
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/Captured/std-io-write/flush
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn debug_log_files_are_findable_by_the_readers()`

# Calls

- [build](../../../functions/src/llm/agent/service/subagents/ChildTemplate/build.md)
- [flush](../../../functions/src/config/credentials/Captured/std-io-write/flush.md)