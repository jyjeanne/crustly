---
type: Rust Module
title: credentials
resource: src/config/credentials.rs#L1-L496
generated:
  by: okf-rs/0.8.0
relationships:
  imports:
  - target: external/super-secrets-secretstring
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-fmt
    resolved_by: tree-sitter
    confidence: exact
  - target: external/super
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-collections-hashmap
    resolved_by: tree-sitter
    confidence: exact
  - target: external/std-sync-arc-mutex
    resolved_by: tree-sitter
    confidence: exact
  - target: external/keysource
    resolved_by: tree-sitter
    confidence: exact
  member_of:
  - target: packages/crustly
    resolved_by: tree-sitter
    confidence: exact
---

# Contains

- [KeySource](../../../classes/src/config/credentials/KeySource.md)
- [label](../../../functions/src/config/credentials/KeySource/label.md)
- [fmt](../../../functions/src/config/credentials/KeySource/fmt-display/fmt.md)
- [KeySpec](../../../classes/src/config/credentials/KeySpec.md)
- [new](../../../functions/src/config/credentials/KeySpec/new.md)
- [keyring_entry](../../../functions/src/config/credentials/keyring_entry.md)
- [builtin_specs](../../../functions/src/config/credentials/builtin_specs.md)
- [ResolvedKey](../../../classes/src/config/credentials/ResolvedKey.md)
- [expose](../../../functions/src/config/credentials/ResolvedKey/expose.md)
- [into_value](../../../functions/src/config/credentials/ResolvedKey/into_value.md)
- [into_secret](../../../functions/src/config/credentials/ResolvedKey/into_secret.md)
- [provenance](../../../functions/src/config/credentials/ResolvedKey/provenance.md)
- [describe](../../../functions/src/config/credentials/ResolvedKey/describe.md)
- [KeyProvenance](../../../classes/src/config/credentials/KeyProvenance.md)
- [describe](../../../functions/src/config/credentials/KeyProvenance/describe.md)
- [fmt](../../../functions/src/config/credentials/ResolvedKey/fmt-debug/fmt.md)
- [KeyLookup](../../../interfaces/src/config/credentials/KeyLookup.md)
- [SystemLookup](../../../classes/src/config/credentials/SystemLookup.md)
- [keyring_enabled](../../../functions/src/config/credentials/SystemLookup/keyring_enabled.md)
- [keyring_enabled_from](../../../functions/src/config/credentials/keyring_enabled_from.md)
- [env](../../../functions/src/config/credentials/SystemLookup/keylookup/env.md)
- [keyring](../../../functions/src/config/credentials/SystemLookup/keylookup/keyring.md)
- [present](../../../functions/src/config/credentials/present.md)
- [resolve](../../../functions/src/config/credentials/resolve.md)
- [resolve_quiet](../../../functions/src/config/credentials/resolve_quiet.md)
- [FakeLookup](../../../classes/src/config/credentials/FakeLookup.md)
- [with_env](../../../functions/src/config/credentials/FakeLookup/with_env.md)
- [with_keyring](../../../functions/src/config/credentials/FakeLookup/with_keyring.md)
- [env](../../../functions/src/config/credentials/FakeLookup/keylookup/env.md)
- [keyring](../../../functions/src/config/credentials/FakeLookup/keylookup/keyring.md)
- [key](../../../functions/src/config/credentials/key.md)
- [spec](../../../functions/src/config/credentials/spec.md)
- [source](../../../functions/src/config/credentials/source.md)
- [precedence_over_every_combination](../../../functions/src/config/credentials/precedence_over_every_combination.md)
- [blank_values_fall_through](../../../functions/src/config/credentials/blank_values_fall_through.md)
- [values_are_trimmed](../../../functions/src/config/credentials/values_are_trimmed.md)
- [missing_everywhere_is_none](../../../functions/src/config/credentials/missing_everywhere_is_none.md)
- [several_env_vars_are_tried_in_order](../../../functions/src/config/credentials/several_env_vars_are_tried_in_order.md)
- [the_keyring_is_not_read_when_the_environment_answers](../../../functions/src/config/credentials/the_keyring_is_not_read_when_the_environment_answers.md)
- [builtin_entries_match_keyring_set](../../../functions/src/config/credentials/builtin_entries_match_keyring_set.md)
- [no_keyring_switch](../../../functions/src/config/credentials/no_keyring_switch.md)
- [Captured](../../../classes/src/config/credentials/Captured.md)
- [write](../../../functions/src/config/credentials/Captured/std-io-write/write.md)
- [flush](../../../functions/src/config/credentials/Captured/std-io-write/flush.md)
- [make_writer](../../../functions/src/config/credentials/Captured/tracing-subscriber-fmt-makewriter-a/make_writer.md)
- [capture_logs](../../../functions/src/config/credentials/capture_logs.md)
- [keys_never_reach_the_logs](../../../functions/src/config/credentials/keys_never_reach_the_logs.md)
- [debug_and_describe_are_redacted](../../../functions/src/config/credentials/debug_and_describe_are_redacted.md)

# Imports

- `super::secrets::SecretString`
- `std::fmt`
- `super::*`
- `std::collections::HashMap`
- `std::sync::{Arc, Mutex}`
- `KeySource::*`

# Member of

- [crustly](../../../packages/crustly.md)