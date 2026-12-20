---
type: Rust Function
title: keys_never_reach_the_logs
resource: src/config/credentials.rs#L465-L487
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
  - target: functions/src/config/credentials/capture_logs
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/spec
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn keys_never_reach_the_logs()`

# Calls

- [with_keyring](../../../../functions/src/config/credentials/FakeLookup/with_keyring.md)
- [capture_logs](../../../../functions/src/config/credentials/capture_logs.md)
- [spec](../../../../functions/src/config/credentials/spec.md)