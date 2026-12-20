---
type: Rust Method
title: stream_url
resource: src/llm/provider/gemini.rs#L106-L111
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/gemini/GeminiProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn stream_url(&self, model: &str) -> String`

# Called by

- [stream](../../../../../../functions/src/llm/provider/gemini/GeminiProvider/provider/stream.md)