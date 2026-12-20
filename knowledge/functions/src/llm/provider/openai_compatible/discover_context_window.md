---
type: Rust Function
title: discover_context_window
resource: src/llm/provider/openai_compatible.rs#L554-L567
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/get_json
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/root_url
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/context_from_props
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/models_url
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/loaded_model_from_models
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/spawn_context_discovery
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub async fn discover_context_window( client: &reqwest::Client, endpoint: &Url, api_key: Option<&str>, ) -> Option<u32>`

# Calls

- [get_json](../../../../../functions/src/llm/provider/openai_compatible/get_json.md)
- [root_url](../../../../../functions/src/llm/provider/openai_compatible/root_url.md)
- [context_from_props](../../../../../functions/src/llm/provider/openai_compatible/context_from_props.md)
- [models_url](../../../../../functions/src/llm/provider/openai_compatible/models_url.md)
- [loaded_model_from_models](../../../../../functions/src/llm/provider/openai_compatible/loaded_model_from_models.md)

# Called by

- [spawn_context_discovery](../../../../../functions/src/llm/provider/openai/OpenAIProvider/spawn_context_discovery.md)