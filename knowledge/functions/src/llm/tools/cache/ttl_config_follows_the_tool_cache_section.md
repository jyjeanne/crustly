---
type: Rust Function
title: ttl_config_follows_the_tool_cache_section
resource: src/llm/tools/cache.rs#L153-L175
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/tools/cache/ToolTtlConfig/from_config
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/tools/cache/ToolTtlConfig/default/default
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/tools/cache/ToolResultCache/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/tools/cache/CacheKey/from_tool
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/cache/ToolResultCache/insert_for_tool
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/cache/ToolTtlConfig/ttl_for
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/tools/cache/ToolResultCache/get
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`fn ttl_config_follows_the_tool_cache_section()`

# Calls

- [from_config](../../../../../functions/src/llm/tools/cache/ToolTtlConfig/from_config.md)
- [default](../../../../../functions/src/llm/tools/cache/ToolTtlConfig/default/default.md)
- [new](../../../../../functions/src/llm/tools/cache/ToolResultCache/new.md)
- [from_tool](../../../../../functions/src/llm/tools/cache/CacheKey/from_tool.md)
- [insert_for_tool](../../../../../functions/src/llm/tools/cache/ToolResultCache/insert_for_tool.md)
- [ttl_for](../../../../../functions/src/llm/tools/cache/ToolTtlConfig/ttl_for.md)
- [get](../../../../../functions/src/llm/tools/cache/ToolResultCache/get.md)