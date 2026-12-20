---
type: Rust Function
title: the_openai_config_file_key_is_kept_behind_an_env_key
resource: src/config/mod.rs#L1983-L2002
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/Config/resolve_provider_api_keys
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/api_key
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn the_openai_config_file_key_is_kept_behind_an_env_key()`

# Calls

- [resolve_provider_api_keys](../../../functions/src/config/Config/resolve_provider_api_keys.md)
- [api_key](../../../functions/src/config/api_key.md)