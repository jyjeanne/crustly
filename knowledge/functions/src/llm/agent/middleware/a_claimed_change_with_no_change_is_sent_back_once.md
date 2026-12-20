---
type: Rust Function
title: a_claimed_change_with_no_change_is_sent_back_once
resource: src/llm/agent/middleware.rs#L717-L730
tags:
- test
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/agent/middleware/EditClaimGuard/new
    resolved_by: tree-sitter-receiver
    confidence: semantic
  - target: functions/src/llm/agent/middleware/answer
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/memory/vector_index/VectorIndex/contains
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn a_claimed_change_with_no_change_is_sent_back_once()`

# Calls

- [new](../../../../../functions/src/llm/agent/middleware/EditClaimGuard/new.md)
- [answer](../../../../../functions/src/llm/agent/middleware/answer.md)
- [contains](../../../../../functions/src/memory/vector_index/VectorIndex/contains.md)