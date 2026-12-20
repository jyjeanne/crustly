---
type: Rust Function
title: rs13_tool_choice
resource: tests/strata_real_test.rs#L708-L748
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/tests/strata_real_test/Strata/raw
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/send
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/code_knowledge/CodeKnowledge/status
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/Reply/json
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn rs13_tool_choice()`

# Calls

- [raw](../../../functions/tests/strata_real_test/Strata/raw.md)
- [send](../../../functions/src/llm/provider/openai/OpenAIProvider/send.md)
- [status](../../../functions/src/memory/code_knowledge/CodeKnowledge/status.md)
- [json](../../../functions/tests/openai_compatible_test/Reply/json.md)