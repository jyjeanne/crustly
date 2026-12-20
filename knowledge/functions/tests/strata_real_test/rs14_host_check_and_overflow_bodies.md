---
type: Rust Function
title: rs14_host_check_and_overflow_bodies
resource: tests/strata_real_test.rs#L754-L813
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
  - target: functions/tests/openai_compatible_test/Reply/header
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai/OpenAIProvider/send
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/code_knowledge/CodeKnowledge/status
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/gemini/GeminiPart/text
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/agent/service/PartialReply/take
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/openai_compatible/diagnose
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/Strata/target
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/types/LLMRequest/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/provider/types/LLMRequest/with_max_tokens
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/types/Message/user
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/llm/provider/error/ProviderError/category
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn rs14_host_check_and_overflow_bodies()`

# Calls

- [raw](../../../functions/tests/strata_real_test/Strata/raw.md)
- [header](../../../functions/tests/openai_compatible_test/Reply/header.md)
- [send](../../../functions/src/llm/provider/openai/OpenAIProvider/send.md)
- [status](../../../functions/src/memory/code_knowledge/CodeKnowledge/status.md)
- [text](../../../functions/src/llm/provider/gemini/GeminiPart/text.md)
- [take](../../../functions/src/llm/agent/service/PartialReply/take.md)
- [diagnose](../../../functions/src/llm/provider/openai_compatible/diagnose.md)
- [target](../../../functions/tests/strata_real_test/Strata/target.md)
- [new](../../../functions/src/llm/provider/types/LLMRequest/new.md)
- [with_max_tokens](../../../functions/src/llm/provider/types/LLMRequest/with_max_tokens.md)
- [user](../../../functions/src/llm/provider/types/Message/user.md)
- [category](../../../functions/src/llm/provider/error/ProviderError/category.md)