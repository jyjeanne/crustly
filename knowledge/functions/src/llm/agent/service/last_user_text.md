---
type: Rust Function
title: last_user_text
resource: src/llm/agent/service.rs#L3210-L3223
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/memory/MemoryStore/find
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn last_user_text(request: &LLMRequest) -> String`

# Calls

- [find](../../../../../functions/src/memory/MemoryStore/find.md)