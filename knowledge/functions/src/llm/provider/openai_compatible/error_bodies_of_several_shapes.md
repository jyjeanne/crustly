---
type: Rust Function
title: error_bodies_of_several_shapes
resource: src/llm/provider/openai_compatible.rs#L1200-L1220
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/error_message_from_body
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/error_type_from_body
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/is_host_check_rejection
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn error_bodies_of_several_shapes()`

# Calls

- [error_message_from_body](../../../../../functions/src/llm/provider/openai_compatible/error_message_from_body.md)
- [error_type_from_body](../../../../../functions/src/llm/provider/openai_compatible/error_type_from_body.md)
- [is_host_check_rejection](../../../../../functions/src/llm/provider/openai_compatible/is_host_check_rejection.md)