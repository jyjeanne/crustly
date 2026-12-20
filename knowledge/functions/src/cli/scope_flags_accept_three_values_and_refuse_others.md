---
type: Rust Function
title: scope_flags_accept_three_values_and_refuse_others
resource: src/cli/mod.rs#L4196-L4201
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/cli/parse_scope
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/Diagnosis/is_ok
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn scope_flags_accept_three_values_and_refuse_others()`

# Calls

- [parse_scope](../../../functions/src/cli/parse_scope.md)
- [is_ok](../../../functions/src/llm/provider/openai_compatible/Diagnosis/is_ok.md)