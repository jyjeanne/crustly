---
type: Rust Function
title: api_key
resource: src/config/mod.rs#L1892-L1902
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/config/every_builtin_provider_follows_the_same_precedence
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/the_openai_config_file_key_is_kept_behind_an_env_key
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/missing_and_blank_keys
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn api_key(config: &Config, provider: &str) -> Option<String>`

# Called by

- [every_builtin_provider_follows_the_same_precedence](../../../functions/src/config/every_builtin_provider_follows_the_same_precedence.md)
- [the_openai_config_file_key_is_kept_behind_an_env_key](../../../functions/src/config/the_openai_config_file_key_is_kept_behind_an_env_key.md)
- [missing_and_blank_keys](../../../functions/src/config/missing_and_blank_keys.md)