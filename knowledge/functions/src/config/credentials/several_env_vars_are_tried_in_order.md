---
type: Rust Function
title: several_env_vars_are_tried_in_order
resource: src/config/credentials.rs#L378-L388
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
  - target: functions/src/config/credentials/ResolvedKey/expose
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn several_env_vars_are_tried_in_order()`

# Calls

- [new](../../../../functions/src/config/credentials/KeySpec/new.md)
- [expose](../../../../functions/src/config/credentials/ResolvedKey/expose.md)