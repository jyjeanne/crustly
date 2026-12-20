---
type: Rust Method
title: from_config
resource: src/llm/tools/cache.rs#L63-L71
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/tools/cache/ToolTtlConfig/default/default
    resolved_by: tree-sitter-receiver
    confidence: semantic
  called_by:
  - target: functions/src/cli/configure_agent_loop
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/tools/cache/ttl_config_follows_the_tool_cache_section
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`pub fn from_config(config: &crate::config::ToolCacheConfig) -> Self`

# Calls

- [default](../../../../../../functions/src/llm/tools/cache/ToolTtlConfig/default/default.md)

# Called by

- [configure_agent_loop](../../../../../../functions/src/cli/configure_agent_loop.md)
- [ttl_config_follows_the_tool_cache_section](../../../../../../functions/src/llm/tools/cache/ttl_config_follows_the_tool_cache_section.md)