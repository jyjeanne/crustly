---
type: Rust Function
title: keyring_list_never_prints_a_key
resource: src/cli/mod.rs#L4136-L4171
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
  - target: functions/src/config/Config/resolve_provider_api_keys
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/cli/keyring_report
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/MemoryStore/find
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn keyring_list_never_prints_a_key()`

# Calls

- [with_keyring](../../../functions/src/config/credentials/FakeLookup/with_keyring.md)
- [resolve_provider_api_keys](../../../functions/src/config/Config/resolve_provider_api_keys.md)
- [keyring_report](../../../functions/src/cli/keyring_report.md)
- [find](../../../functions/src/memory/MemoryStore/find.md)
- [contains](../../../functions/src/memory/vector_index/VectorIndex/contains.md)