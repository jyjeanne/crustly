---
type: Rust Method
title: lossy
resource: src/llm/provider/sse.rs#L41-L43
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIStreamState/new
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/with_strict
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/sse/invalid_utf8_is_an_error_when_strict_and_replaced_when_lossy
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn lossy() -> Self`

# Called by

- [new](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/new.md)
- [with_strict](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/with_strict.md)
- [invalid_utf8_is_an_error_when_strict_and_replaced_when_lossy](../../../../../../functions/src/llm/provider/sse/invalid_utf8_is_an_error_when_strict_and_replaced_when_lossy.md)