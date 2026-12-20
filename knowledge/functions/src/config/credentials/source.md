---
type: Rust Function
title: source
resource: src/config/credentials.rs#L298-L309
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
  - target: functions/src/config/credentials/ResolvedKey/expose
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/config/credentials/precedence_over_every_combination
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn source(env: bool, keyring: bool, config: bool) -> Option<(String, KeySource)>`

# Calls

- [with_keyring](../../../../functions/src/config/credentials/FakeLookup/with_keyring.md)
- [spec](../../../../functions/src/config/credentials/spec.md)
- [expose](../../../../functions/src/config/credentials/ResolvedKey/expose.md)

# Called by

- [precedence_over_every_combination](../../../../functions/src/config/credentials/precedence_over_every_combination.md)