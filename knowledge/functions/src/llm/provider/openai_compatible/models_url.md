---
type: Rust Function
title: models_url
resource: src/llm/provider/openai_compatible.rs#L133-L142
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai_compatible/discover_context_window
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/diagnose
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/related_urls
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn models_url(endpoint: &Url) -> Url`

# Called by

- [discover_context_window](../../../../../functions/src/llm/provider/openai_compatible/discover_context_window.md)
- [diagnose](../../../../../functions/src/llm/provider/openai_compatible/diagnose.md)
- [related_urls](../../../../../functions/src/llm/provider/openai_compatible/related_urls.md)