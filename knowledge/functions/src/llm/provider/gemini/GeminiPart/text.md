---
type: Rust Method
title: text
resource: src/llm/provider/gemini.rs#L757-L762
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/gemini/GeminiProvider/to_gemini_request
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai_compatible/diagnose
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/inference_probe
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/runtime_metrics/get_text
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/http/HttpClientTool/tool/execute
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/embed/OllamaEmbedder/embedder/embed
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/embed/OpenAiCompatibleEmbedder/embedder/embed
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs10_done_and_eof
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs14_host_check_and_overflow_bodies
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn text(text: String) -> Self`

# Called by

- [to_gemini_request](../../../../../../functions/src/llm/provider/gemini/GeminiProvider/to_gemini_request.md)
- [diagnose](../../../../../../functions/src/llm/provider/openai_compatible/diagnose.md)
- [inference_probe](../../../../../../functions/src/llm/provider/openai_compatible/inference_probe.md)
- [get_text](../../../../../../functions/src/llm/provider/runtime_metrics/get_text.md)
- [execute](../../../../../../functions/src/llm/tools/http/HttpClientTool/tool/execute.md)
- [embed](../../../../../../functions/src/memory/embed/OllamaEmbedder/embedder/embed.md)
- [embed](../../../../../../functions/src/memory/embed/OpenAiCompatibleEmbedder/embedder/embed.md)
- [rs10_done_and_eof](../../../../../../functions/tests/strata_real_test/rs10_done_and_eof.md)
- [rs14_host_check_and_overflow_bodies](../../../../../../functions/tests/strata_real_test/rs14_host_check_and_overflow_bodies.md)