---
type: Rust Method
title: keyring
resource: src/config/credentials.rs#L181-L186
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/credentials/SystemLookup/keyring_enabled
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/secrets/SecretString/from_keyring_optional
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/secrets/SecretString/expose_secret
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn keyring(&self, entry: &str) -> Option<String>`

# Calls

- [keyring_enabled](../../../../../../functions/src/config/credentials/SystemLookup/keyring_enabled.md)
- [from_keyring_optional](../../../../../../functions/src/config/secrets/SecretString/from_keyring_optional.md)
- [expose_secret](../../../../../../functions/src/config/secrets/SecretString/expose_secret.md)