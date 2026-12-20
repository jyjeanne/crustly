---
type: Rust Method
title: read_value
resource: src/llm/provider/gguf_metadata.rs#L234-L236
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/gguf_metadata/BoundedReader/read_value_at
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/gguf_metadata/parse
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn read_value(&mut self, ty: ValueType) -> Option<DecodedValue>`

# Calls

- [read_value_at](../../../../../../functions/src/llm/provider/gguf_metadata/BoundedReader/read_value_at.md)

# Called by

- [parse](../../../../../../functions/src/llm/provider/gguf_metadata/parse.md)