---
type: Rust Function
title: legacy_provider_still_retries_server_errors
resource: tests/openai_compatible_test.rs#L1120-L1125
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
  - target: functions/src/llm/provider/openai/OpenAIProvider/local
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/complete
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/Server/hits
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn legacy_provider_still_retries_server_errors()`

# Calls

- [serve](../../../functions/tests/openai_compatible_test/serve.md)
- [json](../../../functions/tests/openai_compatible_test/Reply/json.md)
- [local](../../../functions/src/llm/provider/openai/OpenAIProvider/local.md)
- [complete](../../../functions/src/llm/provider/openai/OpenAIProvider/provider/complete.md)
- [hits](../../../functions/tests/openai_compatible_test/Server/hits.md)