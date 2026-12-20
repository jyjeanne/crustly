---
type: Rust Function
title: present
resource: src/config/credentials.rs#L189-L193
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/config/credentials/resolve
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/resolve_quiet
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn present(value: Option<String>) -> Option<String>`

# Called by

- [resolve](../../../../functions/src/config/credentials/resolve.md)
- [resolve_quiet](../../../../functions/src/config/credentials/resolve_quiet.md)