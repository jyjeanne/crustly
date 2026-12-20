---
type: Rust Method
title: builtin_section
resource: src/config/mod.rs#L891-L901
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/config/Config/resolve_provider_api_keys
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn builtin_section(&mut self, name: &str) -> Option<&mut Option<ProviderConfig>>`

# Called by

- [resolve_provider_api_keys](../../../../functions/src/config/Config/resolve_provider_api_keys.md)