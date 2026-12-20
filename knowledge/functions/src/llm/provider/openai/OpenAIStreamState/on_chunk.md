---
type: Rust Method
title: on_chunk
resource: src/llm/provider/openai.rs#L1559-L1623
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/tool_call_recovery/maybe_tool_call_json
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/on_tool_fragments
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/emit_text
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIStreamState/on_data
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`fn on_chunk(&mut self, chunk: OpenAIStreamChunk, events: &mut Vec<StreamEvent>)`

# Calls

- [maybe_tool_call_json](../../../../../../functions/src/llm/provider/tool_call_recovery/maybe_tool_call_json.md)
- [on_tool_fragments](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_tool_fragments.md)
- [take](../../../../../../functions/src/llm/agent/service/PartialReply/take.md)
- [emit_text](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/emit_text.md)

# Called by

- [on_data](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/on_data.md)