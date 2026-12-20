---
type: Rust Function
title: is_valid_instance_name
resource: src/config/openai_compatible.rs#L161-L166
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/memory/MemoryStore/all
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/config/openai_compatible/OpenAICompatibleConfig/validate
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn is_valid_instance_name(name: &str) -> bool`

# Calls

- [all](../../../../functions/src/memory/MemoryStore/all.md)

# Called by

- [validate](../../../../functions/src/config/openai_compatible/OpenAICompatibleConfig/validate.md)