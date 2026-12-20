---
type: Rust Function
title: the_earliest_change_is_reported
resource: src/llm/agent/prefix.rs#L259-L297
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/prefix/PrefixTracker/observe
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/prefix/PrefixTracker/stats
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn the_earliest_change_is_reported()`

# Calls

- [observe](../../../../../functions/src/llm/agent/prefix/PrefixTracker/observe.md)
- [stats](../../../../../functions/src/llm/agent/prefix/PrefixTracker/stats.md)