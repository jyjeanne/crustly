---
type: Rust Function
title: usage_with_timings
resource: src/llm/provider/openai.rs#L1319-L1333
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

`fn usage_with_timings( usage: Option<&OpenAIUsage>, timings: Option<&compat::ReplyTimings>, ) -> TokenUsage`

# Called by

- [from_openai_response](../../../../../functions/src/llm/provider/openai/OpenAIProvider/from_openai_response.md)
- [closing_events](../../../../../functions/src/llm/provider/openai/OpenAIStreamState/closing_events.md)