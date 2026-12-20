---
type: Rust Method
title: stream
resource: src/llm/provider/gemini.rs#L601-L639
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/gemini/GeminiProvider/to_gemini_request
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gemini/GeminiProvider/stream_url
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/retry/retry_with_backoff
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/deadline/send_streaming
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gemini/GeminiProvider/headers
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/tests/openai_compatible_test/Reply/json
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/ollama_models/PullProgress/is_success
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gemini/GeminiProvider/handle_error
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/deadline/collect_body
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gemini/parse_gemini_sse
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn stream(&self, request: LLMRequest) -> Result<ProviderStream>`

# Calls

- [to_gemini_request](../../../../../../../functions/src/llm/provider/gemini/GeminiProvider/to_gemini_request.md)
- [stream_url](../../../../../../../functions/src/llm/provider/gemini/GeminiProvider/stream_url.md)
- [retry_with_backoff](../../../../../../../functions/src/llm/provider/retry/retry_with_backoff.md)
- [send_streaming](../../../../../../../functions/src/llm/provider/deadline/send_streaming.md)
- [headers](../../../../../../../functions/src/llm/provider/gemini/GeminiProvider/headers.md)
- [json](../../../../../../../functions/tests/openai_compatible_test/Reply/json.md)
- [is_success](../../../../../../../functions/src/llm/provider/ollama_models/PullProgress/is_success.md)
- [handle_error](../../../../../../../functions/src/llm/provider/gemini/GeminiProvider/handle_error.md)
- [collect_body](../../../../../../../functions/src/llm/provider/deadline/collect_body.md)
- [parse_gemini_sse](../../../../../../../functions/src/llm/provider/gemini/parse_gemini_sse.md)