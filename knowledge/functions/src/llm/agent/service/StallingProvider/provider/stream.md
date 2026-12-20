---
type: Rust Method
title: stream
resource: src/llm/agent/service.rs#L4910-L4926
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

`async fn stream(&self, _r: LLMRequest) -> crate::llm::provider::Result<ProviderStream>`

# Calls

- [pending](../../../../../../../functions/src/memory/extraction/MemoryStore/pending.md)