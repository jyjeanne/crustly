---
type: Rust Function
title: hash_of
resource: src/llm/agent/prefix.rs#L20-L28
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/agent/prefix/Snapshot/of
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn hash_of<T: serde::Serialize + ?Sized>(value: &T) -> u64`

# Called by

- [of](../../../../../functions/src/llm/agent/prefix/Snapshot/of.md)