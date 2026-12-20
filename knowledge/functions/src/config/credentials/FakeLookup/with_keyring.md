---
type: Rust Method
title: with_keyring
resource: src/config/credentials.rs#L273-L276
tags:
- test
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/cli/keyring_list_never_prints_a_key
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/source
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/blank_values_fall_through
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/the_keyring_is_not_read_when_the_environment_answers
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/keys_never_reach_the_logs
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/debug_and_describe_are_redacted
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
  - target: functions/src/config/missing_and_blank_keys
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/keys_never_reach_logs_or_provenance
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/key_resolution_precedence
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn with_keyring(mut self, entry: &str, value: &str) -> Self`

# Called by

- [keyring_list_never_prints_a_key](../../../../../functions/src/cli/keyring_list_never_prints_a_key.md)
- [source](../../../../../functions/src/config/credentials/source.md)
- [blank_values_fall_through](../../../../../functions/src/config/credentials/blank_values_fall_through.md)
- [the_keyring_is_not_read_when_the_environment_answers](../../../../../functions/src/config/credentials/the_keyring_is_not_read_when_the_environment_answers.md)
- [keys_never_reach_the_logs](../../../../../functions/src/config/credentials/keys_never_reach_the_logs.md)
- [debug_and_describe_are_redacted](../../../../../functions/src/config/credentials/debug_and_describe_are_redacted.md)
- [every_builtin_provider_follows_the_same_precedence](../../../../../functions/src/config/every_builtin_provider_follows_the_same_precedence.md)
- [a_keyring_key_enables_a_provider_without_a_section](../../../../../functions/src/config/a_keyring_key_enables_a_provider_without_a_section.md)
- [a_disabled_section_stays_disabled](../../../../../functions/src/config/a_disabled_section_stays_disabled.md)
- [missing_and_blank_keys](../../../../../functions/src/config/missing_and_blank_keys.md)
- [keys_never_reach_logs_or_provenance](../../../../../functions/src/config/keys_never_reach_logs_or_provenance.md)
- [key_resolution_precedence](../../../../../functions/src/llm/provider/openai_compatible/key_resolution_precedence.md)