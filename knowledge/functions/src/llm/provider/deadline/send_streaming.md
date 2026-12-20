---
type: Rust Function
title: send_streaming
resource: src/llm/provider/deadline.rs#L29-L37
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/anthropic/AnthropicProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/deadline/an_active_stream_is_not_cut
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/deadline/a_silent_stream_times_out
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/deadline/missing_headers_time_out
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gemini/GeminiProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/send
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/qwen/QwenProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub async fn send_streaming( request: reqwest::RequestBuilder, headers: Duration, ) -> Result<reqwest::Response>`

# Called by

- [stream](../../../../../functions/src/llm/provider/anthropic/AnthropicProvider/provider/stream.md)
- [an_active_stream_is_not_cut](../../../../../functions/src/llm/provider/deadline/an_active_stream_is_not_cut.md)
- [a_silent_stream_times_out](../../../../../functions/src/llm/provider/deadline/a_silent_stream_times_out.md)
- [missing_headers_time_out](../../../../../functions/src/llm/provider/deadline/missing_headers_time_out.md)
- [stream](../../../../../functions/src/llm/provider/gemini/GeminiProvider/provider/stream.md)
- [send](../../../../../functions/src/llm/provider/openai/OpenAIProvider/send.md)
- [stream](../../../../../functions/src/llm/provider/qwen/QwenProvider/provider/stream.md)