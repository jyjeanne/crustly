---
type: Rust Function
title: a_server_without_template_caps_knows_nothing
resource: src/llm/provider/capability.rs#L342-L350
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
  - target: functions/src/llm/provider/capability/Capabilities/any_known
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/capability/Fingerprint/is_known
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/capability/Capabilities/summary
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`fn a_server_without_template_caps_knows_nothing()`

# Calls

- [detect_from_props](../../../../../functions/src/llm/provider/capability/Capabilities/detect_from_props.md)
- [any_known](../../../../../functions/src/llm/provider/capability/Capabilities/any_known.md)
- [is_known](../../../../../functions/src/llm/provider/capability/Fingerprint/is_known.md)
- [summary](../../../../../functions/src/llm/provider/capability/Capabilities/summary.md)