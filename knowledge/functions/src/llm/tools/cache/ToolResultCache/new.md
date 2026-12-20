---
type: Rust Method
title: new
resource: src/llm/tools/cache.rs#L93-L98
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/agent/service/AgentService/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/agent/service/AgentService/with_tool_cache_ttl
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/tools/cache/ttl_config_follows_the_tool_cache_section
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/tools/cache/cache_hit_returns_same_result
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/tools/cache/cache_expires_after_ttl
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/tools/cache/invalidate_matching_drops_selected_tools_and_keeps_others
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/tools/cache/zero_ttl_insert_is_noop
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`pub fn new(ttl: ToolTtlConfig) -> Self`

# Called by

- [new](../../../../../../functions/src/llm/agent/service/AgentService/new.md)
- [with_tool_cache_ttl](../../../../../../functions/src/llm/agent/service/AgentService/with_tool_cache_ttl.md)
- [ttl_config_follows_the_tool_cache_section](../../../../../../functions/src/llm/tools/cache/ttl_config_follows_the_tool_cache_section.md)
- [cache_hit_returns_same_result](../../../../../../functions/src/llm/tools/cache/cache_hit_returns_same_result.md)
- [cache_expires_after_ttl](../../../../../../functions/src/llm/tools/cache/cache_expires_after_ttl.md)
- [invalidate_matching_drops_selected_tools_and_keeps_others](../../../../../../functions/src/llm/tools/cache/invalidate_matching_drops_selected_tools_and_keeps_others.md)
- [zero_ttl_insert_is_noop](../../../../../../functions/src/llm/tools/cache/zero_ttl_insert_is_noop.md)