---
type: Rust Function
title: server_version_from_props
resource: src/llm/provider/openai_compatible.rs#L489-L500
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/sanitize_server_message
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/capability/Fingerprint/from_props
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/diagnose
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/server_version_is_read_from_props
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn server_version_from_props(props: &Value) -> Option<String>`

# Calls

- [sanitize_server_message](../../../../../functions/src/llm/provider/openai_compatible/sanitize_server_message.md)
- [take](../../../../../functions/src/llm/agent/service/PartialReply/take.md)

# Called by

- [from_props](../../../../../functions/src/llm/provider/capability/Fingerprint/from_props.md)
- [diagnose](../../../../../functions/src/llm/provider/openai_compatible/diagnose.md)
- [server_version_is_read_from_props](../../../../../functions/src/llm/provider/openai_compatible/server_version_is_read_from_props.md)