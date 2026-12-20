---
type: Rust Method
title: check_tool_calls
resource: src/llm/provider/openai.rs#L1703-L1726
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/provider/openai/OpenAIStreamState/finish_checked
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn check_tool_calls(&mut self) -> Result<()>`

# Called by

- [finish_checked](../../../../../../functions/src/llm/provider/openai/OpenAIStreamState/finish_checked.md)