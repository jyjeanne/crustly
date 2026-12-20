---
type: Rust Method
title: from
resource: src/llm/provider/openai_compatible.rs#L241-L248
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/cli/cmd_openai_compatible
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/factory/create_openai_compatible
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai_compatible/HttpTimeouts/default/default
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`fn from(t: &OpenAICompatibleTimeouts) -> Self`

# Called by

- [cmd_openai_compatible](../../../../../../../functions/src/cli/cmd_openai_compatible.md)
- [create_openai_compatible](../../../../../../../functions/src/llm/provider/factory/create_openai_compatible.md)
- [default](../../../../../../../functions/src/llm/provider/openai_compatible/HttpTimeouts/default/default.md)