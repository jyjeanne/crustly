---
type: Rust Function
title: resolve_api_key_from_system
resource: src/llm/provider/openai_compatible.rs#L293-L298
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/resolve_api_key
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/cli/cmd_openai_compatible
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/create_openai_compatible
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn resolve_api_key_from_system( name: &str, cfg: &OpenAICompatibleConfig, ) -> Option<ResolvedKey>`

# Calls

- [resolve_api_key](../../../../../functions/src/llm/provider/openai_compatible/resolve_api_key.md)

# Called by

- [cmd_openai_compatible](../../../../../functions/src/cli/cmd_openai_compatible.md)
- [create_openai_compatible](../../../../../functions/src/llm/provider/factory/create_openai_compatible.md)