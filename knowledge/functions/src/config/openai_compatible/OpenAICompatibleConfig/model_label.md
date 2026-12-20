---
type: Rust Method
title: model_label
resource: src/config/openai_compatible.rs#L153-L158
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/cli/cmd_openai_compatible
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/config/openai_compatible/model_label_defaults_to_the_instance_name
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/factory/create_openai_compatible
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn model_label(&self, name: &str) -> String`

# Called by

- [cmd_openai_compatible](../../../../../functions/src/cli/cmd_openai_compatible.md)
- [model_label_defaults_to_the_instance_name](../../../../../functions/src/config/openai_compatible/model_label_defaults_to_the_instance_name.md)
- [create_openai_compatible](../../../../../functions/src/llm/provider/factory/create_openai_compatible.md)