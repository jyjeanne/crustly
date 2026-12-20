---
type: Rust Function
title: collect_body
resource: src/llm/provider/deadline.rs#L60-L67
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/deadline/idle_bytes
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/deadline/an_active_stream_is_not_cut
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/deadline/a_silent_stream_times_out
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gemini/GeminiProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/qwen/QwenProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub async fn collect_body(response: reqwest::Response, idle: Duration) -> Result<Vec<u8>>`

# Calls

- [idle_bytes](../../../../../functions/src/llm/provider/deadline/idle_bytes.md)

# Called by

- [an_active_stream_is_not_cut](../../../../../functions/src/llm/provider/deadline/an_active_stream_is_not_cut.md)
- [a_silent_stream_times_out](../../../../../functions/src/llm/provider/deadline/a_silent_stream_times_out.md)
- [stream](../../../../../functions/src/llm/provider/gemini/GeminiProvider/provider/stream.md)
- [stream](../../../../../functions/src/llm/provider/qwen/QwenProvider/provider/stream.md)