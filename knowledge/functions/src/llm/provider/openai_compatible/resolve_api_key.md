---
type: Rust Function
title: resolve_api_key
resource: src/llm/provider/openai_compatible.rs#L284-L290
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/key_spec
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/cli/keyring_report
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/resolve_api_key_from_system
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/key_resolution_precedence
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn resolve_api_key( name: &str, cfg: &OpenAICompatibleConfig, lookup: &dyn KeyLookup, ) -> Option<ResolvedKey>`

# Calls

- [key_spec](../../../../../functions/src/llm/provider/openai_compatible/key_spec.md)

# Called by

- [keyring_report](../../../../../functions/src/cli/keyring_report.md)
- [resolve_api_key_from_system](../../../../../functions/src/llm/provider/openai_compatible/resolve_api_key_from_system.md)
- [key_resolution_precedence](../../../../../functions/src/llm/provider/openai_compatible/key_resolution_precedence.md)