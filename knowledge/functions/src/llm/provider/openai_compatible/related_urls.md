---
type: Rust Function
title: related_urls
resource: src/llm/provider/openai_compatible.rs#L1080-L1086
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/normalize_chat_endpoint
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/models_url
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/root_url
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn related_urls()`

# Calls

- [normalize_chat_endpoint](../../../../../functions/src/llm/provider/openai_compatible/normalize_chat_endpoint.md)
- [models_url](../../../../../functions/src/llm/provider/openai_compatible/models_url.md)
- [root_url](../../../../../functions/src/llm/provider/openai_compatible/root_url.md)