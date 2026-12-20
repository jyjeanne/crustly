---
type: Rust Function
title: root_url
resource: src/llm/provider/openai_compatible.rs#L124-L129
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
  - target: functions/src/llm/provider/runtime_metrics/fetch
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn root_url(endpoint: &Url, path: &str) -> Url`

# Called by

- [discover_context_window](../../../../../functions/src/llm/provider/openai_compatible/discover_context_window.md)
- [diagnose](../../../../../functions/src/llm/provider/openai_compatible/diagnose.md)
- [related_urls](../../../../../functions/src/llm/provider/openai_compatible/related_urls.md)
- [fetch](../../../../../functions/src/llm/provider/runtime_metrics/fetch.md)