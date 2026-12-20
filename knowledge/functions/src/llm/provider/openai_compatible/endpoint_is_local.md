---
type: Rust Function
title: endpoint_is_local
resource: src/llm/provider/openai_compatible.rs#L148-L160
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/host_of
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/ip_is_local
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/factory/create_openai_compatible
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/ollama/OllamaProvider/new
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/is_local
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/exposure_warnings
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/locality
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/qwen/QwenProvider/provider/is_local
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn endpoint_is_local(url: &Url) -> bool`

# Calls

- [host_of](../../../../../functions/src/llm/provider/openai_compatible/host_of.md)
- [ip_is_local](../../../../../functions/src/llm/provider/openai_compatible/ip_is_local.md)

# Called by

- [create_openai_compatible](../../../../../functions/src/llm/provider/factory/create_openai_compatible.md)
- [new](../../../../../functions/src/llm/provider/ollama/OllamaProvider/new.md)
- [is_local](../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/is_local.md)
- [exposure_warnings](../../../../../functions/src/llm/provider/openai_compatible/exposure_warnings.md)
- [locality](../../../../../functions/src/llm/provider/openai_compatible/locality.md)
- [is_local](../../../../../functions/src/llm/provider/qwen/QwenProvider/provider/is_local.md)