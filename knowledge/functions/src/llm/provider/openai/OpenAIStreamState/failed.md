---
type: Rust Method
title: failed
resource: src/llm/provider/openai.rs#L1692-L1699
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/emit_text
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIProvider/provider/stream
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIStreamState/finish_checked
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn failed(&mut self, error: ProviderError) -> Vec<Result<StreamEvent>>`

# Calls

- [take](../../../../../../functions/src/llm/agent/service/PartialReply/take.md)
- [emit_text](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/emit_text.md)

# Called by

- [stream](../../../../../../functions/src/llm/provider/openai/OpenAIProvider/provider/stream.md)
- [finish_checked](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/finish_checked.md)