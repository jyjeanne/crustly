---
type: Rust Function
title: spec
resource: src/config/credentials.rs#L294-L296
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/credentials/KeySpec/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  called_by:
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
  - target: functions/src/config/credentials/values_are_trimmed
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/missing_everywhere_is_none
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn spec() -> KeySpec`

# Calls

- [new](../../../../functions/src/config/credentials/KeySpec/new.md)

# Called by

- [source](../../../../functions/src/config/credentials/source.md)
- [blank_values_fall_through](../../../../functions/src/config/credentials/blank_values_fall_through.md)
- [the_keyring_is_not_read_when_the_environment_answers](../../../../functions/src/config/credentials/the_keyring_is_not_read_when_the_environment_answers.md)
- [keys_never_reach_the_logs](../../../../functions/src/config/credentials/keys_never_reach_the_logs.md)
- [debug_and_describe_are_redacted](../../../../functions/src/config/credentials/debug_and_describe_are_redacted.md)
- [values_are_trimmed](../../../../functions/src/config/credentials/values_are_trimmed.md)
- [missing_everywhere_is_none](../../../../functions/src/config/credentials/missing_everywhere_is_none.md)