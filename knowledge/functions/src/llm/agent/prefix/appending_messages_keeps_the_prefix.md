---
type: Rust Function
title: appending_messages_keeps_the_prefix
resource: src/llm/agent/prefix.rs#L238-L256
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/prefix/PrefixTracker/stats
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/prefix/PrefixTracker/observe
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/MemoryStore/all
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/prefix/PrefixChange/is_stable
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn appending_messages_keeps_the_prefix()`

# Calls

- [stats](../../../../../functions/src/llm/agent/prefix/PrefixTracker/stats.md)
- [observe](../../../../../functions/src/llm/agent/prefix/PrefixTracker/observe.md)
- [all](../../../../../functions/src/memory/MemoryStore/all.md)
- [is_stable](../../../../../functions/src/llm/agent/prefix/PrefixChange/is_stable.md)