---
type: Rust Method
title: context_window
resource: src/llm/provider/openai.rs#L1081-L1097
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/ContextWindow/effective
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai/test_context_window
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/ac16_context_window_discovery_and_clamping
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/discovery_failure_leaves_the_configured_window
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`fn context_window(&self, model: &str) -> Option<u32>`

# Calls

- [effective](../../../../../../../functions/src/llm/provider/openai_compatible/ContextWindow/effective.md)

# Called by

- [test_context_window](../../../../../../../functions/src/llm/provider/openai/test_context_window.md)
- [ac16_context_window_discovery_and_clamping](../../../../../../../functions/tests/openai_compatible_test/ac16_context_window_discovery_and_clamping.md)
- [discovery_failure_leaves_the_configured_window](../../../../../../../functions/tests/openai_compatible_test/discovery_failure_leaves_the_configured_window.md)