---
type: Rust Function
title: held_response_server
resource: src/llm/provider/test_support.rs#L13-L45
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/credentials/Captured/std-io-write/flush
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/ollama/text_arrives_before_the_response_is_complete
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/ollama/a_reply_cut_off_before_the_done_chunk_is_an_error
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/ollama/ollama_stream_error_is_reported
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/text_arrives_before_the_response_is_complete
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub(crate) async fn held_response_server( content_type: &'static str, first: String, rest: String, release: oneshot::Receiver<()>, ) -> String`

# Calls

- [flush](../../../../../functions/src/config/credentials/Captured/std-io-write/flush.md)

# Called by

- [text_arrives_before_the_response_is_complete](../../../../../functions/src/llm/provider/ollama/text_arrives_before_the_response_is_complete.md)
- [a_reply_cut_off_before_the_done_chunk_is_an_error](../../../../../functions/src/llm/provider/ollama/a_reply_cut_off_before_the_done_chunk_is_an_error.md)
- [ollama_stream_error_is_reported](../../../../../functions/src/llm/provider/ollama/ollama_stream_error_is_reported.md)
- [text_arrives_before_the_response_is_complete](../../../../../functions/src/llm/provider/openai/text_arrives_before_the_response_is_complete.md)