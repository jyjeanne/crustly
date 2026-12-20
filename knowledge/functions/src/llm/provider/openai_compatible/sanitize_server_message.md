---
type: Rust Function
title: sanitize_server_message
resource: src/llm/provider/openai_compatible.rs#L363-L379
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/handle_error
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/on_data
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/server_version_from_props
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/diagnose
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/inference_probe
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/server_messages_are_sanitized
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn sanitize_server_message(text: &str, secret: Option<&str>) -> String`

# Calls

- [take](../../../../../functions/src/llm/agent/service/PartialReply/take.md)

# Called by

- [handle_error](../../../../../functions/src/llm/provider/openai/OpenAIProvider/handle_error.md)
- [on_data](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_data.md)
- [server_version_from_props](../../../../../functions/src/llm/provider/openai_compatible/server_version_from_props.md)
- [diagnose](../../../../../functions/src/llm/provider/openai_compatible/diagnose.md)
- [inference_probe](../../../../../functions/src/llm/provider/openai_compatible/inference_probe.md)
- [server_messages_are_sanitized](../../../../../functions/src/llm/provider/openai_compatible/server_messages_are_sanitized.md)