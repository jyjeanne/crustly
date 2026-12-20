---
type: Rust Method
title: from_keyring_optional
resource: src/config/secrets.rs#L67-L72
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/cli/cmd_keyring
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/SystemLookup/keylookup/keyring
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn from_keyring_optional(key_name: &str) -> Option<Self>`

# Called by

- [cmd_keyring](../../../../../functions/src/cli/cmd_keyring.md)
- [keyring](../../../../../functions/src/config/credentials/SystemLookup/keylookup/keyring.md)