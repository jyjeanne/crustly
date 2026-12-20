---
type: Rust Function
title: capabilities_need_json_and_the_file_relation
resource: src/memory/code_knowledge.rs#L765-L791
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/memory/code_knowledge/check_capabilities
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/Diagnosis/is_ok
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn capabilities_need_json_and_the_file_relation()`

# Calls

- [check_capabilities](../../../../functions/src/memory/code_knowledge/check_capabilities.md)
- [is_ok](../../../../functions/src/llm/provider/openai_compatible/Diagnosis/is_ok.md)