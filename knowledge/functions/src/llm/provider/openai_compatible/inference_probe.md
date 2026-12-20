---
type: Rust Function
title: inference_probe
resource: src/llm/provider/openai_compatible.rs#L959-L990
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/tests/openai_compatible_test/Reply/json
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/send
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/describe_transport_error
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
  - target: functions/src/llm/provider/openai_compatible/sanitize_server_message
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/error_message_from_body
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai_compatible/diagnose
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn inference_probe(client: &reqwest::Client, target: &DoctorTarget) -> InferenceState`

# Calls

- [json](../../../../../functions/tests/openai_compatible_test/Reply/json.md)
- [send](../../../../../functions/src/llm/provider/openai/OpenAIProvider/send.md)
- [describe_transport_error](../../../../../functions/src/llm/provider/openai_compatible/describe_transport_error.md)
- [status](../../../../../functions/src/memory/code_knowledge/CodeKnowledge/status.md)
- [is_success](../../../../../functions/src/llm/provider/ollama_models/PullProgress/is_success.md)
- [text](../../../../../functions/src/llm/provider/gemini/GeminiPart/text.md)
- [sanitize_server_message](../../../../../functions/src/llm/provider/openai_compatible/sanitize_server_message.md)
- [error_message_from_body](../../../../../functions/src/llm/provider/openai_compatible/error_message_from_body.md)

# Called by

- [diagnose](../../../../../functions/src/llm/provider/openai_compatible/diagnose.md)