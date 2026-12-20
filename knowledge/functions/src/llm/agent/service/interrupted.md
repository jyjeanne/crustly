---
type: Rust Function
title: interrupted
resource: src/llm/agent/service.rs#L422-L438
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/src/llm/agent/service/drain_stream_to_response
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn interrupted( error: crate::llm::provider::ProviderError, partial: &str, ) -> crate::llm::provider::ProviderError`

# Called by

- [drain_stream_to_response](../../../../../functions/src/llm/agent/service/drain_stream_to_response.md)