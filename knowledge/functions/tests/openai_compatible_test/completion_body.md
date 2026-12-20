---
type: Rust Function
title: completion_body
resource: tests/openai_compatible_test.rs#L1364-L1371
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  called_by:
  - target: functions/tests/openai_compatible_test/ac20_a_metrics_failure_never_reaches_inference
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ut11_doctor_reports_template_capabilities_with_provenance
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn completion_body() -> serde_json::Value`

# Called by

- [ac20_a_metrics_failure_never_reaches_inference](../../../functions/tests/openai_compatible_test/ac20_a_metrics_failure_never_reaches_inference.md)
- [ut11_doctor_reports_template_capabilities_with_provenance](../../../functions/tests/openai_compatible_test/ut11_doctor_reports_template_capabilities_with_provenance.md)