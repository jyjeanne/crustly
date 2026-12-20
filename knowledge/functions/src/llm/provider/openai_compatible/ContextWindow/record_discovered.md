---
type: Rust Method
title: record_discovered
resource: src/llm/provider/openai_compatible.rs#L441-L452
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/spawn_context_discovery
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/context_window_resolution_and_clamping
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn record_discovered(&self, reported: u32, instance: &str)`

# Called by

- [spawn_context_discovery](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/spawn_context_discovery.md)
- [context_window_resolution_and_clamping](../../../../../../functions/src/llm/provider/openai_compatible/context_window_resolution_and_clamping.md)