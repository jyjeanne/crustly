---
type: Rust Function
title: is_host_check_rejection
resource: src/llm/provider/openai_compatible.rs#L411-L418
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/explain_status
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/diagnose
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/error_bodies_of_several_shapes
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn is_host_check_rejection(message: &str) -> bool`

# Calls

- [contains](../../../../../functions/src/memory/vector_index/VectorIndex/contains.md)

# Called by

- [explain_status](../../../../../functions/src/llm/provider/openai/OpenAIProvider/explain_status.md)
- [diagnose](../../../../../functions/src/llm/provider/openai_compatible/diagnose.md)
- [error_bodies_of_several_shapes](../../../../../functions/src/llm/provider/openai_compatible/error_bodies_of_several_shapes.md)