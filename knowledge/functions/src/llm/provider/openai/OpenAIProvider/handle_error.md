---
type: Rust Method
title: handle_error
resource: src/llm/provider/openai.rs#L691-L726
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/error_type_from_body
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/error_message_from_body
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/sanitize_server_message
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/api_key
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/is_strict
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/explain_status
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/complete
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/stream
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`async fn handle_error(&self, response: reqwest::Response) -> ProviderError`

# Calls

- [error_type_from_body](../../../../../../functions/src/llm/provider/openai_compatible/error_type_from_body.md)
- [error_message_from_body](../../../../../../functions/src/llm/provider/openai_compatible/error_message_from_body.md)
- [sanitize_server_message](../../../../../../functions/src/llm/provider/openai_compatible/sanitize_server_message.md)
- [api_key](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/api_key.md)
- [is_strict](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/is_strict.md)
- [explain_status](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/explain_status.md)

# Called by

- [complete](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/complete.md)
- [stream](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/stream.md)