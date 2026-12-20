---
type: Rust Function
title: template_caps_are_detected_and_missing_ones_stay_unknown
resource: src/llm/provider/capability.rs#L309-L339
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/capability/Capabilities/detect_from_props
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/capability/Fingerprint/from_props
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/capability/Capabilities/any_known
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn template_caps_are_detected_and_missing_ones_stay_unknown()`

# Calls

- [detect_from_props](../../../../../functions/src/llm/provider/capability/Capabilities/detect_from_props.md)
- [from_props](../../../../../functions/src/llm/provider/capability/Fingerprint/from_props.md)
- [any_known](../../../../../functions/src/llm/provider/capability/Capabilities/any_known.md)
- [contains](../../../../../functions/src/memory/vector_index/VectorIndex/contains.md)