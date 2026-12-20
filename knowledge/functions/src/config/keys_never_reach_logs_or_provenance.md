---
type: Rust Function
title: keys_never_reach_logs_or_provenance
resource: src/config/mod.rs#L2032-L2048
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
  - target: functions/src/config/Config/resolve_provider_api_keys
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn keys_never_reach_logs_or_provenance()`

# Calls

- [with_keyring](../../../functions/src/config/credentials/FakeLookup/with_keyring.md)
- [capture_logs](../../../functions/src/config/credentials/capture_logs.md)
- [resolve_provider_api_keys](../../../functions/src/config/Config/resolve_provider_api_keys.md)
- [contains](../../../functions/src/memory/vector_index/VectorIndex/contains.md)