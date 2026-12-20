---
type: Rust Method
title: provider_with_key
resource: tests/strata_real_test.rs#L92-L102
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai/OpenAIProvider/compatible
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/tests/strata_real_test/Strata/provider
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs07_authentication
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn provider_with_key(&self, key: Option<String>) -> OpenAIProvider`

# Calls

- [compatible](../../../../functions/src/llm/provider/openai/OpenAIProvider/compatible.md)

# Called by

- [provider](../../../../functions/tests/strata_real_test/Strata/provider.md)
- [rs07_authentication](../../../../functions/tests/strata_real_test/rs07_authentication.md)