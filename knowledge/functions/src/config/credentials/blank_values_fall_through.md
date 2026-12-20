---
type: Rust Function
title: blank_values_fall_through
resource: src/config/credentials.rs#L338-L359
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/credentials/FakeLookup/with_keyring
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/spec
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn blank_values_fall_through()`

# Calls

- [with_keyring](../../../../functions/src/config/credentials/FakeLookup/with_keyring.md)
- [spec](../../../../functions/src/config/credentials/spec.md)