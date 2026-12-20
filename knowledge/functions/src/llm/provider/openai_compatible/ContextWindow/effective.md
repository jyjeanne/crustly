---
type: Rust Method
title: effective
resource: src/llm/provider/openai_compatible.rs#L463-L470
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/ContextWindow/discovered
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/context_window
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/context_window_resolution_and_clamping
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn effective(&self) -> u32`

# Calls

- [discovered](../../../../../../functions/src/llm/provider/openai_compatible/ContextWindow/discovered.md)

# Called by

- [context_window](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/context_window.md)
- [context_window_resolution_and_clamping](../../../../../../functions/src/llm/provider/openai_compatible/context_window_resolution_and_clamping.md)