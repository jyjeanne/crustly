---
type: Rust Function
title: capture_logs
resource: src/config/credentials.rs#L451-L461
tags:
- test
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/config/credentials/keys_never_reach_the_logs
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/keys_never_reach_logs_or_provenance
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub(crate) fn capture_logs(f: impl FnOnce()) -> String`

# Called by

- [keys_never_reach_the_logs](../../../../functions/src/config/credentials/keys_never_reach_the_logs.md)
- [keys_never_reach_logs_or_provenance](../../../../functions/src/config/keys_never_reach_logs_or_provenance.md)