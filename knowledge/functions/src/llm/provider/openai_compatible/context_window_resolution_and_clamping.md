---
type: Rust Function
title: context_window_resolution_and_clamping
resource: src/llm/provider/openai_compatible.rs#L1225-L1247
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/ContextWindow/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai_compatible/ContextWindow/record_discovered
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/ContextWindow/effective
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn context_window_resolution_and_clamping()`

# Calls

- [new](../../../../../functions/src/llm/provider/openai_compatible/ContextWindow/new.md)
- [record_discovered](../../../../../functions/src/llm/provider/openai_compatible/ContextWindow/record_discovered.md)
- [effective](../../../../../functions/src/llm/provider/openai_compatible/ContextWindow/effective.md)