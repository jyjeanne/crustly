---
type: Rust Method
title: new
resource: src/llm/provider/ollama.rs#L169-L200
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/endpoint_is_local
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/factory/ollama_provider_from_config
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/ollama/OllamaProvider/default_local
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/ollama/test_invalid_host_falls_back_to_default
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/ollama/text_arrives_before_the_response_is_complete
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/ollama/a_reply_cut_off_before_the_done_chunk_is_an_error
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/ollama/ollama_stream_error_is_reported
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/tui/ollama_download/build_ollama_provider
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`pub fn new(host: impl Into<String>) -> Self`

# Calls

- [contains](../../../../../../functions/src/memory/vector_index/VectorIndex/contains.md)
- [endpoint_is_local](../../../../../../functions/src/llm/provider/openai_compatible/endpoint_is_local.md)

# Called by

- [ollama_provider_from_config](../../../../../../functions/src/llm/provider/factory/ollama_provider_from_config.md)
- [default_local](../../../../../../functions/src/llm/provider/ollama/OllamaProvider/default_local.md)
- [test_invalid_host_falls_back_to_default](../../../../../../functions/src/llm/provider/ollama/test_invalid_host_falls_back_to_default.md)
- [text_arrives_before_the_response_is_complete](../../../../../../functions/src/llm/provider/ollama/text_arrives_before_the_response_is_complete.md)
- [a_reply_cut_off_before_the_done_chunk_is_an_error](../../../../../../functions/src/llm/provider/ollama/a_reply_cut_off_before_the_done_chunk_is_an_error.md)
- [ollama_stream_error_is_reported](../../../../../../functions/src/llm/provider/ollama/ollama_stream_error_is_reported.md)
- [build_ollama_provider](../../../../../../functions/src/tui/ollama_download/build_ollama_provider.md)