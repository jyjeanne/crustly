---
type: Rust Method
title: spawn_context_discovery
resource: src/llm/provider/openai.rs#L226-L247
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai/OpenAIProvider/api_key
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/discover_context_window
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/ContextWindow/record_discovered
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/factory/create_openai_compatible
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ac16_context_window_discovery_and_clamping
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/discovery_failure_leaves_the_configured_window
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn spawn_context_discovery(&self)`

# Calls

- [api_key](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/api_key.md)
- [discover_context_window](../../../../../../functions/src/llm/provider/openai_compatible/discover_context_window.md)
- [record_discovered](../../../../../../functions/src/llm/provider/openai_compatible/ContextWindow/record_discovered.md)

# Called by

- [create_openai_compatible](../../../../../../functions/src/llm/provider/factory/create_openai_compatible.md)
- [ac16_context_window_discovery_and_clamping](../../../../../../functions/tests/openai_compatible_test/ac16_context_window_discovery_and_clamping.md)
- [discovery_failure_leaves_the_configured_window](../../../../../../functions/tests/openai_compatible_test/discovery_failure_leaves_the_configured_window.md)