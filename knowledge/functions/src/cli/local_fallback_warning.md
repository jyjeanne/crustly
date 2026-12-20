---
type: Rust Function
title: local_fallback_warning
resource: src/cli/mod.rs#L204-L218
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/cli/configure_agent
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/cli/a_cloud_fallback_of_a_local_provider_is_announced
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn local_fallback_warning( main: &dyn crate::llm::provider::Provider, fallback: &dyn crate::llm::provider::Provider, ) -> Option<String>`

# Called by

- [configure_agent](../../../functions/src/cli/configure_agent.md)
- [a_cloud_fallback_of_a_local_provider_is_announced](../../../functions/src/cli/a_cloud_fallback_of_a_local_provider_is_announced.md)