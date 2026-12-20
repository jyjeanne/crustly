---
type: Rust Method
title: settle_withheld
resource: src/llm/provider/openai.rs#L1445-L1468
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/tool_call_recovery/tool_call_from_content
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/emit_text
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIStreamState/closing_events
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn settle_withheld(&mut self, events: &mut Vec<StreamEvent>)`

# Calls

- [tool_call_from_content](../../../../../../functions/src/llm/provider/tool_call_recovery/tool_call_from_content.md)
- [take](../../../../../../functions/src/llm/agent/service/PartialReply/take.md)
- [emit_text](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/emit_text.md)

# Called by

- [closing_events](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/closing_events.md)