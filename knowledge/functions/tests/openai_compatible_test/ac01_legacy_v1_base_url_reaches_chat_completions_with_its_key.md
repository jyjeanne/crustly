---
type: Rust Function
title: ac01_legacy_v1_base_url_reaches_chat_completions_with_its_key
resource: tests/openai_compatible_test.rs#L444-L464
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
  - target: functions/src/llm/provider/factory/create_provider
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/Server/last
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn ac01_legacy_v1_base_url_reaches_chat_completions_with_its_key()`

# Calls

- [serve](../../../functions/tests/openai_compatible_test/serve.md)
- [json](../../../functions/tests/openai_compatible_test/Reply/json.md)
- [completion](../../../functions/tests/openai_compatible_test/completion.md)
- [create_provider](../../../functions/src/llm/provider/factory/create_provider.md)
- [last](../../../functions/tests/openai_compatible_test/Server/last.md)