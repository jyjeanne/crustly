---
type: Rust Method
title: hits
resource: tests/openai_compatible_test.rs#L96-L98
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/tests/openai_compatible_test/ac10_ac12_status_mapping_without_retry
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/legacy_provider_still_retries_server_errors
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/redirects_are_not_followed
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn hits(&self) -> usize`

# Called by

- [ac10_ac12_status_mapping_without_retry](../../../../functions/tests/openai_compatible_test/ac10_ac12_status_mapping_without_retry.md)
- [legacy_provider_still_retries_server_errors](../../../../functions/tests/openai_compatible_test/legacy_provider_still_retries_server_errors.md)
- [redirects_are_not_followed](../../../../functions/tests/openai_compatible_test/redirects_are_not_followed.md)