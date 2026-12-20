---
type: Rust Function
title: bounded
resource: src/llm/provider/deadline.rs#L22-L24
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/send
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn bounded(request: reqwest::RequestBuilder, total: Duration) -> reqwest::RequestBuilder`

# Called by

- [send](../../../../../functions/src/llm/provider/openai/OpenAIProvider/send.md)