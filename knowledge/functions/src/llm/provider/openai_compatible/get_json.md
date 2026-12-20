---
type: Rust Function
title: get_json
resource: src/llm/provider/openai_compatible.rs#L569-L590
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai/OpenAIProvider/send
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/code_knowledge/CodeKnowledge/status
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/ollama_models/PullProgress/is_success
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/Reply/json
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai_compatible/discover_context_window
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/diagnose
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn get_json( client: &reqwest::Client, url: Url, api_key: Option<&str>, timeout: Duration, ) -> Option<Value>`

# Calls

- [send](../../../../../functions/src/llm/provider/openai/OpenAIProvider/send.md)
- [status](../../../../../functions/src/memory/code_knowledge/CodeKnowledge/status.md)
- [is_success](../../../../../functions/src/llm/provider/ollama_models/PullProgress/is_success.md)
- [json](../../../../../functions/tests/openai_compatible_test/Reply/json.md)

# Called by

- [discover_context_window](../../../../../functions/src/llm/provider/openai_compatible/discover_context_window.md)
- [diagnose](../../../../../functions/src/llm/provider/openai_compatible/diagnose.md)