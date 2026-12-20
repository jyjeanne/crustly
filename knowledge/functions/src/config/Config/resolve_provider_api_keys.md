---
type: Rust Method
title: resolve_provider_api_keys
resource: src/config/mod.rs#L1685-L1728
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/credentials/builtin_specs
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/ProviderConfigs/builtin_section
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/ResolvedKey/expose
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/ResolvedKey/provenance
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/ResolvedKey/into_value
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/cli/keyring_list_never_prints_a_key
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/Config/load_provider_api_keys
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/every_builtin_provider_follows_the_same_precedence
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/a_keyring_key_enables_a_provider_without_a_section
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/a_disabled_section_stays_disabled
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/the_openai_config_file_key_is_kept_behind_an_env_key
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/missing_and_blank_keys
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/keys_never_reach_logs_or_provenance
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn resolve_provider_api_keys(config: &mut Self, lookup: &dyn credentials::KeyLookup)`

# Calls

- [builtin_specs](../../../../functions/src/config/credentials/builtin_specs.md)
- [builtin_section](../../../../functions/src/config/ProviderConfigs/builtin_section.md)
- [expose](../../../../functions/src/config/credentials/ResolvedKey/expose.md)
- [provenance](../../../../functions/src/config/credentials/ResolvedKey/provenance.md)
- [into_value](../../../../functions/src/config/credentials/ResolvedKey/into_value.md)

# Called by

- [keyring_list_never_prints_a_key](../../../../functions/src/cli/keyring_list_never_prints_a_key.md)
- [load_provider_api_keys](../../../../functions/src/config/Config/load_provider_api_keys.md)
- [every_builtin_provider_follows_the_same_precedence](../../../../functions/src/config/every_builtin_provider_follows_the_same_precedence.md)
- [a_keyring_key_enables_a_provider_without_a_section](../../../../functions/src/config/a_keyring_key_enables_a_provider_without_a_section.md)
- [a_disabled_section_stays_disabled](../../../../functions/src/config/a_disabled_section_stays_disabled.md)
- [the_openai_config_file_key_is_kept_behind_an_env_key](../../../../functions/src/config/the_openai_config_file_key_is_kept_behind_an_env_key.md)
- [missing_and_blank_keys](../../../../functions/src/config/missing_and_blank_keys.md)
- [keys_never_reach_logs_or_provenance](../../../../functions/src/config/keys_never_reach_logs_or_provenance.md)