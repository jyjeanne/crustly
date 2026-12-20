---
type: Rust Method
title: any_known
resource: src/llm/provider/capability.rs#L229-L241
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/capability/Cap/value
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/capability/template_caps_are_detected_and_missing_ones_stay_unknown
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/capability/a_server_without_template_caps_knows_nothing
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn any_known(&self) -> bool`

# Calls

- [value](../../../../../../functions/src/llm/provider/capability/Cap/value.md)

# Called by

- [template_caps_are_detected_and_missing_ones_stay_unknown](../../../../../../functions/src/llm/provider/capability/template_caps_are_detected_and_missing_ones_stay_unknown.md)
- [a_server_without_template_caps_knows_nothing](../../../../../../functions/src/llm/provider/capability/a_server_without_template_caps_knows_nothing.md)