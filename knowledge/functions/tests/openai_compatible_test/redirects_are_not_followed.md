---
type: Rust Function
title: redirects_are_not_followed
resource: tests/openai_compatible_test.rs#L1129-L1146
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
  - target: functions/tests/openai_compatible_test/Reply/header
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/instance
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/complete
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/Server/hits
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn redirects_are_not_followed()`

# Calls

- [serve](../../../functions/tests/openai_compatible_test/serve.md)
- [json](../../../functions/tests/openai_compatible_test/Reply/json.md)
- [completion](../../../functions/tests/openai_compatible_test/completion.md)
- [header](../../../functions/tests/openai_compatible_test/Reply/header.md)
- [instance](../../../functions/tests/openai_compatible_test/instance.md)
- [complete](../../../functions/src/llm/provider/openai/OpenAIProvider/provider/complete.md)
- [hits](../../../functions/tests/openai_compatible_test/Server/hits.md)