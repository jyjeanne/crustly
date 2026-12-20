---
type: Rust Method
title: default
resource: src/llm/provider/openai_compatible.rs#L235-L237
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/HttpTimeouts/from-openaicompatibletimeouts/from
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/config/openai_compatible/OpenAICompatibleTimeouts/default/default
    resolved_by: tree-sitter-receiver
    confidence: semantic
  called_by:
  - target: functions/src/llm/provider/openai_compatible/timeouts_from_config
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`fn default() -> Self`

# Calls

- [from](../../../../../../../functions/src/llm/provider/openai_compatible/HttpTimeouts/from-openaicompatibletimeouts/from.md)
- [default](../../../../../../../functions/src/config/openai_compatible/OpenAICompatibleTimeouts/default/default.md)

# Called by

- [timeouts_from_config](../../../../../../../functions/src/llm/provider/openai_compatible/timeouts_from_config.md)