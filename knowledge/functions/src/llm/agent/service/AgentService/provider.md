---
type: Rust Method
title: provider
resource: src/llm/agent/service.rs#L912-L914
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/cli/configure_agent
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`pub fn provider(&self) -> &dyn Provider`

# Called by

- [configure_agent](../../../../../../functions/src/cli/configure_agent.md)