---
type: Rust Function
title: truncated_multibyte_character_at_eof_is_an_error_when_strict
resource: src/llm/provider/sse.rs#L256-L262
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/sse/SseDecoder/strict
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/sse/all
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn truncated_multibyte_character_at_eof_is_an_error_when_strict()`

# Calls

- [strict](../../../../../functions/src/llm/provider/sse/SseDecoder/strict.md)
- [all](../../../../../functions/src/llm/provider/sse/all.md)