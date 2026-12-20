---
type: Rust Method
title: new
resource: src/config/crabrace.rs#L65-L69
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/config/crabrace/test_create_integration
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/config/crabrace/test_health_check
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`pub fn new(config: CrabraceConfig) -> Result<Self>`

# Called by

- [test_create_integration](../../../../../functions/src/config/crabrace/test_create_integration.md)
- [test_health_check](../../../../../functions/src/config/crabrace/test_health_check.md)