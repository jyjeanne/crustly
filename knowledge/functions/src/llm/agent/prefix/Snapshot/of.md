---
type: Rust Method
title: of
resource: src/llm/agent/prefix.rs#L42-L51
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/prefix/hash_of
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/agent/prefix/PrefixTracker/observe
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`fn of(request: &LLMRequest) -> Self`

# Calls

- [hash_of](../../../../../../functions/src/llm/agent/prefix/hash_of.md)

# Called by

- [observe](../../../../../../functions/src/llm/agent/prefix/PrefixTracker/observe.md)