---
type: Rust Function
title: compare
resource: src/llm/agent/prefix.rs#L91-L123
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/agent/prefix/PrefixTracker/observe
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn compare(old: &Snapshot, new: &Snapshot) -> PrefixChange`

# Called by

- [observe](../../../../../functions/src/llm/agent/prefix/PrefixTracker/observe.md)