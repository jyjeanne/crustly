---
type: Rust Method
title: complete
resource: src/llm/agent/service.rs#L4906-L4908
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/memory/extraction/MemoryStore/pending
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn complete(&self, _r: LLMRequest) -> crate::llm::provider::Result<LLMResponse>`

# Calls

- [pending](../../../../../../../functions/src/memory/extraction/MemoryStore/pending.md)