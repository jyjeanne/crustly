---
type: Rust Function
title: check_disk_space_allows_when_comfortably_available
resource: src/llm/provider/llama_cpp_models.rs#L1305-L1313
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/llama_cpp_models/check_disk_space
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/Diagnosis/is_ok
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn check_disk_space_allows_when_comfortably_available()`

# Calls

- [check_disk_space](../../../../../functions/src/llm/provider/llama_cpp_models/check_disk_space.md)
- [is_ok](../../../../../functions/src/llm/provider/openai_compatible/Diagnosis/is_ok.md)