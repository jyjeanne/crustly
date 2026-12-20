---
type: Rust Method
title: summary
resource: src/llm/provider/capability.rs#L244-L253
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/capability/Cap/label
    resolved_by: tree-sitter-receiver
    confidence: semantic
  called_by:
  - target: functions/src/llm/provider/capability/a_server_without_template_caps_knows_nothing
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/openai_compatible/Diagnosis/std-fmt-display/fmt
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`pub fn summary(&self) -> String`

# Calls

- [label](../../../../../../functions/src/llm/provider/capability/Cap/label.md)

# Called by

- [a_server_without_template_caps_knows_nothing](../../../../../../functions/src/llm/provider/capability/a_server_without_template_caps_knows_nothing.md)
- [fmt](../../../../../../functions/src/llm/provider/openai_compatible/Diagnosis/std-fmt-display/fmt.md)