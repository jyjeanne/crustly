---
type: Rust Function
title: api_key
resource: src/config/mod.rs#L1877-L1887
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
  - target: functions/src/config/missing_and_blank_keys
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn api_key(config: &Config, provider: &str) -> Option<String>`

# Called by

- [every_builtin_provider_follows_the_same_precedence](../../../functions/src/config/every_builtin_provider_follows_the_same_precedence.md)
- [missing_and_blank_keys](../../../functions/src/config/missing_and_blank_keys.md)