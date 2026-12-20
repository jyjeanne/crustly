---
type: Rust Function
title: key_spec
resource: src/llm/provider/openai_compatible.rs#L269-L279
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/default_api_key_env
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/cli/keyring_report
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/resolve_api_key
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn key_spec(name: &str, cfg: &OpenAICompatibleConfig) -> KeySpec`

# Calls

- [default_api_key_env](../../../../../functions/src/llm/provider/openai_compatible/default_api_key_env.md)

# Called by

- [keyring_report](../../../../../functions/src/cli/keyring_report.md)
- [resolve_api_key](../../../../../functions/src/llm/provider/openai_compatible/resolve_api_key.md)