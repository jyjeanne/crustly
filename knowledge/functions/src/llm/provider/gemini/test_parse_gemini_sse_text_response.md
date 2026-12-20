---
type: Rust Function
title: test_parse_gemini_sse_text_response
resource: src/llm/provider/gemini.rs#L1292-L1316
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/gemini/parse_gemini_sse
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/Server/last
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn test_parse_gemini_sse_text_response()`

# Calls

- [parse_gemini_sse](../../../../../functions/src/llm/provider/gemini/parse_gemini_sse.md)
- [last](../../../../../functions/tests/openai_compatible_test/Server/last.md)