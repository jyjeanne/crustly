---
type: Rust Function
title: a_disabled_section_stays_disabled
resource: src/config/mod.rs#L1954-L1961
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
---

# Signature

`fn a_disabled_section_stays_disabled()`

# Calls

- [with_keyring](../../../functions/src/config/credentials/FakeLookup/with_keyring.md)
- [resolve_provider_api_keys](../../../functions/src/config/Config/resolve_provider_api_keys.md)