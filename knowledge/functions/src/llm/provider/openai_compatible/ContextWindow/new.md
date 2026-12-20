---
type: Rust Method
title: new
resource: src/llm/provider/openai_compatible.rs#L432-L437
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/compatible
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai_compatible/context_window_resolution_and_clamping
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`pub fn new(configured: Option<u32>) -> Self`

# Called by

- [compatible](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/compatible.md)
- [context_window_resolution_and_clamping](../../../../../../functions/src/llm/provider/openai_compatible/context_window_resolution_and_clamping.md)