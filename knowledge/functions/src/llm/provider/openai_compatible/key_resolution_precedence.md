---
type: Rust Function
title: key_resolution_precedence
resource: src/llm/provider/openai_compatible.rs#L1140-L1174
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/cfg
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/resolve_api_key
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/ResolvedKey/expose
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/credentials/FakeLookup/with_keyring
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/default_api_key_env
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn key_resolution_precedence()`

# Calls

- [cfg](../../../../../functions/src/llm/provider/openai_compatible/cfg.md)
- [resolve_api_key](../../../../../functions/src/llm/provider/openai_compatible/resolve_api_key.md)
- [expose](../../../../../functions/src/config/credentials/ResolvedKey/expose.md)
- [with_keyring](../../../../../functions/src/config/credentials/FakeLookup/with_keyring.md)
- [default_api_key_env](../../../../../functions/src/llm/provider/openai_compatible/default_api_key_env.md)