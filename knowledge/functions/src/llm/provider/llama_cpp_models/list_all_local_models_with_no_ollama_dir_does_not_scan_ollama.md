---
type: Rust Function
title: list_all_local_models_with_no_ollama_dir_does_not_scan_ollama
resource: src/llm/provider/llama_cpp_models.rs#L1593-L1599
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/llama_cpp_models/list_all_local_models
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn list_all_local_models_with_no_ollama_dir_does_not_scan_ollama()`

# Calls

- [list_all_local_models](../../../../../functions/src/llm/provider/llama_cpp_models/list_all_local_models.md)