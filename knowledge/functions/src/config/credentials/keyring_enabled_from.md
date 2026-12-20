---
type: Rust Function
title: keyring_enabled_from
resource: src/config/credentials.rs#L169-L174
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/config/credentials/SystemLookup/keyring_enabled
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/no_keyring_switch
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn keyring_enabled_from(value: Option<&str>) -> bool`

# Called by

- [keyring_enabled](../../../../functions/src/config/credentials/SystemLookup/keyring_enabled.md)
- [no_keyring_switch](../../../../functions/src/config/credentials/no_keyring_switch.md)