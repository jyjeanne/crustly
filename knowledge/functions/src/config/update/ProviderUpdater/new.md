---
type: Rust Method
title: new
resource: src/config/update.rs#L22-L27
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/config/update/test_should_update_when_disabled
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/config/update/test_should_update_when_never_updated
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`pub fn new(crabrace: CrabraceIntegration) -> Self`

# Called by

- [test_should_update_when_disabled](../../../../../functions/src/config/update/test_should_update_when_disabled.md)
- [test_should_update_when_never_updated](../../../../../functions/src/config/update/test_should_update_when_never_updated.md)