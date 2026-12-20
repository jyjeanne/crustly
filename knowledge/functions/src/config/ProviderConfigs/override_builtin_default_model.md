---
type: Rust Method
title: override_builtin_default_model
resource: src/config/mod.rs#L973-L1005
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/config/ProviderConfigs/override_default_model
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn override_builtin_default_model(&mut self, model: &str) -> Option<&'static str>`

# Called by

- [override_default_model](../../../../functions/src/config/ProviderConfigs/override_default_model.md)