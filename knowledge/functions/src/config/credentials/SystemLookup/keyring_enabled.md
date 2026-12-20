---
type: Rust Method
title: keyring_enabled
resource: src/config/credentials.rs#L164-L166
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/credentials/keyring_enabled_from
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/cli/keyring_report
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/SystemLookup/keylookup/keyring
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn keyring_enabled(&self) -> bool`

# Calls

- [keyring_enabled_from](../../../../../functions/src/config/credentials/keyring_enabled_from.md)

# Called by

- [keyring_report](../../../../../functions/src/cli/keyring_report.md)
- [keyring](../../../../../functions/src/config/credentials/SystemLookup/keylookup/keyring.md)