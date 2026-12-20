---
type: Rust Function
title: run_stream
resource: src/llm/provider/openai.rs#L2239-L2246
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai/OpenAIStreamState/on_bytes
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/sse
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn run_stream(state: &mut OpenAIStreamState, parts: &[&str]) -> Vec<StreamEvent>`

# Calls

- [on_bytes](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_bytes.md)
- [sse](../../../../../functions/src/llm/provider/openai/sse.md)