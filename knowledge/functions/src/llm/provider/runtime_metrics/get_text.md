---
type: Rust Function
title: get_text
resource: src/llm/provider/runtime_metrics.rs#L228-L243
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/tests/openai_compatible_test/Reply/header
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/send
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/code_knowledge/CodeKnowledge/status
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/ollama_models/PullProgress/is_success
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gemini/GeminiPart/text
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/describe_transport_error
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/runtime_metrics/fetch
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn get_text( client: &reqwest::Client, url: Url, accept: &str, api_key: Option<&str>, ) -> Result<String, String>`

# Calls

- [header](../../../../../functions/tests/openai_compatible_test/Reply/header.md)
- [send](../../../../../functions/src/llm/provider/openai/OpenAIProvider/send.md)
- [status](../../../../../functions/src/memory/code_knowledge/CodeKnowledge/status.md)
- [is_success](../../../../../functions/src/llm/provider/ollama_models/PullProgress/is_success.md)
- [text](../../../../../functions/src/llm/provider/gemini/GeminiPart/text.md)
- [describe_transport_error](../../../../../functions/src/llm/provider/openai_compatible/describe_transport_error.md)

# Called by

- [fetch](../../../../../functions/src/llm/provider/runtime_metrics/fetch.md)