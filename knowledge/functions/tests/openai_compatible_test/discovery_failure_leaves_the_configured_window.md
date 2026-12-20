---
type: Rust Function
title: discovery_failure_leaves_the_configured_window
resource: tests/openai_compatible_test.rs#L586-L600
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/tests/openai_compatible_test/serve
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/Reply/json
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/completion
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/instance_with
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/spawn_context_discovery
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/complete
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/context_window
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`async fn discovery_failure_leaves_the_configured_window()`

# Calls

- [serve](../../../functions/tests/openai_compatible_test/serve.md)
- [json](../../../functions/tests/openai_compatible_test/Reply/json.md)
- [completion](../../../functions/tests/openai_compatible_test/completion.md)
- [instance_with](../../../functions/tests/openai_compatible_test/instance_with.md)
- [spawn_context_discovery](../../../functions/src/llm/provider/openai/OpenAIProvider/spawn_context_discovery.md)
- [complete](../../../functions/src/llm/provider/openai/OpenAIProvider/provider/complete.md)
- [context_window](../../../functions/src/llm/provider/openai/OpenAIProvider/provider/context_window.md)