---
type: Rust Function
title: parse_tool_arguments
resource: src/llm/provider/openai.rs#L797-L810
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/from_openai_response
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/closing_events
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn parse_tool_arguments(name: &str, raw: &str) -> serde_json::Value`

# Called by

- [from_openai_response](../../../../../functions/src/llm/provider/openai/OpenAIProvider/from_openai_response.md)
- [closing_events](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/closing_events.md)