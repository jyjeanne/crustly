---
type: Rust Method
title: observe
resource: src/llm/agent/prefix.rs#L146-L192
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/prefix/Snapshot/of
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/agent/prefix/compare
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/prefix/PrefixChange/kind
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/agent/prefix/the_earliest_change_is_reported
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/prefix/appending_messages_keeps_the_prefix
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/AgentService/build_request
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn observe(&self, request: &LLMRequest) -> PrefixChange`

# Calls

- [of](../../../../../../functions/src/llm/agent/prefix/Snapshot/of.md)
- [compare](../../../../../../functions/src/llm/agent/prefix/compare.md)
- [kind](../../../../../../functions/src/llm/agent/prefix/PrefixChange/kind.md)

# Called by

- [the_earliest_change_is_reported](../../../../../../functions/src/llm/agent/prefix/the_earliest_change_is_reported.md)
- [appending_messages_keeps_the_prefix](../../../../../../functions/src/llm/agent/prefix/appending_messages_keeps_the_prefix.md)
- [build_request](../../../../../../functions/src/llm/agent/service/AgentService/build_request.md)