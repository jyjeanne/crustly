---
type: Rust Method
title: complete
resource: tests/strata_agentic_test.rs#L583-L588
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/tests/strata_agentic_test/Scripted/answer
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`async fn complete( &self, request: LLMRequest, ) -> crustly::llm::provider::error::Result<LLMResponse>`

# Calls

- [answer](../../../../../functions/tests/strata_agentic_test/Scripted/answer.md)