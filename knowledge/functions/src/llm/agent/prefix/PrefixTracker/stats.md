---
type: Rust Method
title: stats
resource: src/llm/agent/prefix.rs#L194-L199
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/agent/prefix/appending_messages_keeps_the_prefix
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/prefix/the_earliest_change_is_reported
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/AgentService/prefix_stats
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn stats(&self) -> PrefixStats`

# Called by

- [appending_messages_keeps_the_prefix](../../../../../../functions/src/llm/agent/prefix/appending_messages_keeps_the_prefix.md)
- [the_earliest_change_is_reported](../../../../../../functions/src/llm/agent/prefix/the_earliest_change_is_reported.md)
- [prefix_stats](../../../../../../functions/src/llm/agent/service/AgentService/prefix_stats.md)