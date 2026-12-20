---
type: Rust Method
title: stream
resource: tests/strata_agentic_test.rs#L592-L625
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

`async fn stream( &self, _request: LLMRequest, ) -> crustly::llm::provider::error::Result<ProviderStream>`

# Calls

- [pending](../../../../../functions/src/memory/extraction/MemoryStore/pending.md)