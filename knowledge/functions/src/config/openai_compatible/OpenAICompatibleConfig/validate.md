---
type: Rust Method
title: validate
resource: src/config/openai_compatible.rs#L117-L150
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/config/openai_compatible/is_valid_instance_name
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/normalize_chat_endpoint
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn validate(&self, name: &str) -> Result<(), String>`

# Calls

- [is_valid_instance_name](../../../../../functions/src/config/openai_compatible/is_valid_instance_name.md)
- [contains](../../../../../functions/src/memory/vector_index/VectorIndex/contains.md)
- [normalize_chat_endpoint](../../../../../functions/src/llm/provider/openai_compatible/normalize_chat_endpoint.md)