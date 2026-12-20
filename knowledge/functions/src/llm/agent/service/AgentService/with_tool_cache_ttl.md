---
type: Rust Method
title: with_tool_cache_ttl
resource: src/llm/agent/service.rs#L775-L778
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/tools/cache/ToolResultCache/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  called_by:
  - target: functions/src/cli/configure_agent_loop
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/subagents/ChildTemplate/build
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn with_tool_cache_ttl(mut self, ttl: ToolTtlConfig) -> Self`

# Calls

- [new](../../../../../../functions/src/llm/tools/cache/ToolResultCache/new.md)

# Called by

- [configure_agent_loop](../../../../../../functions/src/cli/configure_agent_loop.md)
- [build](../../../../../../functions/src/llm/agent/service/subagents/ChildTemplate/build.md)