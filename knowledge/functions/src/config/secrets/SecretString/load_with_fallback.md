---
type: Rust Method
title: load_with_fallback
resource: src/config/secrets.rs#L107-L115
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/credentials/ResolvedKey/into_secret
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/config/secrets/ProviderSecrets/load_with_fallback
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`pub fn load_with_fallback(key_name: &str, env_var: &str) -> Option<Self>`

# Calls

- [into_secret](../../../../../functions/src/config/credentials/ResolvedKey/into_secret.md)

# Called by

- [load_with_fallback](../../../../../functions/src/config/secrets/ProviderSecrets/load_with_fallback.md)