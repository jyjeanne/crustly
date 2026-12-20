---
type: Rust Function
title: request
resource: src/llm/agent/prefix.rs#L215-L235
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/types/LLMRequest/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/types/Message/user
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/types/Message/assistant
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/types/LLMRequest/with_system
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/types/LLMRequest/with_tools
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn request(system: &str, tools: &[&str], messages: &[&str]) -> LLMRequest`

# Calls

- [new](../../../../../functions/src/llm/provider/types/LLMRequest/new.md)
- [user](../../../../../functions/src/llm/provider/types/Message/user.md)
- [assistant](../../../../../functions/src/llm/provider/types/Message/assistant.md)
- [with_system](../../../../../functions/src/llm/provider/types/LLMRequest/with_system.md)
- [with_tools](../../../../../functions/src/llm/provider/types/LLMRequest/with_tools.md)