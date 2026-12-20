---
type: Rust Function
title: cmd_openai_compatible
resource: src/cli/mod.rs#L1027-L1122
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/normalize_chat_endpoint
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/cli/pick_instance
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/error/ErrorInfo/with_context
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/resolve_api_key_from_system
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/openai_compatible/OpenAICompatibleConfig/model_label
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/HttpTimeouts/from-openaicompatibletimeouts/from
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai_compatible/diagnose
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/Diagnosis/is_ok
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/fetch
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/Diagnosis/to_json
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/cli/run
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn cmd_openai_compatible( config: &crate::config::Config, operation: OpenAICompatibleCommands, ) -> Result<()>`

# Calls

- [normalize_chat_endpoint](../../../functions/src/llm/provider/openai_compatible/normalize_chat_endpoint.md)
- [pick_instance](../../../functions/src/cli/pick_instance.md)
- [with_context](../../../functions/src/tui/error/ErrorInfo/with_context.md)
- [resolve_api_key_from_system](../../../functions/src/llm/provider/openai_compatible/resolve_api_key_from_system.md)
- [model_label](../../../functions/src/config/openai_compatible/OpenAICompatibleConfig/model_label.md)
- [from](../../../functions/src/llm/provider/openai_compatible/HttpTimeouts/from-openaicompatibletimeouts/from.md)
- [diagnose](../../../functions/src/llm/provider/openai_compatible/diagnose.md)
- [is_ok](../../../functions/src/llm/provider/openai_compatible/Diagnosis/is_ok.md)
- [fetch](../../../functions/src/llm/provider/runtime_metrics/fetch.md)
- [to_json](../../../functions/src/llm/provider/openai_compatible/Diagnosis/to_json.md)

# Called by

- [run](../../../functions/src/cli/run.md)