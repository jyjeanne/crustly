---
type: Rust Function
title: a_cloud_fallback_of_a_local_provider_is_announced
resource: src/cli/mod.rs#L4177-L4188
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai/OpenAIProvider/local
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai/OpenAIProvider/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/cli/local_fallback_warning
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn a_cloud_fallback_of_a_local_provider_is_announced()`

# Calls

- [local](../../../functions/src/llm/provider/openai/OpenAIProvider/local.md)
- [new](../../../functions/src/llm/provider/openai/OpenAIProvider/new.md)
- [local_fallback_warning](../../../functions/src/cli/local_fallback_warning.md)