---
type: Rust Method
title: notify
resource: src/memory/mod.rs#L867-L880
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/memory/MemoryStore/save_with
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`fn notify(&self, scope: &MemoryScope, category: &str, id: Uuid, content: &str)`

# Called by

- [save_with](../../../../functions/src/memory/MemoryStore/save_with.md)