---
type: Rust Method
title: closing_events
resource: src/llm/provider/openai.rs#L1728-L1808
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai/OpenAIStreamState/settle_withheld
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/parse_tool_arguments
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/usage_with_timings
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIStreamState/finish_checked
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn closing_events(mut self) -> Vec<StreamEvent>`

# Calls

- [settle_withheld](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/settle_withheld.md)
- [take](../../../../../../functions/src/llm/agent/service/PartialReply/take.md)
- [parse_tool_arguments](../../../../../../functions/src/llm/provider/openai/parse_tool_arguments.md)
- [usage_with_timings](../../../../../../functions/src/llm/provider/openai/usage_with_timings.md)

# Called by

- [finish_checked](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/finish_checked.md)