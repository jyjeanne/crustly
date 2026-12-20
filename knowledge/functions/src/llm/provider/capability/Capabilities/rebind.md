---
type: Rust Method
title: rebind
resource: src/llm/provider/capability.rs#L209-L226
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/capability/reset_unless_declared
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/capability/a_new_fingerprint_forgets_what_the_old_one_taught
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn rebind(&mut self, fingerprint: Fingerprint) -> bool`

# Calls

- [reset_unless_declared](../../../../../../functions/src/llm/provider/capability/reset_unless_declared.md)

# Called by

- [a_new_fingerprint_forgets_what_the_old_one_taught](../../../../../../functions/src/llm/provider/capability/a_new_fingerprint_forgets_what_the_old_one_taught.md)