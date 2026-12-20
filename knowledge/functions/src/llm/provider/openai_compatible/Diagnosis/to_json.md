---
type: Rust Method
title: to_json
resource: src/llm/provider/openai_compatible.rs#L675-L721
generated:
  by: okf-rs/0.8.0
relationships:
  calls:
  - target: functions/src/llm/provider/openai_compatible/Diagnosis/is_ok
    resolved_by: tree-sitter
    confidence: exact
  called_by:
  - target: functions/src/cli/cmd_openai_compatible
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/doctor_spares_a_sleeping_server_and_reports_a_fingerprint
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/openai_compatible_test/ut11_doctor_reports_template_capabilities_with_provenance
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_agentic_test/ac08_model_quality_report
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs01_connection
    resolved_by: tree-sitter
    confidence: exact
  - target: functions/tests/strata_real_test/rs02_discovery
    resolved_by: tree-sitter
    confidence: exact
---

# Signature

`pub fn to_json(&self) -> Value`

# Calls

- [is_ok](../../../../../../functions/src/llm/provider/openai_compatible/Diagnosis/is_ok.md)

# Called by

- [cmd_openai_compatible](../../../../../../functions/src/cli/cmd_openai_compatible.md)
- [doctor_spares_a_sleeping_server_and_reports_a_fingerprint](../../../../../../functions/tests/openai_compatible_test/doctor_spares_a_sleeping_server_and_reports_a_fingerprint.md)
- [ut11_doctor_reports_template_capabilities_with_provenance](../../../../../../functions/tests/openai_compatible_test/ut11_doctor_reports_template_capabilities_with_provenance.md)
- [ac08_model_quality_report](../../../../../../functions/tests/strata_agentic_test/ac08_model_quality_report.md)
- [rs01_connection](../../../../../../functions/tests/strata_real_test/rs01_connection.md)
- [rs02_discovery](../../../../../../functions/tests/strata_real_test/rs02_discovery.md)