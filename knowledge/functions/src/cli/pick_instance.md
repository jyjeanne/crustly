---
type: Rust Function
title: pick_instance
resource: src/cli/mod.rs#L1128-L1143
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/tui/events/EventHandler/next
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/cli/cmd_openai_compatible
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn pick_instance( instances: &std::collections::BTreeMap<String, crate::config::OpenAICompatibleConfig>, name: Option<String>, ) -> Result<String>`

# Calls

- [next](../../../functions/src/tui/events/EventHandler/next.md)

# Called by

- [cmd_openai_compatible](../../../functions/src/cli/cmd_openai_compatible.md)