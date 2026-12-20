---
type: Rust Function
title: debug_and_describe_are_redacted
resource: src/config/credentials.rs#L490-L495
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
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn debug_and_describe_are_redacted()`

# Calls

- [with_keyring](../../../../functions/src/config/credentials/FakeLookup/with_keyring.md)
- [spec](../../../../functions/src/config/credentials/spec.md)
- [contains](../../../../functions/src/memory/vector_index/VectorIndex/contains.md)