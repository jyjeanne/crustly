---
type: Rust Method
title: answer
resource: tests/strata_agentic_test.rs#L495-L578
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/tests/strata_agentic_test/response
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/src/tui/components/ferris/text
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_agentic_test/first_user_text
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/tests/strata_agentic_test/Scripted/provider/complete
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn answer(&self, request: &LLMRequest) -> LLMResponse`

# Calls

- [response](../../../../functions/tests/strata_agentic_test/response.md)
- [text](../../../../functions/src/tui/components/ferris/text.md)
- [first_user_text](../../../../functions/tests/strata_agentic_test/first_user_text.md)

# Called by

- [complete](../../../../functions/tests/strata_agentic_test/Scripted/provider/complete.md)