---
type: Rust Function
title: keys
resource: tests/openai_compatible_test.rs#L398-L409
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/tests/openai_compatible_test/keys
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/tests/openai_compatible_test/keys
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac14_request_carries_no_strata_fields
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn keys(v: &serde_json::Value, out: &mut Vec<String>)`

# Calls

- [keys](../../../functions/tests/openai_compatible_test/keys.md)

# Called by

- [keys](../../../functions/tests/openai_compatible_test/keys.md)
- [ac14_request_carries_no_strata_fields](../../../functions/tests/openai_compatible_test/ac14_request_carries_no_strata_fields.md)