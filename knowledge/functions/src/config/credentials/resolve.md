---
type: Rust Function
title: resolve
resource: src/config/credentials.rs#L199-L224
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/credentials/present
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/resolve_quiet
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn resolve( spec: &KeySpec, config_value: Option<&str>, lookup: &dyn KeyLookup, ) -> Option<ResolvedKey>`

# Calls

- [present](../../../../functions/src/config/credentials/present.md)
- [resolve_quiet](../../../../functions/src/config/credentials/resolve_quiet.md)