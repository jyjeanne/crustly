---
type: Rust Method
title: stream
resource: src/llm/provider/anthropic.rs#L245-L285
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/anthropic/AnthropicProvider/to_anthropic_request
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/retry/retry_with_backoff
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/deadline/send_streaming
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/anthropic/AnthropicProvider/headers
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/Reply/json
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/ollama_models/PullProgress/is_success
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/anthropic/AnthropicProvider/handle_error
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/anthropic/parse_anthropic_sse_stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/deadline/idle_bytes
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn stream(&self, request: LLMRequest) -> Result<ProviderStream>`

# Calls

- [to_anthropic_request](../../../../../../../functions/src/llm/provider/anthropic/AnthropicProvider/to_anthropic_request.md)
- [retry_with_backoff](../../../../../../../functions/src/llm/provider/retry/retry_with_backoff.md)
- [send_streaming](../../../../../../../functions/src/llm/provider/deadline/send_streaming.md)
- [headers](../../../../../../../functions/src/llm/provider/anthropic/AnthropicProvider/headers.md)
- [json](../../../../../../../functions/tests/openai_compatible_test/Reply/json.md)
- [is_success](../../../../../../../functions/src/llm/provider/ollama_models/PullProgress/is_success.md)
- [handle_error](../../../../../../../functions/src/llm/provider/anthropic/AnthropicProvider/handle_error.md)
- [parse_anthropic_sse_stream](../../../../../../../functions/src/llm/provider/anthropic/parse_anthropic_sse_stream.md)
- [idle_bytes](../../../../../../../functions/src/llm/provider/deadline/idle_bytes.md)