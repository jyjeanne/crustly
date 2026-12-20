---
type: Rust Function
title: confirm
resource: src/cli/mod.rs#L1381-L1388
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/credentials/Captured/std-io-write/flush
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/cli/cmd_memory
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn confirm(question: &str) -> Result<bool>`

# Calls

- [flush](../../../functions/src/config/credentials/Captured/std-io-write/flush.md)

# Called by

- [cmd_memory](../../../functions/src/cli/cmd_memory.md)