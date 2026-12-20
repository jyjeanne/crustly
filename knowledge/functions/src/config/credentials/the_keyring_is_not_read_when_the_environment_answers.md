---
type: Rust Function
title: the_keyring_is_not_read_when_the_environment_answers
resource: src/config/credentials.rs#L392-L398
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

`fn the_keyring_is_not_read_when_the_environment_answers()`

# Calls

- [with_keyring](../../../../functions/src/config/credentials/FakeLookup/with_keyring.md)
- [spec](../../../../functions/src/config/credentials/spec.md)