---
type: Rust Method
title: new
resource: src/config/credentials.rs#L60-L66
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/config/credentials/spec
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/config/credentials/several_env_vars_are_tried_in_order
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/config/credentials/builtin_specs
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`pub fn new(provider: &str, env_vars: &[&str]) -> Self`

# Called by

- [spec](../../../../../functions/src/config/credentials/spec.md)
- [several_env_vars_are_tried_in_order](../../../../../functions/src/config/credentials/several_env_vars_are_tried_in_order.md)
- [builtin_specs](../../../../../functions/src/config/credentials/builtin_specs.md)