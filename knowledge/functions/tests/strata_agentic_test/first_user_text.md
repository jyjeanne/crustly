---
type: Rust Function
title: first_user_text
resource: tests/strata_agentic_test.rs#L435-L447
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/memory/MemoryStore/find
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/tests/strata_agentic_test/Scripted/answer
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn first_user_text(request: &LLMRequest) -> String`

# Calls

- [find](../../../functions/src/memory/MemoryStore/find.md)

# Called by

- [answer](../../../functions/tests/strata_agentic_test/Scripted/answer.md)