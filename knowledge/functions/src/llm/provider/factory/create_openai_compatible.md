---
type: Rust Function
title: create_openai_compatible
resource: src/llm/provider/factory.rs#L641-L675
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/normalize_chat_endpoint
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/resolve_api_key_from_system
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/exposure_warnings
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/endpoint_is_local
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/compatible
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/openai_compatible/OpenAICompatibleConfig/model_label
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/HttpTimeouts/from-openaicompatibletimeouts/from
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai/OpenAIProvider/spawn_context_discovery
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/factory/create_provider
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/create_named_provider
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn create_openai_compatible( name: &str, instance: &OpenAICompatibleConfig, ) -> Result<Arc<dyn Provider>>`

# Calls

- [normalize_chat_endpoint](../../../../../functions/src/llm/provider/openai_compatible/normalize_chat_endpoint.md)
- [resolve_api_key_from_system](../../../../../functions/src/llm/provider/openai_compatible/resolve_api_key_from_system.md)
- [exposure_warnings](../../../../../functions/src/llm/provider/openai_compatible/exposure_warnings.md)
- [endpoint_is_local](../../../../../functions/src/llm/provider/openai_compatible/endpoint_is_local.md)
- [compatible](../../../../../functions/src/llm/provider/openai/OpenAIProvider/compatible.md)
- [model_label](../../../../../functions/src/config/openai_compatible/OpenAICompatibleConfig/model_label.md)
- [from](../../../../../functions/src/llm/provider/openai_compatible/HttpTimeouts/from-openaicompatibletimeouts/from.md)
- [spawn_context_discovery](../../../../../functions/src/llm/provider/openai/OpenAIProvider/spawn_context_discovery.md)

# Called by

- [create_provider](../../../../../functions/src/llm/provider/factory/create_provider.md)
- [create_named_provider](../../../../../functions/src/llm/provider/factory/create_named_provider.md)