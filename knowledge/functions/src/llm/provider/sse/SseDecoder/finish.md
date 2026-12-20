---
type: Rust Method
title: finish
resource: src/llm/provider/sse.rs#L77-L92
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/sse/SseDecoder/on_line
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIStreamState/finish_checked
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/sse/all
    resolved_by: tree-sitter-receiver
    confidence: semantic
---

# Signature

`pub fn finish(&mut self) -> Vec<SseItem>`

# Calls

- [take](../../../../../../functions/src/llm/agent/service/PartialReply/take.md)
- [on_line](../../../../../../functions/src/llm/provider/sse/SseDecoder/on_line.md)

# Called by

- [finish_checked](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/finish_checked.md)
- [all](../../../../../../functions/src/llm/provider/sse/all.md)