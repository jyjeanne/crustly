---
type: Rust Function
title: keyring_report
resource: src/cli/mod.rs#L2620-L2675
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/credentials/builtin_specs
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/resolve_api_key
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/key_spec
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/SystemLookup/keyring_enabled
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/cli/cmd_keyring
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/cli/keyring_list_never_prints_a_key
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn keyring_report( config: &crate::config::Config, lookup: &dyn crate::config::credentials::KeyLookup, ) -> Vec<String>`

# Calls

- [builtin_specs](../../../functions/src/config/credentials/builtin_specs.md)
- [resolve_api_key](../../../functions/src/llm/provider/openai_compatible/resolve_api_key.md)
- [key_spec](../../../functions/src/llm/provider/openai_compatible/key_spec.md)
- [keyring_enabled](../../../functions/src/config/credentials/SystemLookup/keyring_enabled.md)

# Called by

- [cmd_keyring](../../../functions/src/cli/cmd_keyring.md)
- [keyring_list_never_prints_a_key](../../../functions/src/cli/keyring_list_never_prints_a_key.md)