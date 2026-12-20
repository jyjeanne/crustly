---
type: Rust Method
title: add_paths
resource: src/db/repository/memory.rs#L297-L308
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/memory/MemoryStore/add_paths
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`pub async fn add_paths(&self, id: Uuid, globs: &[String]) -> Result<()>`

# Called by

- [add_paths](../../../../../../functions/src/memory/MemoryStore/add_paths.md)