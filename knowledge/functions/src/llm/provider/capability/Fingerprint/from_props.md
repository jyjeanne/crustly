---
type: Rust Method
title: from_props
resource: src/llm/provider/capability.rs#L104-L137
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/tui/components/ferris/text
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/events/EventHandler/next
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/server_version_from_props
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/capability/Capabilities/detect_from_props
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/capability/template_caps_are_detected_and_missing_ones_stay_unknown
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/capability/tool_call_recovery_is_part_of_the_fingerprint
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn from_props(props: &Value) -> Self`

# Calls

- [text](../../../../../../functions/src/tui/components/ferris/text.md)
- [next](../../../../../../functions/src/tui/events/EventHandler/next.md)
- [take](../../../../../../functions/src/llm/agent/service/PartialReply/take.md)
- [server_version_from_props](../../../../../../functions/src/llm/provider/openai_compatible/server_version_from_props.md)

# Called by

- [detect_from_props](../../../../../../functions/src/llm/provider/capability/Capabilities/detect_from_props.md)
- [template_caps_are_detected_and_missing_ones_stay_unknown](../../../../../../functions/src/llm/provider/capability/template_caps_are_detected_and_missing_ones_stay_unknown.md)
- [tool_call_recovery_is_part_of_the_fingerprint](../../../../../../functions/src/llm/provider/capability/tool_call_recovery_is_part_of_the_fingerprint.md)