---
type: Rust Method
title: detect_from_props
resource: src/llm/provider/capability.rs#L184-L204
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/capability/Fingerprint/from_props
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/capability/template_caps_are_detected_and_missing_ones_stay_unknown
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/capability/a_server_without_template_caps_knows_nothing
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/capability/a_new_fingerprint_forgets_what_the_old_one_taught
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/diagnose
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn detect_from_props(props: &Value, model: Option<&str>) -> Self`

# Calls

- [from_props](../../../../../../functions/src/llm/provider/capability/Fingerprint/from_props.md)

# Called by

- [template_caps_are_detected_and_missing_ones_stay_unknown](../../../../../../functions/src/llm/provider/capability/template_caps_are_detected_and_missing_ones_stay_unknown.md)
- [a_server_without_template_caps_knows_nothing](../../../../../../functions/src/llm/provider/capability/a_server_without_template_caps_knows_nothing.md)
- [a_new_fingerprint_forgets_what_the_old_one_taught](../../../../../../functions/src/llm/provider/capability/a_new_fingerprint_forgets_what_the_old_one_taught.md)
- [diagnose](../../../../../../functions/src/llm/provider/openai_compatible/diagnose.md)