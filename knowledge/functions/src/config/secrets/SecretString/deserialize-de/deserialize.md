---
type: Rust Method
title: deserialize
resource: src/config/secrets.rs#L162-L168
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/secrets/SecretString/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  called_by:
  - target: functions/src/config/openai_compatible/deserialize_optional_seconds
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn deserialize<D>(deserializer: D) -> Result<Self, D::Error> where D: serde::Deserializer<'de>,`

# Calls

- [new](../../../../../../functions/src/config/secrets/SecretString/new.md)

# Called by

- [deserialize_optional_seconds](../../../../../../functions/src/config/openai_compatible/deserialize_optional_seconds.md)