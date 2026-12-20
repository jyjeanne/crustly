---
type: Rust Function
title: builtin_specs
resource: src/config/credentials.rs#L76-L84
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/credentials/KeySpec/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  called_by:
  - target: functions/src/cli/keyring_report
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/builtin_entries_match_keyring_set
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/Config/resolve_provider_api_keys
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/every_builtin_provider_follows_the_same_precedence
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn builtin_specs() -> Vec<KeySpec>`

# Calls

- [new](../../../../functions/src/config/credentials/KeySpec/new.md)

# Called by

- [keyring_report](../../../../functions/src/cli/keyring_report.md)
- [builtin_entries_match_keyring_set](../../../../functions/src/config/credentials/builtin_entries_match_keyring_set.md)
- [resolve_provider_api_keys](../../../../functions/src/config/Config/resolve_provider_api_keys.md)
- [every_builtin_provider_follows_the_same_precedence](../../../../functions/src/config/every_builtin_provider_follows_the_same_precedence.md)