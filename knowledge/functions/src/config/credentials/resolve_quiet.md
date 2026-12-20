---
type: Rust Function
title: resolve_quiet
resource: src/config/credentials.rs#L226-L252
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/credentials/present
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/config/credentials/resolve
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn resolve_quiet( spec: &KeySpec, config_value: Option<String>, lookup: &dyn KeyLookup, ) -> Option<ResolvedKey>`

# Calls

- [present](../../../../functions/src/config/credentials/present.md)

# Called by

- [resolve](../../../../functions/src/config/credentials/resolve.md)