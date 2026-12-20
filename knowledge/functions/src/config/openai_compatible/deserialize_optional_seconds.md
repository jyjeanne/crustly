---
type: Rust Function
title: deserialize_optional_seconds
resource: src/config/openai_compatible.rs#L182-L200
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/secrets/SecretString/deserialize-de/deserialize
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn deserialize_optional_seconds<'de, D>(deserializer: D) -> Result<Option<u64>, D::Error> where D: Deserializer<'de>,`

# Calls

- [deserialize](../../../../functions/src/config/secrets/SecretString/deserialize-de/deserialize.md)