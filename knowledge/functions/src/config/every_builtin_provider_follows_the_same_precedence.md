---
type: Rust Function
title: every_builtin_provider_follows_the_same_precedence
resource: src/config/mod.rs#L1906-L1951
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/credentials/builtin_specs
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/Config/default/default
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/config/credentials/FakeLookup/with_keyring
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/Config/resolve_provider_api_keys
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/api_key
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn every_builtin_provider_follows_the_same_precedence()`

# Calls

- [builtin_specs](../../../functions/src/config/credentials/builtin_specs.md)
- [default](../../../functions/src/config/Config/default/default.md)
- [with_keyring](../../../functions/src/config/credentials/FakeLookup/with_keyring.md)
- [resolve_provider_api_keys](../../../functions/src/config/Config/resolve_provider_api_keys.md)
- [api_key](../../../functions/src/config/api_key.md)