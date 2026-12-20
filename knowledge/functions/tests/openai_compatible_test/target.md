---
type: Rust Function
title: target
resource: tests/openai_compatible_test.rs#L1192-L1202
visibility: private
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/normalize_chat_endpoint
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/tests/openai_compatible_test/ac17_connection_diagnostic
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/doctor_output_never_contains_the_key
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/doctor_spares_a_sleeping_server_and_reports_a_fingerprint
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ut11_doctor_reports_template_capabilities_with_provenance
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`fn target(server_base: &str, key: Option<&str>) -> DoctorTarget`

# Calls

- [normalize_chat_endpoint](../../../functions/src/llm/provider/openai_compatible/normalize_chat_endpoint.md)

# Called by

- [ac17_connection_diagnostic](../../../functions/tests/openai_compatible_test/ac17_connection_diagnostic.md)
- [doctor_output_never_contains_the_key](../../../functions/tests/openai_compatible_test/doctor_output_never_contains_the_key.md)
- [doctor_spares_a_sleeping_server_and_reports_a_fingerprint](../../../functions/tests/openai_compatible_test/doctor_spares_a_sleeping_server_and_reports_a_fingerprint.md)
- [ut11_doctor_reports_template_capabilities_with_provenance](../../../functions/tests/openai_compatible_test/ut11_doctor_reports_template_capabilities_with_provenance.md)