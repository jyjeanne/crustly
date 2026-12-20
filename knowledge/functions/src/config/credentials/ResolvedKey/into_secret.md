---
type: Rust Method
title: into_secret
resource: src/config/credentials.rs#L106-L108
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/secrets/SecretString/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  called_by:
  - target: functions/src/config/secrets/SecretString/load_with_fallback
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn into_secret(self) -> SecretString`

# Calls

- [new](../../../../../functions/src/config/secrets/SecretString/new.md)

# Called by

- [load_with_fallback](../../../../../functions/src/config/secrets/SecretString/load_with_fallback.md)